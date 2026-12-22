//! The phones' event stream (docs/PHONE-API.md, "Event stream"): what changed on the board, sent to
//! every phone that's open. A write only wakes this thread (`Db::wait_write`); the rows are read here,
//! after the write, and handed to a bounded queue per phone. Nothing here waits for a phone.
//!
//! With no phone around for `LINGER` the thread stops reading rows, so a board without phones pays nothing.

use crate::app::App;
use crate::phone_rows::{Identity, Seen, Thing};
use axum::body::{Body, Bytes};
use axum::http::header;
use axum::response::{IntoResponse, Response};
use parking_lot::{Condvar, Mutex};
use serde_json::{json, Value};
use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};
use tokio::sync::{mpsc, watch};

/// Events kept for a phone that reconnects.
const KEPT: usize = 2000;
/// How far behind a phone may fall before it's disconnected.
const BEHIND: usize = 256;
/// How long changes are still recorded after the last phone leaves, so it can catch up.
const LINGER: Duration = Duration::from_secs(600);
pub(crate) const KEEPALIVE: Duration = Duration::from_secs(20);
/// The comment sent when there was nothing else to say for that long.
pub(crate) const STILL_HERE: &[u8] = b": keepalive\n\n";
/// Changes to one thing within this come as one event.
const TOGETHER: Duration = Duration::from_millis(250);
/// The least time between two `mac` events when only the usage moved.
const USAGE_EVERY: Duration = Duration::from_secs(60);
/// How often the Mac's own card is checked while nothing is written (hours open and close by the clock).
const MAC_EVERY: Duration = Duration::from_secs(15);

struct Reader {
    tx: mpsc::Sender<Bytes>,
    /// Set when the phone is removed: what's still queued for it isn't sent.
    removed: watch::Sender<bool>,
}

#[derive(Default)]
struct State {
    /// Names this history. An id from another one can't be replayed.
    run: String,
    /// The number of the last event given out in this history.
    last: u64,
    kept: VecDeque<(u64, Bytes)>,
    /// Open streams by phone: one each.
    readers: HashMap<String, Reader>,
    /// The board write this history has reached, while changes are being recorded.
    at: Option<i64>,
    /// When the last phone left.
    left: Option<Instant>,
    closed: bool,
}

impl State {
    /// Forgets the history: ids given out before can't be replayed from here on.
    fn restart(&mut self) {
        self.run = format!("{:08x}", rand::random::<u32>());
        self.last = 0;
        self.kept.clear();
    }

    /// The events after `id`, or None when that's no longer known.
    fn since(&self, id: &str) -> Option<VecDeque<Bytes>> {
        let (run, n) = id.rsplit_once('-')?;
        let n: u64 = n.parse().ok()?;
        let oldest = self.last - self.kept.len() as u64;
        if run != self.run || n < oldest || n > self.last {
            return None;
        }
        Some(self.kept.iter().skip((n - oldest) as usize).map(|(_, b)| b.clone()).collect())
    }

    fn note_left(&mut self) {
        if self.readers.is_empty() && self.left.is_none() {
            self.left = Some(Instant::now());
        }
    }
}

/// Every open stream and the events they share.
#[derive(Default)]
pub struct Bus {
    pub identity: Mutex<Identity>,
    state: Mutex<State>,
    opened: Condvar,
}

pub(crate) fn frame(id: Option<&str>, event: &str, data: &Value) -> Bytes {
    let id = id.map(|i| format!("id: {i}\n")).unwrap_or_default();
    Bytes::from(format!("{id}event: {event}\ndata: {data}\n\n"))
}

/// One phone's stream: what it starts with, then what comes.
struct Stream {
    first: VecDeque<Bytes>,
    rx: mpsc::Receiver<Bytes>,
    removed: watch::Receiver<bool>,
    over: bool,
}

impl Stream {
    /// The next bytes to send: an event, or a keepalive after `quiet` with none. None once the stream ended.
    async fn next(&mut self, quiet: Duration) -> Option<Bytes> {
        if self.over {
            return None;
        }
        if !*self.removed.borrow() {
            if let Some(b) = self.first.pop_front() {
                return Some(b);
            }
            tokio::select! {
                biased;
                Ok(()) = self.removed.changed() => {}
                next = tokio::time::timeout(quiet, self.rx.recv()) => return match next {
                    Ok(b) => b,
                    Err(_) => Some(Bytes::from_static(STILL_HERE)),
                },
            }
        }
        self.over = true;
        Some(frame(None, "removed", &json!({})))
    }
}

impl Bus {
    /// Opens `phone`'s stream, closing the one it had. Every write after this reaches it. `hello` is
    /// the caller's to add, read after this so nothing falls between the two.
    fn open(&self, phone: &str, last_id: Option<&str>, written: impl FnOnce() -> i64) -> Stream {
        let (tx, rx) = mpsc::channel(BEHIND);
        let (cut, removed) = watch::channel(false);
        let mut first = VecDeque::new();
        let mut s = self.state.lock();
        if s.closed {
            return Stream { first, rx, removed, over: true };
        }
        if s.at.is_none() {
            s.restart();
            s.at = Some(written());
        }
        if let Some(id) = last_id {
            match s.since(id) {
                Some(missed) => first.extend(missed),
                None => first.push_back(frame(None, "reset", &json!({}))),
            }
        }
        s.readers.insert(phone.to_string(), Reader { tx, removed: cut });
        s.left = None;
        self.opened.notify_all();
        Stream { first, rx, removed, over: false }
    }

    /// Sends an event to every open stream and keeps it for those that reconnect. A stream with a full
    /// queue ends after what it holds. Does nothing while no phone is around.
    pub fn publish(&self, event: &str, data: &Value) {
        let mut s = self.state.lock();
        if s.at.is_none() || s.closed {
            return;
        }
        s.last += 1;
        let n = s.last;
        let b = frame(Some(&format!("{}-{n}", s.run)), event, data);
        s.kept.push_back((n, b.clone()));
        if s.kept.len() > KEPT {
            s.kept.pop_front();
        }
        s.readers.retain(|_, r| r.tx.try_send(b.clone()).is_ok());
        s.note_left();
    }

    /// Ends `phone`'s stream with `removed`, at once: it's no longer paired.
    pub fn remove(&self, phone: &str) {
        let mut s = self.state.lock();
        if let Some(r) = s.readers.remove(phone) {
            r.removed.send_replace(true);
        }
        s.note_left();
    }

    /// Ends every stream for good: the board is stopping.
    pub fn close(&self) {
        let mut s = self.state.lock();
        s.closed = true;
        s.readers.clear();
        self.opened.notify_all();
    }

    /// The history being recorded and the write it has reached, waiting up to `timeout` for a phone
    /// to open a stream.
    fn reached(&self, timeout: Duration) -> Option<(String, i64)> {
        let mut s = self.state.lock();
        if s.at.is_none() && !s.closed {
            self.opened.wait_for(&mut s, timeout);
        }
        s.at.map(|at| (s.run.clone(), at))
    }

    fn reach(&self, write: i64) {
        if let Some(at) = self.state.lock().at.as_mut() {
            *at = write;
        }
    }

    /// Ends every stream and the history with it: what changed isn't known, so each phone gets a
    /// `reset` when it reconnects.
    fn lose_track(&self) {
        let mut s = self.state.lock();
        s.readers.clear();
        s.at = None;
        s.left = None;
    }

    /// Lets go of streams whose phone hung up, and stops recording `linger` after the last one left.
    fn rest(&self, linger: Duration) {
        let mut s = self.state.lock();
        s.readers.retain(|_, r| !r.tx.is_closed());
        s.note_left();
        if s.left.is_some_and(|t| t.elapsed() >= linger) {
            s.at = None;
            s.left = None;
            s.kept.clear();
        }
    }
}

/// Answers `GET /phone/events` for a phone whose request was already checked.
pub async fn respond(app: Arc<App>, phone: String, last_id: Option<String>) -> crate::util::Result<Response> {
    respond_every(app, phone, last_id, KEEPALIVE).await
}

/// `respond` with a keepalive of your own, for the tests.
pub async fn respond_every(app: Arc<App>, phone: String, last_id: Option<String>, quiet: Duration) -> crate::util::Result<Response> {
    let opened = tokio::task::spawn_blocking(move || {
        let mut stream = app.phones.open(&phone, last_id.as_deref(), || app.db.writes());
        stream.first.push_front(frame(None, "hello", &json!({"mac": crate::phone_rows::mac(&app)?})));
        Ok::<_, crate::util::ApiError>(stream)
    })
    .await;
    let stream = match opened {
        Ok(s) => s?,
        Err(e) => return crate::util::err(500, format!("The event stream didn't open: {e}")),
    };
    let body = futures_util::stream::unfold(stream, move |mut s| async move {
        s.next(quiet).await.map(|b| (Ok::<_, std::convert::Infallible>(b), s))
    });
    Ok(([(header::CONTENT_TYPE, "text/event-stream"), (header::CACHE_CONTROL, "no-store")], Body::from_stream(body)).into_response())
}

/// What the thread remembers between two looks at the board.
#[derive(Default)]
struct Memory {
    run: String,
    seen: Seen,
    /// The hash of what was last sent about a thing, so a write that changed nothing a phone shows is not sent.
    sent: HashMap<Thing, u64>,
    /// The needs items by key, as last told.
    needs: HashMap<String, Value>,
    /// The answers that wait for work hours, as last told.
    held: String,
    mac: Value,
    mac_at: Option<Instant>,
    looked: Option<Instant>,
}

fn hash(v: &Value) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut h = std::collections::hash_map::DefaultHasher::new();
    v.to_string().hash(&mut h);
    h.finish()
}

/// Turns the board's writes into events while a phone is around.
pub fn run(app: Arc<App>) {
    let mut memory = Memory::default();
    while !app.stopping() {
        if let Err(e) = step(&app, &mut memory, Duration::from_secs(5)) {
            app.info(format!("phone events: {e}; phones read the board again"));
            app.phones.lose_track();
            app.sleep(1.0);
        }
    }
}

fn step(app: &App, m: &mut Memory, timeout: Duration) -> crate::util::Result<()> {
    let Some((run, at)) = app.phones.reached(timeout) else { return Ok(()) };
    if m.run != run {
        *m = Memory { run, seen: Seen::read(app)?, needs: needs(app)?, held: crate::held::mark(app)?, ..Memory::default() };
        // The first event of a history, so a phone has an id to come back with.
        look_at_mac(app, m)?;
    }
    let wrote = app.db.wait_write(at, timeout);
    if wrote {
        std::thread::sleep(TOGETHER);
        // Counted before the rows are listed: a write in between is listed twice, never missed.
        let upto = app.db.writes();
        let Some(rows) = app.db.changed_since(at) else {
            app.phones.lose_track();
            return Ok(());
        };
        crate::reqcache::scope(|| -> crate::util::Result<()> {
            for thing in m.seen.things(app, &rows)? {
                let (event, data) = match crate::phone_rows::event(app, &thing) {
                    Ok(Some(e)) => e,
                    Ok(None) => continue,
                    Err(e) => {
                        app.info(format!("phone events: {thing:?} can't be read: {e}"));
                        continue;
                    }
                };
                // These say only that something changed, so each one counts.
                let bare = matches!(thing, Thing::Releases(_) | Thing::Handled(_));
                let now = hash(&json!([data, crate::phone_rows::page_only(app, &thing)?]));
                if bare || m.sent.insert(thing, now) != Some(now) {
                    app.phones.publish(event, &data);
                }
            }
            Ok(())
        })?;
        app.phones.reach(upto);
    }
    if wrote || m.looked.map_or(true, |t| t.elapsed() >= MAC_EVERY) {
        look_at_needs(app, m)?;
        look_at_mac(app, m)?;
    }
    app.phones.rest(LINGER);
    Ok(())
}

fn needs(app: &App) -> crate::util::Result<HashMap<String, Value>> {
    Ok(crate::phone_needs::all(app)?.into_iter().map(|i| (i["key"].as_str().unwrap_or("").to_string(), i)).collect())
}

/// What waits for the owner comes from many tables, and from the time, so it's read whole and compared.
fn look_at_needs(app: &App, m: &mut Memory) -> crate::util::Result<()> {
    let now = needs(app)?;
    for (key, item) in &m.needs {
        if !now.contains_key(key) {
            let (how, at) = crate::phone_acts::gone(app, item)?;
            app.phones.publish("needs_gone", &json!({"key": key, "how": how, "at": at}));
        }
    }
    for (key, item) in &now {
        if m.needs.get(key) != Some(item) {
            app.phones.publish("needs", &json!({"item": item}));
        }
    }
    m.needs = now;
    let held = crate::held::mark(app)?;
    if held != m.held {
        app.phones.publish("held", &json!({}));
        m.held = held;
    }
    Ok(())
}

fn look_at_mac(app: &App, m: &mut Memory) -> crate::util::Result<()> {
    m.looked = Some(Instant::now());
    let mac = crate::phone_rows::mac(app)?;
    if mac == m.mac {
        return Ok(());
    }
    let without_usage = |v: &Value| {
        let mut v = v.clone();
        v["usage"] = Value::Null;
        v
    };
    if without_usage(&mac) == without_usage(&m.mac) && m.mac_at.is_some_and(|t| t.elapsed() < USAGE_EVERY) {
        return Ok(());
    }
    app.phones.publish("mac", &json!({"mac": mac}));
    m.mac = mac;
    m.mac_at = Some(Instant::now());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const SOON: Duration = Duration::from_millis(20);

    fn open(bus: &Bus, phone: &str, last: Option<&str>) -> Stream {
        bus.open(phone, last, || 0)
    }

    fn say(bus: &Bus, n: usize) {
        bus.publish("task", &json!({"n": n}));
    }

    /// Everything the stream has now, as (id, event), and whether it then ended.
    async fn drain(s: &mut Stream) -> (Vec<(String, String)>, bool) {
        let mut out = vec![];
        while let Some(b) = s.next(SOON).await {
            let text = String::from_utf8(b.to_vec()).unwrap();
            if text.starts_with(':') {
                return (out, false);
            }
            let field = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)).unwrap_or("").to_string();
            out.push((field("id: "), field("event: ")));
        }
        (out, true)
    }

    fn numbers(events: &[(String, String)]) -> Vec<u64> {
        events.iter().map(|(id, _)| id.rsplit_once('-').unwrap().1.parse().unwrap()).collect()
    }

    #[tokio::test]
    async fn a_phone_that_comes_back_gets_what_it_missed_in_order() {
        let bus = Bus::default();
        let mut s = open(&bus, "a", None);
        (1..=5).for_each(|n| say(&bus, n));
        let (got, _) = drain(&mut s).await;
        assert_eq!(numbers(&got), [1, 2, 3, 4, 5]);
        drop(s);
        // More than a live queue holds: what was missed isn't counted as being behind.
        (6..=605).for_each(|n| say(&bus, n));
        let mut s = open(&bus, "a", Some(&got[2].0));
        say(&bus, 606);
        let (again, ended) = drain(&mut s).await;
        assert_eq!(numbers(&again), (4..=606).collect::<Vec<_>>());
        assert_eq!(again[0], got[3], "the same event keeps its id");
        assert!(!ended);
        let mut s = open(&bus, "a", Some(&again.last().unwrap().0));
        assert_eq!(drain(&mut s).await, (vec![], false), "nothing missed, nothing sent");
    }

    #[tokio::test]
    async fn an_id_that_is_too_old_or_unknown_gets_a_reset() {
        let bus = Bus::default();
        let mut s = open(&bus, "a", None);
        (0..=KEPT).for_each(|n| say(&bus, n));
        let run = bus.state.lock().run.clone();
        let reset = (vec![(String::new(), "reset".to_string())], false);
        for id in [format!("{run}-0"), format!("{run}-{}", KEPT + 2), "7c1e-3".into(), "nonsense".into(), format!("{run}-x"), String::new()] {
            assert_eq!(drain(&mut open(&bus, "b", Some(&id))).await, reset, "{id}");
        }
        let (all, _) = drain(&mut open(&bus, "b", Some(&format!("{run}-1")))).await;
        assert_eq!(all.len(), KEPT, "the oldest id still known replays everything kept");
        let restarted = Bus::default();
        assert_eq!(drain(&mut open(&restarted, "a", Some(&format!("{run}-1")))).await, reset);
        assert!(drain(&mut s).await.1, "the one that never read was let go");
    }

    #[tokio::test]
    async fn a_phone_that_falls_behind_is_let_go_and_catches_up() {
        let bus = Bus::default();
        let mut slow = open(&bus, "slow", None);
        let mut quick = open(&bus, "quick", None);
        let mut seen = vec![];
        for n in 1..=BEHIND + 50 {
            say(&bus, n);
            seen.push(quick.next(SOON).await.unwrap());
        }
        assert_eq!(seen.len(), BEHIND + 50);
        assert_eq!(bus.state.lock().readers.keys().collect::<Vec<_>>(), ["quick"]);
        let (got, ended) = drain(&mut slow).await;
        assert_eq!((got.len(), ended), (BEHIND, true), "it gets what was queued, then its stream ends");
        let (rest, _) = drain(&mut open(&bus, "slow", Some(&got.last().unwrap().0))).await;
        assert_eq!(numbers(&rest), (BEHIND as u64 + 1..=BEHIND as u64 + 50).collect::<Vec<_>>());
    }

    #[tokio::test]
    async fn a_second_stream_from_one_phone_closes_the_first() {
        let bus = Bus::default();
        let mut first = open(&bus, "a", None);
        let mut other = open(&bus, "b", None);
        let mut second = open(&bus, "a", None);
        say(&bus, 1);
        assert_eq!(drain(&mut first).await, (vec![], true));
        for s in [&mut second, &mut other] {
            let (got, ended) = drain(s).await;
            assert_eq!((got.len(), ended), (1, false));
        }
    }

    #[tokio::test]
    async fn a_removed_phone_hears_nothing_more_than_that() {
        let bus = Bus::default();
        let mut gone = open(&bus, "a", None);
        let mut stays = open(&bus, "b", None);
        say(&bus, 1);
        bus.remove("a");
        say(&bus, 2);
        assert_eq!(drain(&mut gone).await, (vec![(String::new(), "removed".into())], true));
        assert_eq!(numbers(&drain(&mut stays).await.0), [1, 2]);
        // One already waiting for the next event ends at once, not at its next keepalive.
        let mut waits = open(&bus, "c", None);
        let waiting = tokio::spawn(async move { waits.next(Duration::from_secs(60)).await });
        tokio::time::sleep(SOON).await;
        bus.remove("c");
        let last = tokio::time::timeout(Duration::from_secs(5), waiting).await.unwrap().unwrap().unwrap();
        assert!(last.starts_with(b"event: removed"));
    }

    #[tokio::test]
    async fn a_stopping_board_ends_every_stream_and_opens_none() {
        let bus = Bus::default();
        let mut s = open(&bus, "a", None);
        bus.close();
        assert_eq!(drain(&mut s).await, (vec![], true));
        assert_eq!(drain(&mut open(&bus, "b", None)).await, (vec![], true));
    }

    #[tokio::test]
    async fn changes_are_recorded_until_a_while_after_the_last_phone_left() {
        let bus = Bus::default();
        say(&bus, 1);
        assert_eq!(bus.state.lock().last, 0, "nobody came yet");
        let mut s = open(&bus, "a", None);
        say(&bus, 1);
        let id = drain(&mut s).await.0[0].0.clone();
        drop(s);
        bus.rest(LINGER);
        say(&bus, 2);
        let mut s = open(&bus, "a", Some(&id));
        assert_eq!(numbers(&drain(&mut s).await.0), [2]);
        bus.rest(Duration::ZERO);
        assert!(bus.state.lock().at.is_some(), "a phone is here");
        drop(s);
        bus.rest(Duration::ZERO);
        assert!(bus.state.lock().at.is_none());
        assert_eq!(drain(&mut open(&bus, "a", Some(&id))).await.0[0].1, "reset");
    }
}

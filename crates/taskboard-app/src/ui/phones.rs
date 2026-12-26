//! Settings › Phones: the iPhones that can open this board (`GET /phones`, docs/PHONE-API.md).
//! Phone access and Access away from home are switches of their own; pairing shows a QR code, then
//! the phone that scanned it, its number and its kind of key, and waits for Confirm. Every post goes
//! over app.sock, as all of the app's do ([`Backend::post`](crate::backend::Backend::post)).
//!
//! The daemon keeps the pairing; the page keeps the code it was given (no route gives it twice), what
//! was pressed and not answered yet, and that turning phone access off took the other switch with it.
use crate::backend::{CallError, CallResult};
use crate::fmt::{self, arr, b, opt_s, s};
use crate::settings::{SettingsWindow, row};
use crate::theme::Theme;
use crate::ui::a11y::Node;
use crate::ui::kit::{self, Icon, Kind, Size};
use chrono::{DateTime, Utc};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

/// Words with this computer named where the literals join: "Mac", "PC" on Windows, "computer" on Linux.
macro_rules! computer {
    ($first:literal $(, $rest:literal)+) => {
        if cfg!(windows) { concat!($first $(, "PC", $rest)+) } else if cfg!(target_os = "linux") { concat!($first $(, "computer", $rest)+) } else { concat!($first $(, "Mac", $rest)+) }
    };
}

/// How long Remove phone ignores clicks, so a double click on Remove removes nothing.
const REMOVE_GUARD: Duration = Duration::from_millis(500);
/// Lines of text stop here.
const LINE_W: f32 = 544.;
/// The QR code's side, and the smallest a module may be drawn.
const QR_SIDE: f32 = 200.;
const QR_MODULE: f32 = 3.;
/// The blank modules a QR code needs around it.
const QR_QUIET: usize = 4;

const PAIR: &str = "phones-pair";
const CANCEL: &str = "phones-cancel";
const COPY: &str = "phones-copy";
const DENY: &str = "phones-deny";
const KEEP: &str = "phones-keep";

const ACCESS: &str = computer!("A paired iPhone on the same network can read this board, answer questions and start work on this ", ".");
const AWAY: &str = computer!("Reach this ", " from any other network, through Tailscale on the ", " and the iPhone.");
const AWAY_STEPS: &str = "Each iPhone needs Tailscale with the same account, and has to open Taskboard on this network once.";
const AWAY_LOST: &str = computer!("Turned off with phone access. Turn it on again to reach this ", " from any other network.");
const UNREACHED: &str = computer!("Phones can't reach this ", " on this network");

/// A switch pressed and not answered yet.
#[derive(Clone, Copy)]
struct Turn {
    on: bool,
    id: u64,
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Busy {
    Loading,
    Making,
    /// Confirm, or Don't pair, is waiting for the board.
    Confirming,
    Declining,
    Removing,
    CheckAccess,
    CheckAway,
}

/// What stands above the paired phones.
#[derive(Clone, Default, PartialEq, Debug)]
enum Panel {
    #[default]
    None,
    /// A live code. `unsigned`: the link shows too, for a simulator.
    Code { link: String, expires: String, unsigned: bool },
    /// A phone scanned it (`pending`), and why the last Confirm or Don't pair didn't work.
    Ask { ask: Value, failed: Option<String> },
    /// The code or the question ended.
    Ended { title: String, body: String },
}

struct Removing {
    id: String,
    asked: Instant,
}

/// The row under Phone access.
#[derive(Clone, PartialEq, Debug)]
enum Net {
    Off,
    Starting,
    Ok { address: String, why: Option<String> },
    Unsigned,
    Down(String),
}

/// The row under Access away from home.
#[derive(Clone, PartialEq, Debug)]
enum Away {
    Off,
    Connecting,
    Ok(String),
    /// A title, and what to do about it.
    Down(String, String),
}

enum Focus {
    On(String),
    /// A phone asked: to Don't pair, but only from the code's own buttons.
    FromCode,
}

#[derive(Clone, Copy, PartialEq)]
enum Part {
    Panel,
    Away,
}

#[derive(Default)]
pub struct State {
    data: Option<Value>,
    /// The board didn't answer the last `GET /phones`.
    down: bool,
    /// Moves with every post, so a `GET` from before one doesn't undo it.
    epoch: u64,
    access: Option<Turn>,
    away: Option<Turn>,
    turns: u64,
    /// Turning phone access off turned the other switch off too, and it wasn't used since.
    dropped: bool,
    panel: Panel,
    /// The code's picture, made once: a moving page redraws many times a second.
    qr: Option<Rc<Qr>>,
    busy: HashSet<Busy>,
    code_failed: Option<String>,
    access_failed: Option<String>,
    away_failed: Option<String>,
    removing: Option<Removing>,
    remove_failed: Option<(String, String)>,
    scroll: ScrollHandle,
    handles: HashMap<String, FocusHandle>,
    focus_next: Option<Focus>,
    reveal: Option<Part>,
    /// What VoiceOver was told.
    #[cfg(test)]
    said: Vec<String>,
}

impl State {
    /// Phones asking to be paired, for the sidebar's count.
    pub fn asking(&self) -> usize {
        matches!(self.panel, Panel::Ask { .. }) as usize
    }

    /// A code or a question is up, so the page is worth asking for while another section shows.
    pub fn live(&self) -> bool {
        matches!(self.panel, Panel::Code { .. } | Panel::Ask { .. })
    }

    /// Another section shows: nothing here takes the keyboard or scrolls when it comes back.
    pub fn unseen(&mut self) {
        (self.focus_next, self.reveal, self.removing) = (None, None, None);
    }

    /// The section opens: a panel that came up meanwhile is brought into view.
    pub fn seen(&mut self) {
        self.reveal = (self.panel != Panel::None).then_some(Part::Panel);
    }

    fn say(&mut self, text: impl Into<String>) {
        let text = text.into();
        crate::ui::status::announce(&text);
        #[cfg(test)]
        self.said.push(text);
    }

    fn data(&self) -> &Value {
        self.data.as_ref().unwrap_or(&Value::Null)
    }

    /// The switch: what was chosen, not whether it works.
    fn on(&self) -> bool {
        self.access.map_or(b(self.data(), "on"), |t| t.on)
    }

    fn away_on(&self) -> bool {
        self.on() && self.away.map_or(b(&self.data()["away"], "on"), |t| t.on)
    }

    /// A daemon with no team signature listens on localhost only, so its address says so.
    fn unsigned(&self) -> bool {
        opt_s(self.data(), "url").is_some_and(|u| matches!(host(u), "localhost" | "127.0.0.1"))
    }

    fn net(&self) -> Net {
        let d = self.data();
        match s(d, "state") {
            _ if !self.on() => Net::Off,
            _ if self.access.is_some() => Net::Starting,
            "healthy" if self.unsigned() => Net::Unsigned,
            "healthy" => Net::Ok { address: host(s(d, "url")).into(), why: opt_s(d, "why").map(Into::into) },
            "down" => Net::Down(s(d, "why").into()),
            _ => Net::Starting,
        }
    }

    fn away_row(&self) -> Away {
        let a = &self.data()["away"];
        let down = || {
            let (title, rest) = split(opt_s(a, "why").unwrap_or("Tailscale isn't answering."));
            Away::Down(title, [rest.as_str(), "Phones on this network don't need it."].join(" ").trim().into())
        };
        match s(a, "state") {
            _ if self.away.is_some_and(|t| t.on) && self.on() => Away::Connecting,
            // off, but Tailscale still lists this Mac's address
            _ if !self.away_on() => if self.away.is_none() && self.access.is_none() && a["why"].is_string() { down() } else { Away::Off },
            "healthy" => Away::Ok(host(s(a, "url")).into()),
            "down" => down(),
            _ => Away::Connecting,
        }
    }

    fn away_line(&self) -> &'static str {
        match self.away_row() {
            _ if !self.on() => if self.dropped { "Turned off with phone access. Needs phone access on." } else { "Needs phone access on." },
            _ if self.unsigned() => "Needs a signed build.",
            Away::Connecting | Away::Ok(_) => AWAY_STEPS,
            _ if self.dropped => AWAY_LOST,
            _ => AWAY,
        }
    }

    /// A code can be made: phones can reach this Mac.
    fn can_pair(&self) -> bool {
        matches!(self.net(), Net::Ok { .. } | Net::Unsigned)
    }

    fn deciding(&self) -> bool {
        self.busy.contains(&Busy::Confirming) || self.busy.contains(&Busy::Declining)
    }

    /// Newest pairing first.
    fn phones(&self) -> impl Iterator<Item = &Value> {
        arr(self.data(), "phones").iter().rev()
    }

    fn name_of(&self, id: &str) -> String {
        self.phones().find(|p| s(p, "id") == id).map(|p| s(p, "name").to_string()).unwrap_or_default()
    }

    /// A phone's second line. Two phones with one name each add when they were paired.
    fn phone_line(&self, p: &Value) -> String {
        let (paired, seen) = (s(p, "paired_at"), opt_s(p, "last_seen"));
        let twin = self.phones().filter(|o| o["name"] == p["name"]).count() > 1;
        match seen.filter(|at| *at != paired) {
            None => format!("Paired {}", when(paired)),
            Some(at) if twin => format!("Last seen {} · Paired {}", when(at), fmt::hhmm(paired)),
            Some(at) => format!("Last seen {}", when(at)),
        }
    }

    fn handle(&mut self, key: &str, cx: &App) -> FocusHandle {
        self.handles.entry(key.to_string()).or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true)).clone()
    }

    fn show(&mut self, panel: Panel) {
        self.panel = panel;
        self.reveal = Some(Part::Panel);
    }

    fn end(&mut self, title: String, body: &str) {
        self.say(title.clone());
        self.show(Panel::Ended { title, body: body.into() });
    }

    /// Takes a code or a question off the screen once its time is up.
    pub fn expire(&mut self, now: DateTime<Utc>) {
        let over = |at: &str| fmt::parse(at).is_some_and(|t| t <= now);
        match self.panel.clone() {
            Panel::Code { expires, .. } if over(&expires) => self.end(
                format!("The code stopped working at {}", fmt::hhmm(&expires)),
                "If the iPhone couldn't connect, check that it's on this network, and that Local Network is on for Taskboard in its Settings.",
            ),
            Panel::Ask { ask, .. } if over(s(&ask, "expires_at")) && !self.deciding() => self.end(
                format!("{} wasn't confirmed by {}", s(&ask, "name"), fmt::hhmm(s(&ask, "expires_at"))),
                "It isn't paired. Scan a new code to try again.",
            ),
            _ => {}
        }
    }

    /// An answer from `/phones`: what it changes on the page, and what VoiceOver hears of it.
    fn take(&mut self, v: Value, now: DateTime<Utc>) {
        let before = self.data.is_some().then(|| (self.net(), self.away_row()));
        let known: HashSet<String> = self.phones().map(|p| s(p, "id").to_string()).collect();
        let joined = self.data.is_some() && arr(&v, "phones").iter().any(|p| !known.contains(s(p, "id")));
        (self.data, self.down) = (Some(v), false);
        self.dropped &= !self.away_on();
        self.expire(now);
        self.follow_pending(joined, now);
        if !self.on() {
            (self.panel, self.code_failed) = (Panel::None, None);
        }
        if self.removing.as_ref().is_some_and(|r| !self.phones().any(|p| s(p, "id") == r.id)) {
            self.removing = None;
        }
        if let Some((net, away)) = before {
            self.tell(net, away);
        }
    }

    fn follow_pending(&mut self, joined: bool, now: DateTime<Utc>) {
        let pending = self.data()["pending"].clone();
        let waits = fmt::parse(s(&pending, "expires_at")).is_some_and(|t| t > now);
        match &self.panel {
            _ if self.deciding() => {}
            Panel::Ask { ask, .. } if waits && ask["pairing"] == pending["pairing"] => {}
            _ if waits => {
                self.say(format!("Pair {}? {}", s(&pending, "name"), spoken(s(&pending, "check"))));
                self.code_failed = None;
                self.focus_next = Some(Focus::FromCode);
                self.show(Panel::Ask { ask: pending, failed: None });
            }
            // confirmed after all: the board was slow to say so
            Panel::Ask { ask, .. } if joined => {
                let name = s(ask, "name").to_string();
                self.settle(&name, true);
            }
            Panel::Ask { ask, .. } => {
                let title = format!("{} wasn't paired", s(ask, "name"));
                self.end(title, "It stopped waiting. Scan a new code to try again.");
            }
            _ => {}
        }
    }

    /// A question answered: the panel goes, and the keyboard goes to Pair a phone.
    fn settle(&mut self, name: &str, paired: bool) {
        self.say(format!("{name} {}", if paired { "is paired" } else { "wasn't paired" }));
        self.panel = Panel::None;
        self.focus_next = Some(Focus::On(PAIR.into()));
    }

    fn tell(&mut self, net: Net, away: Away) {
        let (n, a) = (self.net(), self.away_row());
        if n != net {
            match n {
                Net::Ok { .. } => self.say("Phones can connect on this network"),
                Net::Unsigned => self.say(computer!("Only simulators on this ", " can connect")),
                Net::Down(why) => self.say(format!("{UNREACHED}. {why}")),
                Net::Off | Net::Starting => {}
            }
        }
        if a != away {
            match a {
                Away::Ok(_) => self.say("Tailscale is connected"),
                Away::Down(title, _) => self.say(title),
                Away::Off | Away::Connecting => {}
            }
        }
    }
}

// ------------------------------------------------------------------ words

/// An address without its scheme and port.
fn host(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, r)| r);
    let rest = rest.split('/').next().unwrap_or(rest);
    match rest.strip_prefix('[') {
        Some(six) => six.split(']').next().unwrap_or(six),
        None => rest.split(':').next().unwrap_or(rest),
    }
}

/// A sentence as a title, and the sentences after it.
fn split(why: &str) -> (String, String) {
    let (title, rest) = why.split_once(". ").unwrap_or((why, ""));
    (title.trim_end_matches('.').into(), rest.into())
}

/// "2:41 PM" today, "Dec 3, 9:14 AM" before that.
fn when(iso: &str) -> String {
    match fmt::parse(iso) {
        Some(t) if fmt::is_today(t) => fmt::hhmm(iso),
        Some(t) => fmt::local(t).format("%b %-d, %-I:%M %p").to_string(),
        None => String::new(),
    }
}

/// The number as VoiceOver reads it, digit by digit.
fn spoken(check: &str) -> String {
    format!("Number {}", check.chars().map(String::from).collect::<Vec<_>>().join(" "))
}

/// The number in two groups of three.
fn grouped(check: &str) -> String {
    match check.split_at_checked(3) {
        Some((a, z)) if !z.is_empty() => format!("{a} {z}"),
        _ => check.into(),
    }
}

/// "…: the board didn't answer.", or why the board refused.
fn failed(what: &str, e: &CallError) -> String {
    if e.status == 0 { format!("{what}: the board didn't answer.") } else { format!("{what}. {}", e.message) }
}

// ------------------------------------------------------------------ actions

type Cx<'a> = Context<'a, SettingsWindow>;

/// Posts, then hands the answer to `done`.
fn send(w: &mut SettingsWindow, path: String, body: Value, cx: &mut Cx, done: impl FnOnce(&mut State, CallResult) + 'static) {
    w.phones.epoch += 1;
    let backend = w.backend.clone();
    cx.spawn(async move |this, cx| {
        let r = cx.background_executor().spawn(async move { backend.post(&path, body) }).await;
        let _ = this.update(cx, |w, cx| {
            w.phones.epoch += 1;
            done(&mut w.phones, r);
            cx.notify();
        });
    })
    .detach();
    cx.notify();
}

pub fn load(w: &SettingsWindow, cx: &mut Cx) {
    let (backend, epoch) = (w.backend.clone(), w.phones.epoch);
    cx.spawn(async move |this, cx| {
        let r = cx.background_executor().spawn(async move { backend.get("phones", &[]) }).await;
        let _ = this.update(cx, |w, cx| {
            let st = &mut w.phones;
            st.busy.remove(&Busy::Loading);
            match r {
                _ if st.epoch != epoch => {}
                Ok(v) => st.take(v, fmt::now()),
                Err(e) if e.slow && st.data.is_some() => {}
                Err(_) => st.down = true,
            }
            cx.notify();
        });
    })
    .detach();
}

fn turn_access(w: &mut SettingsWindow, on: bool, cx: &mut Cx) {
    let st = &mut w.phones;
    if st.on() == on {
        return;
    }
    let had_away = st.away_on();
    st.turns += 1;
    let id = st.turns;
    (st.access, st.access_failed, st.away_failed) = (Some(Turn { on, id }), None, None);
    if on {
        st.say(if st.dropped { "Phone access is on. Access away from home is still off" } else { "Phone access is on" });
    } else {
        // the board ends any code, and the other switch, with it
        st.dropped |= had_away;
        (st.away, st.panel, st.code_failed) = (None, Panel::None, None);
        st.say(if had_away { "Phone access is off, and so is access away from home" } else { "Phone access is off" });
    }
    send(w, "phones".into(), json!({"on": on}), cx, move |st, r| {
        if st.access.is_none_or(|t| t.id != id) {
            return; // pressed again since
        }
        st.access = None;
        match r {
            Ok(v) => st.take(v, fmt::now()),
            Err(e) => {
                st.dropped &= !st.away_on();
                let text = failed(if on { "Phone access wasn't turned on" } else { "Phone access wasn't turned off" }, &e);
                st.say(text.clone());
                st.access_failed = Some(text);
            }
        }
    });
}

fn turn_away(w: &mut SettingsWindow, on: bool, cx: &mut Cx) {
    let st = &mut w.phones;
    if st.away_on() == on || !st.on() || st.unsigned() {
        return;
    }
    st.turns += 1;
    let id = st.turns;
    (st.away, st.away_failed, st.dropped) = (Some(Turn { on, id }), None, false);
    if on {
        st.say("Connecting to Tailscale");
        st.reveal = Some(Part::Away);
    } else {
        st.say("Access away from home is off");
    }
    send(w, "phones".into(), json!({"away": on}), cx, move |st, r| {
        if st.away.is_none_or(|t| t.id != id) {
            return;
        }
        st.away = None;
        match r {
            Ok(v) => st.take(v, fmt::now()),
            Err(e) => {
                let text = failed(if on { "Access away from home wasn't turned on" } else { "Access away from home wasn't turned off" }, &e);
                st.say(text.clone());
                st.away_failed = Some(text);
            }
        }
        st.reveal = on.then_some(Part::Away);
    });
}

/// Try again on a switch that's on and not working: turning it on again applies it again.
fn check(w: &mut SettingsWindow, away: bool, cx: &mut Cx) {
    let (busy, key) = if away { (Busy::CheckAway, "away") } else { (Busy::CheckAccess, "on") };
    let st = &mut w.phones;
    if !st.busy.insert(busy) {
        return;
    }
    if away { st.away_failed = None } else { st.access_failed = None }
    st.say("Checking…");
    let was = (st.net(), st.away_row());
    send(w, "phones".into(), json!({key: true}), cx, move |st, r| {
        st.busy.remove(&busy);
        match r {
            Ok(v) => {
                st.take(v, fmt::now());
                // the same trouble again still gets an answer
                match (away, st.net(), st.away_row()) {
                    (false, net @ Net::Down(_), _) if net == was.0 => st.say("Still not working"),
                    (true, _, row @ Away::Down(..)) if row == was.1 => st.say("Still not working"),
                    _ => {}
                }
            }
            Err(e) => {
                let text = failed("Nothing was checked", &e);
                st.say(text.clone());
                if away { st.away_failed = Some(text) } else { st.access_failed = Some(text) }
            }
        }
    });
}

fn pair(w: &mut SettingsWindow, cx: &mut Cx) {
    let st = &mut w.phones;
    if !st.can_pair() || !st.busy.insert(Busy::Making) {
        return;
    }
    st.code_failed = None;
    st.say("Making a code…");
    send(w, "phones/pair".into(), json!({}), cx, |st, r| {
        st.busy.remove(&Busy::Making);
        if !st.on() {
            return; // turned off meanwhile, which ended the code too
        }
        match r {
            Ok(v) => {
                let (link, expires) = (s(&v, "link").to_string(), s(&v, "expires_at").to_string());
                st.qr = Qr::new(&link);
                st.say(if st.unsigned() { "Pairing link ready" } else { "Pairing code ready. Scan it with Taskboard on your iPhone" });
                st.focus_next = Some(Focus::On(CANCEL.into()));
                let unsigned = st.unsigned();
                st.show(Panel::Code { link, expires, unsigned });
            }
            Err(e) => {
                let text = if e.status == 0 { "The board didn't answer, so there's no pairing code.".into() } else { format!("There's no pairing code. {}", e.message) };
                st.say(text.clone());
                st.panel = Panel::None;
                st.code_failed = Some(text);
                st.focus_next = Some(Focus::On(PAIR.into()));
                st.reveal = Some(Part::Panel);
            }
        }
    });
}

/// Confirm, or Don't pair.
fn decide(w: &mut SettingsWindow, yes: bool, cx: &mut Cx) {
    let st = &mut w.phones;
    let Panel::Ask { ask, failed: note } = &mut st.panel else { return };
    if st.busy.contains(&Busy::Confirming) || st.busy.contains(&Busy::Declining) {
        return;
    }
    *note = None;
    let (id, name) = (s(ask, "pairing").to_string(), s(ask, "name").to_string());
    st.busy.insert(if yes { Busy::Confirming } else { Busy::Declining });
    if yes {
        st.say("Pairing…");
    }
    let path = format!("phones/pair/{id}/{}", if yes { "confirm" } else { "decline" });
    send(w, path, json!({}), cx, move |st, r| {
        st.busy.remove(&Busy::Confirming);
        st.busy.remove(&Busy::Declining);
        // phone access turned off meanwhile
        let ours = matches!(&st.panel, Panel::Ask { ask, .. } if s(ask, "pairing") == id);
        match r {
            Ok(v) => {
                if ours {
                    st.settle(&name, yes);
                }
                st.take(v, fmt::now());
            }
            Err(e) if ours => {
                let text = failed(&if yes { format!("{name} wasn't paired") } else { format!("{name} is still waiting") }, &e);
                st.say(text.clone());
                if let Panel::Ask { failed, .. } = &mut st.panel {
                    *failed = Some(text);
                }
                st.expire(fmt::now());
            }
            Err(_) => {}
        }
    });
}

/// Puts a code, or what became of it, away. An unused code ends by itself.
fn cancel(w: &mut SettingsWindow, cx: &mut Cx) {
    w.phones.panel = Panel::None;
    w.phones.focus_next = Some(Focus::On(PAIR.into()));
    cx.notify();
}

fn ask_remove(w: &mut SettingsWindow, id: String, cx: &mut Cx) {
    let st = &mut w.phones;
    if st.busy.contains(&Busy::Removing) {
        return;
    }
    st.remove_failed = None;
    st.say(format!("Remove {}?", st.name_of(&id)));
    st.removing = Some(Removing { id, asked: Instant::now() });
    st.focus_next = Some(Focus::On(KEEP.into()));
    cx.notify();
}

fn keep(w: &mut SettingsWindow, cx: &mut Cx) {
    let st = &mut w.phones;
    if st.busy.contains(&Busy::Removing) {
        return;
    }
    if let Some(r) = st.removing.take() {
        st.focus_next = Some(Focus::On(remove_key(&r.id)));
        cx.notify();
    }
}

fn remove(w: &mut SettingsWindow, cx: &mut Cx) {
    let st = &mut w.phones;
    let Some(r) = st.removing.as_ref().filter(|r| r.asked.elapsed() >= REMOVE_GUARD) else { return };
    let id = r.id.clone();
    if !st.busy.insert(Busy::Removing) {
        return;
    }
    let name = st.name_of(&id);
    let ids: Vec<String> = st.phones().map(|p| s(p, "id").to_string()).collect();
    let at = ids.iter().position(|i| *i == id).unwrap_or(0);
    let next = ids.get(at + 1).or(at.checked_sub(1).and_then(|i| ids.get(i))).map_or(PAIR.into(), |i| remove_key(i));
    st.say("Removing…");
    send(w, format!("phones/{id}/remove"), json!({}), cx, move |st, r| {
        st.busy.remove(&Busy::Removing);
        st.removing = None;
        match r {
            Ok(v) => {
                st.take(v, fmt::now());
                st.say(format!("{name} is removed"));
                st.focus_next = Some(Focus::On(next));
            }
            Err(e) => {
                let text = failed(&format!("{name} wasn't removed and still has this board"), &e);
                st.say(text.clone());
                st.focus_next = Some(Focus::On(remove_key(&id)));
                st.remove_failed = Some((id, text));
            }
        }
    });
}

/// Esc: Cancel on the remove question, else Don't pair or Cancel. False when nothing is open.
pub fn escape(w: &mut SettingsWindow, cx: &mut Cx) -> bool {
    if w.phones.removing.is_some() {
        keep(w, cx);
        return true;
    }
    match w.phones.panel {
        Panel::None => return false,
        Panel::Ask { .. } => decide(w, false, cx),
        Panel::Code { .. } | Panel::Ended { .. } => cancel(w, cx),
    }
    true
}

fn remove_key(id: &str) -> String {
    format!("phones-remove-{id}")
}

// ------------------------------------------------------------------ the QR code

/// A QR code's modules, row by row.
struct Qr {
    side: usize,
    dark: Vec<bool>,
}

impl Qr {
    /// The least error correction: a screen isn't smudged, and bigger modules scan from further off.
    fn new(text: &str) -> Option<Rc<Qr>> {
        let code = qrcode::QrCode::with_error_correction_level(text, qrcode::EcLevel::L).ok()?;
        Some(Rc::new(Qr { side: code.width(), dark: code.to_colors().iter().map(|c| *c == qrcode::Color::Dark).collect() }))
    }

    /// Each row's dark runs: (row, first module, how many).
    fn runs(&self) -> Vec<(usize, usize, usize)> {
        let mut out = vec![];
        for (y, row) in self.dark.chunks(self.side).enumerate() {
            let mut x = 0;
            while x < row.len() {
                let n = row[x..].iter().take_while(|d| **d).count();
                if n > 0 {
                    out.push((y, x, n));
                }
                x += n.max(1);
            }
        }
        out
    }
}

/// Black on white in both themes, on whole screen pixels so no module blurs.
fn qr(code: Rc<Qr>) -> impl IntoElement {
    let modules = code.side + QR_QUIET * 2;
    let side = QR_SIDE.max(modules as f32 * QR_MODULE);
    let art = canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let scale = window.scale_factor();
            let m = (side * scale / modules as f32).floor() / scale;
            let snap = |v: Pixels| px((v.as_f32() * scale).round() / scale);
            let pad = (side - m * code.side as f32) / 2.;
            let (left, top) = (snap(b.origin.x + px(pad)), snap(b.origin.y + px(pad)));
            for (y, x, n) in code.runs() {
                let at = point(left + px(x as f32 * m), top + px(y as f32 * m));
                window.paint_quad(fill(Bounds::new(at, gpui_kit::size(px(n as f32 * m), px(m))), black()));
            }
        },
    );
    div().id("phones-qr").node(Role::Image, "Pairing code").flex_none().size(px(side)).rounded(px(9.)).bg(white()).child(art.size_full())
}

// ------------------------------------------------------------------ the page

pub fn page(w: &mut SettingsWindow, t: &Theme, window: &mut Window, cx: &mut Cx) -> AnyElement {
    let scroll = w.phones.scroll.clone();
    let list = div().id("phones-page").flex_1().min_h_0().overflow_y_scroll().track_scroll(&scroll).flex().flex_col().px(px(28.)).pt(px(4.)).pb(px(28.));
    if w.phones.down {
        return list.child(unanswered(w, t, cx)).into_any_element();
    }
    if w.phones.data.is_none() {
        return list.child(blank(t).child("Asking the board…")).into_any_element();
    }
    w.phones.expire(fmt::now());
    let mut parts = vec![access_card(w, t, cx)];
    let mut panel_at = 0;
    if w.phones.on() || w.phones.phones().next().is_some() {
        parts.push(heading(w, t, cx));
        panel_at = parts.len();
        parts.extend(panel(w, t, cx).map(|p| div().flex_none().pb(px(12.)).child(p).into_any_element()));
        parts.push(paired_card(w, t, cx));
    }
    let away_at = parts.len();
    parts.push(away_card(w, t, cx));
    // the list has no size to scroll in until it has been drawn once
    if w.phones.reveal.is_some() && scroll.bounds().size.height == px(0.) {
        cx.on_next_frame(window, |_, _, cx| cx.notify());
    } else {
        match w.phones.reveal.take() {
            Some(Part::Panel) => scroll.scroll_to_item(panel_at),
            Some(Part::Away) => scroll.scroll_to_item(away_at),
            None => {}
        }
    }
    match w.phones.focus_next.take() {
        Some(Focus::On(key)) => {
            let h = w.phones.handle(&key, cx);
            window.focus(&h, cx);
        }
        Some(Focus::FromCode) => {
            let from = [CANCEL, COPY].map(|k| w.phones.handle(k, cx));
            if from.iter().any(|h| h.is_focused(window)) {
                let h = w.phones.handle(DENY, cx);
                window.focus(&h, cx);
            }
        }
        None => {}
    }
    list.children(parts).into_any_element()
}

fn blank(t: &Theme) -> Div {
    div().py(px(40.)).px(px(16.)).flex().flex_col().items_center().gap(px(12.)).text_color(t.muted)
}

fn unanswered(w: &mut SettingsWindow, t: &Theme, cx: &mut Cx) -> AnyElement {
    let busy = w.phones.busy.contains(&Busy::Loading);
    let again = act(w, t, "phones-again", "phones-again", if busy { "Trying…" } else { "Try again" }, Kind::Secondary, Size::Small, cx);
    blank(t)
        .child("The board isn't answering")
        .child(again.on_click(cx.listener(|w, _, _, cx| {
            if w.phones.busy.insert(Busy::Loading) {
                w.phones.say("Trying…");
                load(w, cx);
                cx.notify();
            }
        })))
        .into_any_element()
}

/// A button the page can give the keyboard to.
#[allow(clippy::too_many_arguments)]
fn act(w: &mut SettingsWindow, t: &Theme, id: &str, key: &str, label: &str, kind: Kind, size: Size, cx: &Cx) -> Stateful<Div> {
    let h = w.phones.handle(key, cx);
    kit::button(t, SharedString::from(id.to_string()), label.to_string(), kind, size).track_focus(&h)
}

fn heading(w: &mut SettingsWindow, t: &Theme, cx: &mut Cx) -> AnyElement {
    let more = w.phones.panel == Panel::None && w.phones.phones().next().is_some();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(px(12.))
        .min_h(px(26.))
        .mt(px(20.))
        .mb(px(8.))
        .px(px(4.))
        .child(div().font_weight(FontWeight::SEMIBOLD).child("Paired phones"))
        .when(more, |d| d.child(pair_button(w, t, Kind::Secondary, cx)))
        .into_any_element()
}

fn pair_button(w: &mut SettingsWindow, t: &Theme, kind: Kind, cx: &mut Cx) -> AnyElement {
    let making = w.phones.busy.contains(&Busy::Making);
    let button = act(w, t, PAIR, PAIR, if making { "Making a code…" } else { "Pair a phone" }, kind, Size::Small, cx);
    if !w.phones.can_pair() && !making {
        return kit::disabled(button).into_any_element();
    }
    button.on_click(cx.listener(|w, _, _, cx| pair(w, cx))).into_any_element()
}

/// Off and On. The arrow keys switch it too; `None` can't be switched.
fn switch(w: &mut SettingsWindow, t: &Theme, id: &'static str, on: bool, turn: Option<fn(&mut SettingsWindow, bool, &mut Cx)>, cx: &mut Cx) -> AnyElement {
    let handles = [0, 1].map(|i| w.phones.handle(&format!("{id}-{i}"), cx));
    let seg = kit::seg(t, id, &["Off", "On"], on as usize, |i, item| {
        let item = item.track_focus(&handles[i]);
        match turn {
            Some(turn) => item.on_click(cx.listener(move |w, _, _, cx| turn(w, i == 1, cx))),
            None => kit::disabled(item),
        }
    });
    seg.when_some(turn, |d, turn| {
        d.on_key_down(cx.listener(move |w, e: &KeyDownEvent, window, cx| {
            let to = match e.keystroke.key.as_str() {
                "left" | "up" => false,
                "right" | "down" => true,
                _ => return,
            };
            cx.stop_propagation();
            window.focus(&handles[to as usize], cx);
            turn(w, to, cx);
        }))
    })
    .into_any_element()
}

/// A row's name and what it means.
fn words(t: &Theme, title: &str, note: &str, min: f32) -> Div {
    div()
        .flex_1()
        .min_w(px(min))
        .max_w(px(LINE_W))
        .flex()
        .flex_col()
        .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
        .when(!note.is_empty(), |d| d.child(div().text_size(px(12.)).line_height(px(16.)).text_color(t.muted).child(note.to_string())))
}

/// A row under a switch: what it's about, and how it stands.
fn stands(t: &Theme, id: &str, label: &str, note: &str, dot: AnyElement, state: &str) -> AnyElement {
    row(t, id, false)
        .justify_between()
        .child(words(t, label, note, 150.))
        .child(crate::settings::controls().gap(px(7.)).text_size(px(12.)).text_color(t.text_2).child(dot).child(state.to_string()))
        .into_any_element()
}

/// Amber: a switch that's on and not working, and Try again.
fn trouble(w: &mut SettingsWindow, t: &Theme, id: &str, title: &str, note: &str, away: bool, cx: &mut Cx) -> AnyElement {
    let busy = w.phones.busy.contains(if away { &Busy::CheckAway } else { &Busy::CheckAccess });
    let again = format!("{id}-again");
    let button = act(w, t, &again, &again, if busy { "Checking…" } else { "Try again" }, Kind::Primary, Size::Small, cx);
    row(t, id, false)
        .justify_between()
        .bg(t.warn_soft)
        .child(
            div()
                .flex_1()
                .min_w(px(200.))
                .max_w(px(LINE_W))
                .flex()
                .flex_col()
                .child(div().font_weight(FontWeight::SEMIBOLD).child(title.to_string()))
                .child(div().text_size(px(12.)).line_height(px(16.)).text_color(t.warn_fg).child(note.to_string())),
        )
        .child(button.on_click(cx.listener(move |w, _, _, cx| check(w, away, cx))))
        .into_any_element()
}

/// Red: something pressed that didn't happen.
fn bad(t: &Theme, text: &str) -> Div {
    div().px(px(16.)).py(px(8.)).bg(t.down_soft).text_color(t.down).text_size(px(12.)).line_height(px(17.)).child(text.to_string())
}

fn live_dot(t: &Theme, id: &'static str) -> AnyElement {
    let dot = kit::dot(t.accent, 7.);
    if cfg!(test) {
        return dot.into_any_element();
    }
    dot.with_animation(id, Animation::new(Duration::from_millis(1600)).repeat(), |d, x| d.opacity(0.65 + 0.35 * (x * std::f32::consts::TAU).cos())).into_any_element()
}

fn access_card(w: &mut SettingsWindow, t: &Theme, cx: &mut Cx) -> AnyElement {
    let on = w.phones.on();
    let note = if !on && w.phones.phones().next().is_some() { "Your paired phones can't connect until this is on." } else { ACCESS };
    let seg = switch(w, t, "phones-access", on, Some(turn_access), cx);
    let mut card = kit::card(t).flex_none().overflow_hidden().child(row(t, "phones-access-row", true).justify_between().child(words(t, "Phone access", note, 224.)).child(seg));
    card = match w.phones.net() {
        Net::Off => card,
        Net::Starting => card.child(stands(t, "phones-net", "This network", "", live_dot(t, "phones-starting"), "Starting…")),
        Net::Ok { address, why } => {
            card.child(stands(t, "phones-net", "This network", &[Some(address), why].into_iter().flatten().collect::<Vec<_>>().join(" · "), kit::dot(t.up, 7.).into_any_element(), "Phones can connect"))
        }
        Net::Unsigned => card.child(stands(t, "phones-net", "This network", computer!("This build isn't signed, so only simulators on this ", " can connect."), kit::dot(t.faint, 7.).into_any_element(), "Not used")),
        Net::Down(why) => {
            let warn = trouble(w, t, "phones-net", UNREACHED, &why, false, cx);
            card.child(warn)
        }
    };
    card.when_some(w.phones.access_failed.as_ref(), |c, e| c.child(bad(t, e))).into_any_element()
}

fn away_card(w: &mut SettingsWindow, t: &Theme, cx: &mut Cx) -> AnyElement {
    let (on, note) = (w.phones.away_on(), w.phones.away_line());
    let turn: Option<fn(&mut SettingsWindow, bool, &mut Cx)> = (w.phones.on() && !w.phones.unsigned()).then_some(turn_away);
    let seg = switch(w, t, "phones-away", on, turn, cx);
    let mut card = kit::card(t).flex_none().mt(px(20.)).overflow_hidden().child(row(t, "phones-away-row", true).justify_between().child(words(t, "Access away from home", note, 224.)).child(seg));
    card = match w.phones.away_row() {
        Away::Off => card,
        Away::Connecting => card.child(stands(t, "phones-tailscale", "Tailscale", "", live_dot(t, "phones-connecting"), "Connecting…")),
        Away::Ok(host) => card.child(stands(t, "phones-tailscale", "Tailscale", &host, kit::dot(t.up, 7.).into_any_element(), "Connected")),
        // off, with Tailscale's entry left behind: turning it off again is what clears it
        Away::Down(title, note) if !on => card.child(row(t, "phones-tailscale", false).bg(t.warn_soft).child(words(t, &title, &note, 200.))),
        Away::Down(title, note) => {
            let warn = trouble(w, t, "phones-tailscale", &title, &note, true, cx);
            card.child(warn)
        }
    };
    card.when_some(w.phones.away_failed.as_ref(), |c, e| c.child(bad(t, e))).into_any_element()
}

/// A phone's picture in a square.
fn tile(t: &Theme, bg: Hsla) -> Div {
    div().size(px(30.)).flex().flex_none().items_center().justify_center().rounded(px(7.)).bg(bg).child(kit::icon(Icon::Phone, 16., t.text_2))
}

fn shell(t: &Theme, id: &'static str, label: &str) -> Stateful<Div> {
    div().id(id).node(Role::Group, label.to_string()).flex().flex_col().rounded(px(12.)).border_1().border_color(t.accent_line).bg(t.accent_soft).overflow_hidden()
}

fn head(text: &str) -> Div {
    div().text_size(px(14.)).line_height(px(20.)).font_weight(FontWeight::SEMIBOLD).child(text.to_string())
}

/// A title, its words and its buttons.
fn asker(lead: Option<Div>, text: Div, buttons: Vec<AnyElement>) -> Div {
    div().flex().flex_wrap().items_center().justify_end().gap(px(12.)).px(px(16.)).py(px(14.)).child(
        div().flex().flex_1().min_w(px(240.)).items_start().gap(px(12.)).children(lead).child(text.flex_1().min_w_0().max_w(px(LINE_W)).flex().flex_col().gap(px(4.))),
    ).child(crate::settings::controls().children(buttons))
}

fn panel(w: &mut SettingsWindow, t: &Theme, cx: &mut Cx) -> Option<AnyElement> {
    Some(match w.phones.panel.clone() {
        Panel::None => {
            let text = w.phones.code_failed.clone()?;
            kit::card(t).overflow_hidden().child(bad(t, &text)).into_any_element()
        }
        Panel::Code { link, expires, unsigned } => code_panel(w, t, &link, &expires, unsigned, cx),
        Panel::Ask { ask, failed } => ask_panel(w, t, &ask, failed, cx),
        Panel::Ended { title, body } => {
            let making = w.phones.busy.contains(&Busy::Making);
            let no = act(w, t, CANCEL, CANCEL, "Cancel", Kind::Secondary, Size::Regular, cx).on_click(cx.listener(|w, _, _, cx| cancel(w, cx)));
            let new = act(w, t, "phones-new-code", "phones-new-code", if making { "Making a code…" } else { "Show a new code" }, Kind::Primary, Size::Regular, cx);
            let new = if w.phones.can_pair() { new.on_click(cx.listener(|w, _, _, cx| pair(w, cx))) } else { kit::disabled(new) };
            let text = div().child(head(&title)).child(div().text_color(t.text_2).child(body));
            shell(t, "phones-ended", &title).child(asker(None, text, vec![no.into_any_element(), new.into_any_element()])).into_any_element()
        }
    })
}

fn code_panel(w: &mut SettingsWindow, t: &Theme, link: &str, expires: &str, unsigned: bool, cx: &mut Cx) -> AnyElement {
    let title = if unsigned { "Open this link in Taskboard on a simulator" } else { "Scan this with Taskboard on your iPhone" };
    let no = act(w, t, CANCEL, CANCEL, "Cancel", Kind::Secondary, Size::Small, cx).on_click(cx.listener(|w, _, _, cx| cancel(w, cx)));
    let (dot, state) = if w.phones.can_pair() { (live_dot(t, "phones-waiting"), "Waiting for a phone…") } else { (kit::dot(t.warn, 7.).into_any_element(), computer!("Phones can't reach this ", " right now")) };
    let how = div()
        .flex_1()
        .min_w(px(160.))
        .flex()
        .flex_col()
        .gap(px(10.))
        .text_color(t.text_2)
        .map(|d| if unsigned { d.child(link_box(w, t, link, cx)) } else { d.child(computer!("The iPhone has to be on the same network as this ", ".")) })
        .child(format!("Works once, until {}.", fmt::hhmm(expires)))
        .child(div().flex().items_center().gap(px(8.)).text_color(t.text).font_weight(FontWeight::MEDIUM).child(dot).child(state));
    let code = w.phones.qr.clone().map(qr);
    let scan = div().flex().flex_wrap().items_center().gap_x(px(20.)).gap_y(px(14.));
    // a simulator has no camera: its link comes first
    let scan = if unsigned { scan.child(how.min_w(px(256.))).children(code) } else { scan.children(code).child(how) };
    shell(t, "phones-code", title)
        .gap(px(14.))
        .px(px(16.))
        .py(px(14.))
        .child(div().flex().items_center().justify_between().gap(px(12.)).child(head(title).flex_1().min_w_0()).child(no))
        .child(scan)
        .into_any_element()
}

fn link_box(w: &mut SettingsWindow, t: &Theme, link: &str, cx: &mut Cx) -> AnyElement {
    let copied = w.was_copied(link);
    let text = link.to_string();
    let copy = act(w, t, COPY, COPY, if copied { "✓ Copied" } else { "Copy link" }, Kind::Secondary, Size::Small, cx).on_click(cx.listener(move |w, _, _, cx| {
        w.copy(text.clone(), cx);
        w.phones.say("Copied");
    }));
    div()
        .flex()
        .items_center()
        .gap(px(8.))
        .pl(px(10.))
        .pr(px(6.))
        .py(px(6.))
        .rounded(px(8.))
        .border_1()
        .border_color(t.accent_line)
        .bg(t.card)
        .child(div().id("phones-link").node(Role::Label, link.to_string()).flex_1().min_w_0().truncate().font_family(t.mono_font.clone()).text_size(px(12.)).text_color(t.text).child(link.to_string()))
        .child(copy)
        .into_any_element()
}

fn ask_panel(w: &mut SettingsWindow, t: &Theme, ask: &Value, failed: Option<String>, cx: &mut Cx) -> AnyElement {
    let title = format!("Pair {}?", s(ask, "name"));
    let check = s(ask, "check");
    let key = if s(ask, "key_type") == "secure_enclave" { "Secure Enclave key" } else { "Software key, as simulators have" };
    let confirming = w.phones.busy.contains(&Busy::Confirming);
    let no = act(w, t, DENY, DENY, "Don't pair", Kind::Secondary, Size::Regular, cx).on_click(cx.listener(|w, _, _, cx| decide(w, false, cx)));
    let yes = act(w, t, "phones-confirm", "phones-confirm", if confirming { "Pairing…" } else { "Confirm" }, Kind::Primary, Size::Regular, cx).on_click(cx.listener(|w, _, _, cx| decide(w, true, cx)));
    let text = div()
        .child(head(&title))
        .child(div().text_color(t.text_2).child(computer!("Confirm only if the iPhone shows this number too. It will be able to start work on this ", ".")))
        .child(div().id("phones-check").node(Role::Label, spoken(check)).my(px(4.)).text_size(px(20.)).line_height(px(26.)).font_weight(FontWeight::BOLD).child(digits(check)))
        .child(div().text_size(px(12.)).text_color(t.muted).child(format!("Waits until {} · {key}", fmt::hhmm(s(ask, "expires_at")))))
        .when(!w.phones.can_pair(), |d| {
            d.child(div().flex().items_center().gap(px(7.)).text_color(t.text_2).child(kit::dot(t.warn, 7.)).child(div().flex_1().min_w_0().child(computer!("You can confirm now. Pairing finishes when the iPhone reaches this ", " again."))))
        });
    shell(t, "phones-ask", &title)
        .child(asker(Some(tile(t, t.card)), text, vec![no.into_any_element(), yes.into_any_element()]))
        .when_some(failed, |d, e| d.child(bad(t, &e).border_t_1().border_color(t.divider)))
        .into_any_element()
}

/// The number, each digit as wide as the next so it compares with the phone's at a glance.
fn digits(check: &str) -> Div {
    div().flex().children(grouped(check).chars().map(|c| div().flex().justify_center().w(px(if c == ' ' { 7. } else { 13.5 })).child(c.to_string())))
}

fn paired_card(w: &mut SettingsWindow, t: &Theme, cx: &mut Cx) -> AnyElement {
    let phones: Vec<(String, String, String)> = w.phones.phones().map(|p| (s(p, "id").to_string(), s(p, "name").to_string(), w.phones.phone_line(p))).collect();
    let card = kit::card(t).flex_none().overflow_hidden();
    let base = |id: String, first: bool| row(t, &id, first).justify_between().gap_x(px(12.)).min_h(px(56.));
    if phones.is_empty() {
        let pair = (w.phones.panel == Panel::None).then(|| pair_button(w, t, Kind::Primary, cx));
        return card.child(base("phones-none".into(), true).child(div().text_size(px(12.)).text_color(t.muted).child("No phones paired yet")).children(pair)).into_any_element();
    }
    let mut rows = vec![];
    for (n, (id, name, note)) in phones.into_iter().enumerate() {
        let asking = w.phones.removing.as_ref().is_some_and(|r| r.id == id);
        let lead = |bg: Hsla, title: String, note: String, color: Hsla| {
            div().flex().flex_1().min_w(px(200.)).items_center().gap(px(12.)).child(tile(t, bg)).child(
                div()
                    .flex_1()
                    .min_w_0()
                    .max_w(px(LINE_W))
                    .flex()
                    .flex_col()
                    .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(div().text_size(px(12.)).line_height(px(16.)).text_color(color).child(note)),
            )
        };
        let shell = base(format!("phones-row-{id}"), n == 0);
        rows.push(if asking {
            let busy = w.phones.busy.contains(&Busy::Removing);
            let h = w.phones.handle("phones-remove-yes", cx);
            let yes = kit::filled(t, "phones-remove-yes", if busy { "Removing…" } else { "Remove phone" }, t.down, t.on_status).h(px(24.)).px(px(8.)).text_size(px(12.)).track_focus(&h);
            let no = act(w, t, KEEP, KEEP, "Cancel", Kind::Secondary, Size::Small, cx);
            let title = format!("Remove {name}?");
            shell
                .node(Role::Group, title.clone())
                .bg(t.down_soft)
                .child(lead(t.card, title, "It loses this board at once. To use it again, pair it with a new code.".into(), t.text_2))
                .child(crate::settings::controls().child(yes.on_click(cx.listener(|w, _, _, cx| remove(w, cx)))).child(no.on_click(cx.listener(|w, _, _, cx| keep(w, cx)))))
                .into_any_element()
        } else {
            let (key, target) = (remove_key(&id), id.clone());
            let button = act(w, t, &key, &key, "Remove", Kind::Danger, Size::Small, cx).aria_label(format!("Remove {name}"));
            shell.node(Role::Group, name.clone()).child(lead(t.panel_2, name, note, t.muted)).child(button.on_click(cx.listener(move |w, _, _, cx| ask_remove(w, target.clone(), cx)))).into_any_element()
        });
        rows.extend(w.phones.remove_failed.as_ref().filter(|(f, _)| *f == id).map(|(_, e)| bad(t, e).border_t_1().border_color(t.divider).into_any_element()));
    }
    card.children(rows).into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::core::prelude::v1::test;
    use crate::parity::{Recording, settle};
    use chrono::TimeDelta;
    use gpui_kit::{TestAppContext, WindowHandle};
    use std::sync::Arc;

    type Win = WindowHandle<SettingsWindow>;

    fn iso(minutes: i64) -> String {
        (fmt::now() + TimeDelta::minutes(minutes)).to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
    }

    fn phone(id: &str, name: &str) -> Value {
        json!({"id": id, "name": name, "model": "iPhone18,1", "key_type": "secure_enclave", "paired_at": iso(-60), "last_seen": iso(-5)})
    }

    fn healthy(phones: Value) -> Value {
        json!({"on": true, "state": "healthy", "why": null, "url": "https://192.168.1.20:7443", "away": {"on": false, "state": "off", "why": null, "url": null}, "phones": phones, "pending": null})
    }

    fn off(phones: Value) -> Value {
        json!({"on": false, "state": "off", "why": null, "url": null, "away": {"on": false, "state": "off", "why": null, "url": null}, "phones": phones, "pending": null})
    }

    fn unsigned() -> Value {
        let mut v = healthy(json!([]));
        v["url"] = json!("http://localhost:7443");
        v
    }

    fn asks(mut v: Value) -> Value {
        v["pending"] = json!({"pairing": "p1", "name": "iPhone Air", "model": "iPhone18,4", "key_type": "secure_enclave", "check": "418203", "expires_at": iso(2)});
        v
    }

    fn with_away(state: &str, why: Option<&str>) -> Value {
        let mut v = healthy(json!([]));
        v["away"] = json!({"on": true, "state": state, "why": why, "url": "https://mac-studio.example.ts.net:8444"});
        v
    }

    fn state(v: Value) -> State {
        let mut st = State::default();
        st.take(v, fmt::now());
        st
    }

    /// Settings open on Phones, with `/phones` answering `v`.
    fn open(cx: &mut TestAppContext, v: Value) -> (Win, Arc<Recording>) {
        let (w, rec) = crate::settings::tests::window(cx);
        rec.answer("phones", v);
        w.update(cx, |w, _, cx| {
            w.show_phones();
            load(w, cx);
        })
        .unwrap();
        settle(cx);
        w.update(cx, |w, _, _| w.phones.said.clear()).unwrap();
        rec.clear();
        (w, rec)
    }

    fn go(w: &Win, cx: &mut TestAppContext, f: impl FnOnce(&mut SettingsWindow, &mut Cx)) {
        w.update(cx, |w, _, cx| f(w, cx)).unwrap();
        settle(cx);
    }

    fn reads<T>(w: &Win, cx: &mut TestAppContext, f: impl FnOnce(&State) -> T) -> T {
        w.update(cx, |w, _, _| f(&w.phones)).unwrap()
    }

    fn focused(w: &Win, cx: &mut TestAppContext) -> Option<String> {
        w.update(cx, |w, window, _| w.phones.handles.iter().find(|(_, h)| h.is_focused(window)).map(|(k, _)| k.clone())).unwrap()
    }

    fn said(w: &Win, cx: &mut TestAppContext, what: &str) -> usize {
        reads(w, cx, |st| st.said.iter().filter(|x| *x == what).count())
    }

    #[test]
    fn an_address_loses_its_scheme_and_port() {
        assert_eq!(host("https://192.168.1.20:7443"), "192.168.1.20");
        assert_eq!(host("http://localhost:7443/"), "localhost");
        assert_eq!(host("https://[fe80::1]:7443"), "fe80::1");
        assert_eq!(host("https://mac-studio.example.ts.net:8444"), "mac-studio.example.ts.net");
    }

    #[test]
    fn a_check_number_reads_in_groups_and_aloud_by_digit() {
        assert_eq!(grouped("418203"), "418 203");
        assert_eq!(grouped("41"), "41");
        assert_eq!(spoken("418203"), "Number 4 1 8 2 0 3");
    }

    #[test]
    fn the_network_row_follows_the_board() {
        assert_eq!(state(off(json!([]))).net(), Net::Off);
        assert_eq!(state(healthy(json!([]))).net(), Net::Ok { address: "192.168.1.20".into(), why: None });
        assert_eq!(state(unsigned()).net(), Net::Unsigned);
        let mut down = healthy(json!([]));
        (down["state"], down["why"], down["url"]) = (json!("down"), json!("This Mac isn't on a local network."), Value::Null);
        let down = state(down);
        assert_eq!(down.net(), Net::Down("This Mac isn't on a local network.".into()));
        assert!(!down.can_pair());
    }

    #[test]
    fn the_away_row_names_the_trouble_and_then_what_to_do() {
        assert_eq!(state(with_away("healthy", None)).away_row(), Away::Ok("mac-studio.example.ts.net".into()));
        assert_eq!(
            state(with_away("down", Some("Tailscale is signed out. Sign in to it on this Mac."))).away_row(),
            Away::Down("Tailscale is signed out".into(), "Sign in to it on this Mac. Phones on this network don't need it.".into())
        );
        assert_eq!(state(with_away("down", Some("Tailscale didn't answer in time."))).away_row(), Away::Down("Tailscale didn't answer in time".into(), "Phones on this network don't need it.".into()));
    }

    #[test]
    fn the_away_switch_says_what_it_needs() {
        assert_eq!(state(off(json!([]))).away_line(), "Needs phone access on.");
        assert_eq!(state(unsigned()).away_line(), "Needs a signed build.");
        assert_eq!(state(healthy(json!([]))).away_line(), AWAY);
        assert_eq!(state(with_away("healthy", None)).away_line(), AWAY_STEPS);
    }

    #[test]
    fn phones_with_one_name_say_when_each_was_paired() {
        let st = state(healthy(json!([phone("a", "iPhone Air"), phone("b", "iPhone Air"), phone("c", "iPhone 13 mini")])));
        let lines: Vec<String> = st.phones().map(|p| st.phone_line(p)).collect();
        assert!(!lines[0].contains("Paired"), "newest first, one of a kind: {}", lines[0]);
        assert!(lines[1].contains(" · Paired ") && lines[2].contains(" · Paired "), "{lines:?}");
        let mut new = phone("d", "iPhone");
        new["last_seen"] = new["paired_at"].clone();
        assert!(st.phone_line(&new).starts_with("Paired "), "not seen since it was paired");
    }

    #[test]
    fn a_qr_code_draws_every_dark_module_once() {
        let q = Qr::new("taskboard-pair://v1?mac=mac_1&code=abc").unwrap();
        assert_eq!(q.dark.len(), q.side * q.side);
        let drawn: usize = q.runs().iter().map(|(_, _, n)| n).sum();
        assert_eq!(drawn, q.dark.iter().filter(|d| **d).count());
        assert_eq!(q.runs()[0], (0, 0, 7), "the top left finder");
    }

    #[gpui_kit::test]
    fn pairing_shows_a_code_then_the_phone_and_confirms_it(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, healthy(json!([])));
        rec.answer("phones/pair", json!({"link": "taskboard-pair://v1?code=abc", "expires_at": iso(5)}));
        go(&w, cx, pair);
        assert!(reads(&w, cx, |st| matches!(&st.panel, Panel::Code { unsigned: false, .. }) && st.qr.is_some()));
        assert_eq!(focused(&w, cx).as_deref(), Some(CANCEL));

        rec.answer("phones", asks(healthy(json!([]))));
        go(&w, cx, |w, cx| load(w, cx));
        go(&w, cx, |w, cx| load(w, cx));
        assert_eq!(reads(&w, cx, State::asking), 1, "the sidebar counts it");
        assert_eq!(focused(&w, cx).as_deref(), Some(DENY), "never Confirm");
        assert_eq!(said(&w, cx, "Pair iPhone Air? Number 4 1 8 2 0 3"), 1, "told once");

        rec.answer("phones/pair/p1/confirm", healthy(json!([phone("a", "iPhone Air")])));
        rec.answer("phones", healthy(json!([phone("a", "iPhone Air")])));
        go(&w, cx, |w, cx| decide(w, true, cx));
        assert_eq!(rec.last("phones/pair/p1/confirm"), Some(json!({})));
        assert_eq!(reads(&w, cx, |st| (st.panel.clone(), st.phones().count())), (Panel::None, 1));
        assert_eq!(said(&w, cx, "iPhone Air is paired"), 1);
        assert_eq!(focused(&w, cx).as_deref(), Some(PAIR));
    }

    #[gpui_kit::test]
    fn a_confirm_that_fails_keeps_the_question(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, asks(healthy(json!([]))));
        rec.refuse("phones/pair/p1/confirm", 0, "");
        go(&w, cx, |w, cx| decide(w, true, cx));
        go(&w, cx, |w, cx| load(w, cx));
        let note = reads(&w, cx, |st| if let Panel::Ask { failed, .. } = &st.panel { failed.clone() } else { None });
        assert_eq!(note.as_deref(), Some("iPhone Air wasn't paired: the board didn't answer."));
    }

    #[gpui_kit::test]
    fn esc_declines_the_phone_that_asks(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, asks(healthy(json!([]))));
        rec.answer("phones/pair/p1/decline", healthy(json!([])));
        w.update(cx, |w, window, cx| window.focus(&w.phones.handle(DENY, cx), cx)).unwrap();
        cx.simulate_keystrokes(w.into(), "escape");
        settle(cx);
        assert_eq!(rec.last("phones/pair/p1/decline"), Some(json!({})));
        assert_eq!(rec.last("phones/pair/p1/confirm"), None);
        assert_eq!(reads(&w, cx, |st| st.panel.clone()), Panel::None);
    }

    #[gpui_kit::test]
    fn opening_the_section_brings_a_question_into_view(cx: &mut TestAppContext) {
        let (w, _) = open(cx, asks(healthy(json!([]))));
        w.update(cx, |w, _, cx| {
            w.phones.unseen();
            w.phones.scroll = ScrollHandle::new();
            w.phones.seen();
            cx.notify();
        })
        .unwrap();
        settle(cx);
        // the test draws no next frame of its own
        w.update(cx, |_, _, cx| cx.notify()).unwrap();
        settle(cx);
        let (page, panel) = reads(&w, cx, |st| (st.scroll.bounds(), st.scroll.bounds_for_item(2).unwrap() + st.scroll.offset()));
        assert!(panel.top() >= page.top() && panel.bottom() <= page.bottom(), "{panel:?} in {page:?}");
    }

    #[gpui_kit::test]
    fn a_code_and_a_question_end_when_their_time_is_up(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, healthy(json!([])));
        rec.answer("phones/pair", json!({"link": "taskboard-pair://v1?code=abc", "expires_at": iso(5)}));
        go(&w, cx, pair);
        go(&w, cx, |w, _| w.phones.expire(fmt::now() + TimeDelta::minutes(6)));
        assert!(reads(&w, cx, |st| matches!(&st.panel, Panel::Ended { title, .. } if title.starts_with("The code stopped working at "))));

        rec.answer("phones", asks(healthy(json!([]))));
        go(&w, cx, |w, cx| load(w, cx));
        go(&w, cx, |w, _| w.phones.expire(fmt::now() + TimeDelta::minutes(6)));
        assert!(reads(&w, cx, |st| matches!(&st.panel, Panel::Ended { title, .. } if title.starts_with("iPhone Air wasn't confirmed by "))));
        assert_eq!(reads(&w, cx, State::asking), 0);
    }

    #[gpui_kit::test]
    fn an_unsigned_build_shows_the_link_and_a_signed_one_the_code_alone(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, unsigned());
        rec.answer("phones/pair", json!({"link": "taskboard-pair://v1?code=abc", "expires_at": iso(5)}));
        go(&w, cx, pair);
        assert!(reads(&w, cx, |st| matches!(&st.panel, Panel::Code { unsigned: true, .. })));
        assert!(reads(&w, cx, |st| st.handles.contains_key(COPY)), "Copy link is drawn");

        let (w, rec) = open(cx, healthy(json!([])));
        rec.answer("phones/pair", json!({"link": "taskboard-pair://v1?code=abc", "expires_at": iso(5)}));
        go(&w, cx, pair);
        w.update(cx, |w, window, cx| {
            let t = cx.global::<Theme>().clone();
            w.phones.handles.clear();
            let _ = page(w, &t, window, cx);
            assert!(!w.phones.handles.contains_key(COPY));
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn removing_a_phone_asks_first_and_ignores_a_double_click(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, healthy(json!([phone("a", "iPhone 13 mini"), phone("b", "iPhone Air")])));
        rec.answer("phones/b/remove", healthy(json!([phone("a", "iPhone 13 mini")])));
        go(&w, cx, |w, cx| ask_remove(w, "b".into(), cx));
        assert_eq!(focused(&w, cx).as_deref(), Some(KEEP));
        go(&w, cx, remove);
        assert_eq!(rec.last("phones/b/remove"), None, "too soon to be meant");

        go(&w, cx, |w, cx| {
            escape(w, cx);
        });
        assert_eq!(focused(&w, cx).as_deref(), Some("phones-remove-b"));

        go(&w, cx, |w, cx| ask_remove(w, "b".into(), cx));
        go(&w, cx, |w, cx| {
            w.phones.removing.as_mut().unwrap().asked = Instant::now().checked_sub(REMOVE_GUARD).unwrap();
            remove(w, cx);
        });
        assert_eq!(rec.last("phones/b/remove"), Some(json!({})));
        assert_eq!(reads(&w, cx, |st| st.phones().count()), 1);
        assert_eq!(focused(&w, cx).as_deref(), Some("phones-remove-a"));
    }

    #[gpui_kit::test]
    fn a_removal_that_fails_says_the_phone_still_has_the_board(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, healthy(json!([phone("a", "iPhone Air")])));
        rec.refuse("phones/a/remove", 0, "");
        go(&w, cx, |w, cx| {
            w.phones.removing = Some(Removing { id: "a".into(), asked: Instant::now().checked_sub(REMOVE_GUARD).unwrap() });
            remove(w, cx);
        });
        assert_eq!(reads(&w, cx, |st| st.remove_failed.clone()).unwrap().1, "iPhone Air wasn't removed and still has this board: the board didn't answer.");
    }

    #[gpui_kit::test]
    fn turning_phone_access_off_takes_the_away_switch_with_it(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, with_away("healthy", None));
        rec.answer("phones", off(json!([])));
        go(&w, cx, |w, cx| turn_access(w, false, cx));
        assert_eq!(rec.last("phones"), Some(json!({"on": false})));
        assert_eq!(reads(&w, cx, State::away_line), "Turned off with phone access. Needs phone access on.");
        assert_eq!(said(&w, cx, "Phone access is off, and so is access away from home"), 1);

        rec.answer("phones", healthy(json!([])));
        go(&w, cx, |w, cx| turn_access(w, true, cx));
        assert_eq!(rec.last("phones"), Some(json!({"on": true})), "the other switch is left for its own press");
        assert_eq!(reads(&w, cx, State::away_line), AWAY_LOST);
        assert_eq!(said(&w, cx, "Phones can connect on this network"), 1);

        rec.answer("phones", with_away("healthy", None));
        go(&w, cx, |w, cx| turn_away(w, true, cx));
        assert_eq!(rec.last("phones"), Some(json!({"away": true})));
        assert_eq!(reads(&w, cx, State::away_line), AWAY_STEPS);
        assert_eq!(said(&w, cx, "Tailscale is connected"), 1);
    }

    #[gpui_kit::test]
    fn access_away_from_home_is_out_of_reach_without_phone_access(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, off(json!([])));
        go(&w, cx, |w, cx| turn_away(w, true, cx));
        go(&w, cx, pair);
        assert!(rec.posts().is_empty(), "{:?}", rec.posts());
    }

    #[gpui_kit::test]
    fn an_answer_from_before_a_press_does_not_undo_it(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, off(json!([])));
        w.update(cx, |w, _, cx| {
            load(w, cx);
            rec.answer("phones", healthy(json!([])));
            turn_access(w, true, cx);
            assert_eq!(w.phones.net(), Net::Starting);
        })
        .unwrap();
        settle(cx);
        assert!(reads(&w, cx, State::on));
        assert!(reads(&w, cx, State::can_pair));
    }

    #[gpui_kit::test]
    fn a_board_that_does_not_answer_says_so_and_can_be_tried_again(cx: &mut TestAppContext) {
        let (w, rec) = open(cx, healthy(json!([])));
        rec.fail("phones", 0, "");
        go(&w, cx, |w, cx| load(w, cx));
        assert!(reads(&w, cx, |st| st.down));
        rec.heal();
        go(&w, cx, |w, cx| load(w, cx));
        assert!(reads(&w, cx, |st| !st.down && st.can_pair()));
    }
}

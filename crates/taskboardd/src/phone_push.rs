//! Notifications on paired phones (docs/PHONE-API.md, "Push notifications"): works out what should be on
//! each phone from the board as it is, compares that with what was sent (`phone_pushes`), and sends or
//! takes back the difference. So it doesn't matter where an item was handled, or whether the daemon was
//! running when it was.
//!
//! A write only wakes this thread. The board is read first, then Apple is talked to with nothing held,
//! so a slow or unreachable Apple holds up nothing else. What couldn't be sent is worked out again on
//! the next try: an item handled meanwhile is never sent.
//!
//! What already waited when a phone turned notifications (or a kind of them) on is marked `SEEN` and not
//! sent: the app shows it, and only what comes after is news.
//!
//! The words are `phone_push_text`'s, and Apple's side is `apns`'s.

use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::apns::{self, Client, Key, Push, Sent, Stand};
use crate::app::App;
use crate::phone_push_text::{withdrawal, About, Alert, Kind};
use crate::util::*;
use crate::{ask, board, design, fields, home, hours, human, monitor, p, phone_needs, phones};

/// `said` is `WORDING` and the hash of the words last sent under the key: empty until Apple took it, `SEEN`
/// when it waited before the phone asked for notifications. `gone_at` is since when it's to be taken back.
/// `phone_finished` is each goal that finished with phone access on, until it's `NEWS_FOR` old.
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS phone_pushes(
  phone TEXT NOT NULL, key TEXT NOT NULL, kind TEXT NOT NULL, said TEXT NOT NULL, stays INT NOT NULL DEFAULT 0,
  at TEXT NOT NULL, gone_at TEXT, PRIMARY KEY(phone, key));
CREATE TABLE IF NOT EXISTS phone_finished(goal INTEGER PRIMARY KEY, at TEXT NOT NULL);
";

/// `push_kinds`: the kinds the phone is caught up on, so what comes next in them is sent. `push_refused`:
/// the token Apple refused, with its environment, and when.
pub const ADDED: &[(&str, &str, &str)] = &[("phones", "push_kinds", "TEXT"), ("phones", "push_refused", "TEXT"), ("phones", "push_refused_at", "TEXT")];

const SEEN: &str = "seen";
/// Starts each `said`. An alert sent under another one, or none, was put another way by an older daemon:
/// it's on the phone already, so it's marked as said this way and not sent again.
const WORDING: &str = "2:";
/// How a broken main's alert key starts, before the break's number.
pub const BREAK: &str = "master:M";
/// What the idle alert said, until something runs: `{key, ready, up}`.
const IDLE: &str = "phone_idle";

/// Changes within this come as one look at the board.
const TOGETHER: f64 = 2.0;
/// How often the board is looked at while nothing is written: hours close and work goes idle by the clock.
const EVERY: Duration = Duration::from_secs(15);
/// How long work must be ready with nothing running before the phones hear of it.
const IDLE_AFTER: Duration = Duration::from_secs(600);
/// How often the Keychain is read again: while there's no key that works, and otherwise.
const KEY_AGAIN: Duration = Duration::from_secs(60);
const KEY_CHECK: Duration = Duration::from_secs(600);
/// The first wait after Apple couldn't take a push, doubled each time.
const WAIT: Duration = Duration::from_secs(5);
const WAIT_MOST: Duration = Duration::from_secs(900);
/// Days a finished goal or a failed release is still news.
const NEWS_FOR: i64 = 7;
/// Hours an alert Apple won't let the board take back is tried for.
const TAKE_BACK_FOR: i64 = 24;
/// Hours before a token Apple refused is tried again if the app still sends it.
const REFUSED_FOR: i64 = 24;
/// Keys in one background push, well inside Apple's limit.
const KEYS_MOST: usize = 100;

// ------------------------------------------------------------------ the key, as the rest of the board sees it

#[derive(Debug, Clone, PartialEq, Default)]
enum Have {
    #[default]
    Unread,
    No,
    Yes,
    Refused,
}

/// What push keeps in memory: whether this Mac has a key, and the tests' stand-in for Apple.
#[derive(Default)]
pub struct Pushes {
    have: Mutex<Have>,
    stand: Mutex<Option<(Key, Stand)>>,
}

impl Pushes {
    /// Sends to `stand` with `key` instead of to Apple with the Keychain's, for the tests.
    pub fn use_stand(&self, key: Key, stand: Stand) {
        *self.stand.lock() = Some((key, stand));
    }
}

/// The phone's `push` in `GET /phone/me`: whether notifications reach it, and why not.
pub fn state(app: &App, phone: &Row) -> Value {
    let (state, why) = match *app.pushes.have.lock() {
        Have::No => ("off", Some("This Mac isn't set up to send notifications.")),
        Have::Refused => ("off", Some("Apple didn't accept this Mac's push key.")),
        _ if phone.s("push_token").is_some() => ("on", None),
        _ if phone.s("push_refused").is_some() => ("refused", Some("Apple didn't accept this phone's notification token.")),
        _ => ("no_token", Some("This phone hasn't turned notifications on.")),
    };
    json!({"state": state, "why": why.map(crate::phone_net::here)})
}

/// `POST /phone/push`: the token Apple gave the phone. One Apple just refused stays refused.
pub fn register(app: &App, id: &str, body: &Value) -> Result<Value> {
    let token = body_str(body, "token").trim().to_ascii_lowercase();
    if token.is_empty() || token.len() > 200 || token.len() % 2 != 0 || !token.bytes().all(|b| b.is_ascii_hexdigit()) {
        return err(400, "`token` is the device token from Apple, in hex.");
    }
    let env = body_str(body, "environment");
    if !matches!(env.as_str(), "sandbox" | "production") {
        return err(400, "`environment` is \"sandbox\" or \"production\".");
    }
    let phone = found(app, id)?;
    let refused = phone.s("push_refused") == Some(token_name(&token, &env).as_str()) && phone.s("push_refused_at").is_some_and(|at| at > hours_ago(REFUSED_FOR).as_str());
    if !refused && (phone.s("push_token"), phone.s("push_env")) != (Some(token.as_str()), Some(env.as_str())) {
        app.db.tx(|| {
            // Apple gives a token to one install: a phone paired twice has it on its newest pairing.
            for other in app.db.q("SELECT id FROM phones WHERE push_token = ? AND id <> ?", p![token, id])? {
                forget_token(app, &other.st("id"))?;
            }
            app.db.update("phones", &json!(id), fields!["push_token" => token, "push_env" => env, "push_refused" => null, "push_refused_at" => null])
        })?;
    }
    Ok(state(app, &found(app, id)?))
}

/// `POST /phone/alerts`: which kinds the phone wants. All five, as they are after.
pub fn choose(app: &App, id: &str, body: &Value) -> Result<Value> {
    let phone = found(app, id)?;
    let mut now = choices(&phone);
    for kind in Kind::ALL {
        match body.get(kind.as_str()) {
            None => {}
            Some(Value::Bool(on)) => now[kind.as_str()] = json!(on),
            Some(_) => return err(400, format!("`{}` is true or false.", kind.as_str())),
        }
    }
    app.db.update("phones", &json!(id), fields!["alerts" => now.to_string()])?;
    Ok(now)
}

fn found(app: &App, id: &str) -> Result<Row> {
    phones::find(app, id)?.ok_or_else(|| ApiError::new(404, "That phone isn't paired."))
}

/// The phone's choices, each of the five there.
pub fn choices(phone: &Row) -> Value {
    let saved = jloads_obj(phone.s("alerts"));
    let mut all = phones::all_alerts();
    for (k, v) in all.as_object_mut().into_iter().flatten() {
        *v = saved.get(k).filter(|s| s.is_boolean()).cloned().unwrap_or(json!(true));
    }
    all
}

fn token_name(token: &str, env: &str) -> String {
    format!("{env} {token}")
}

fn hours_ago(n: i64) -> String {
    iso(now_ts() - n as f64 * 3600.0)
}

/// The phone's token and all that was sent to it are forgotten.
fn forget_token(app: &App, id: &str) -> Result<()> {
    app.db.update("phones", &json!(id), fields!["push_token" => null, "push_env" => null, "push_kinds" => null])?;
    forget(app, id)
}

/// Forgets what was sent to a phone (it was removed, or its token went).
pub fn forget(app: &App, id: &str) -> Result<()> {
    app.db.x("DELETE FROM phone_pushes WHERE phone = ?", p![id]).map(|_| ())
}

// ------------------------------------------------------------------ what waits

/// The name of one ask: `parts` say what it is and when it was asked, so it's the same after a put-off
/// or a restart, and another for the next question on the same task. Also a needs item's `key`.
pub fn ask_key(mac: &str, parts: &[&str]) -> String {
    let mut h = Sha256::new();
    for part in std::iter::once(&mac).chain(parts) {
        h.update((part.len() as u64).to_be_bytes());
        h.update(part.as_bytes());
    }
    format!("k_{}", &crate::phone_sign::b64(&h.finalize())[..16])
}

/// The key of what a task that needs the owner is asking now.
pub fn task_key(app: &App, mac: &str, t: &Row) -> Result<String> {
    let since = app.db.val("SELECT id || ' ' || at FROM task_states WHERE task_id = ? ORDER BY id DESC LIMIT 1", p![t.id()])?;
    let round = design::approval(t)["round"].to_string();
    let round = if design::waiting(t) { round.as_str() } else { "" };
    let asks = ask::card(t).to_string();
    Ok(ask_key(mac, &["task", &t.id().to_string(), &t.st("needs_reason"), since.as_str().unwrap_or(""), round, &t.st("question"), &asks]))
}

/// The key of a failed task: each failure is its own.
pub fn failed_key(mac: &str, t: &Row) -> String {
    ask_key(mac, &["failed", &t.id().to_string(), &t.st("finished_at")])
}

/// The key of a goal stopped for review after `wave`, finished `at`.
pub fn stage_key(mac: &str, goal: i64, wave: i64, at: &str) -> String {
    ask_key(mac, &["stage", &goal.to_string(), &wave.to_string(), at])
}

/// The key of a goal Claude planned that's ready to look over.
pub fn plan_key(mac: &str, g: &Row) -> String {
    ask_key(mac, &["plan", &g.id().to_string(), &g.st("created_at")])
}

/// One alert that should be on the phones that want its kind.
struct Up {
    alert: Alert,
    /// It's news, not something that waits: once sent it stays until the owner clears it.
    stays: bool,
}

/// What the alerts are made from, read once per look.
struct Look<'a> {
    app: &'a App,
    mac: String,
    name: String,
    up: Vec<Up>,
}

impl Look<'_> {
    fn add(&mut self, alert: Alert) {
        self.up.push(Up { alert, stays: false });
    }

    /// Everything that should be on a phone now.
    fn all(&mut self) -> Result<()> {
        self.needs()?;
        self.failed_tasks()?;
        self.stages()?;
        self.plans()?;
        self.releases()?;
        self.finished()
    }

    /// What's on Needs you, not put off: the tasks that ask something, and what's urgent.
    fn needs(&mut self) -> Result<()> {
        let app = self.app;
        let (items, _) = home::needs(app)?;
        let mut done = HashSet::new();
        for item in &items {
            let task = board::find_task(app, item["task"].as_str().and_then(home::number))?.filter(|t| t.s("status") == Some("needs"));
            // A broken main names the task that fixes it, and that task may ask something of its own.
            if item["urgent"] == true && (task.is_none() || is_break(item)) {
                self.urgent(item)?;
            }
            // A terminal the owner closed by hand isn't news to them.
            if let Some(t) = task.filter(|t| !home::quietly_stopped(&item["card"]) && done.insert(t.id())) {
                self.task(&t)?;
            }
        }
        Ok(())
    }

    fn task(&mut self, t: &Row) -> Result<()> {
        let goal = board::find_goal(self.app, t.i("goal_id"))?;
        let goal_name = goal.as_ref().map(|g| g.st("name"));
        let (title, project) = (t.st("title"), t.st("project"));
        let name = self.name.clone();
        let about = About {
            mac: &name,
            key: task_key(self.app, &self.mac, t)?,
            re: Some(human::task_ref(t)),
            goal: t.i("goal_id").map(|g| rf("goal", g)),
            goal_name: goal_name.as_deref(),
            project: Some(&project),
        };
        let alert = if t.b("lost") {
            about.terminal_closed(&title)
        } else if design::waiting(t) {
            about.design(&title)
        } else if human::is(t) {
            about.todo(&title)
        } else if monitor::asks_permission(t) {
            // Claude's own permission prompt: it shows on Needs you, and the phone isn't told.
            return Ok(());
        } else if home::agent_waiting(t) {
            about.question(&t.st("question"), &ask::card(t))
        } else {
            // It waits on the network or on Claude, and goes on by itself.
            return Ok(());
        };
        self.add(alert);
        Ok(())
    }

    fn urgent(&mut self, item: &Value) -> Result<()> {
        let name = self.name.clone();
        let key = item["key"].as_str().unwrap_or("");
        if let Some(id) = key.strip_prefix(BREAK).and_then(|n| n.parse::<i64>().ok()) {
            let Some(b) = self.app.db.q1("SELECT * FROM breaks WHERE id = ?", p![id])? else { return Ok(()) };
            let project = b.st("project");
            let about = About { mac: &name, key: ask_key(&self.mac, &["break", &id.to_string()]), project: Some(&project), ..Default::default() };
            self.add(about.main_broken(&broken_by(&b)));
            return Ok(());
        }
        let about = About {
            mac: &name,
            key: ask_key(&self.mac, &["urgent", item["id"].as_str().unwrap_or("")]),
            re: item["task"].as_str().or(item["goal"].as_str()).map(str::to_string),
            goal: item["goal"].as_str().map(str::to_string),
            project: item["project"].as_str(),
            ..Default::default()
        };
        self.add(about.urgent(item["text"].as_str().unwrap_or("")));
        Ok(())
    }

    /// Tasks an agent gave up on, until they're tried again or their goal goes on without them. One the
    /// owner stopped isn't news to them.
    fn failed_tasks(&mut self) -> Result<()> {
        for t in phone_needs::failed_tasks(self.app)? {
            if home::task_put_away(self.app, &t) {
                continue;
            }
            let name = self.name.clone();
            let about = About {
                mac: &name,
                key: failed_key(&self.mac, &t),
                re: Some(human::task_ref(&t)),
                goal: t.i("goal_id").map(|g| rf("goal", g)),
                goal_name: t.s("goal_name"),
                project: t.s("project"),
            };
            self.add(about.task_failed(&t.st("title"), &t.st("summary")));
        }
        Ok(())
    }

    /// Goals at a review stop, with a stage after it that waits.
    fn stages(&mut self) -> Result<()> {
        for s in phone_needs::stops(self.app)?.into_iter().filter(|s| s.kind == "review") {
            let (g, wave) = (&s.goal, s.wave);
            let Some(next) = s.next.filter(|_| !home::stage_put_off(self.app, g.id(), wave)) else { continue };
            let (name, goal_name, project, r) = (self.name.clone(), g.st("name"), g.st("project"), rf("goal", g.id()));
            let about = About { mac: &name, key: stage_key(&self.mac, g.id(), wave, &s.at), re: Some(r.clone()), goal: Some(r), goal_name: Some(&goal_name), project: Some(&project) };
            self.add(about.stage(wave, next));
        }
        Ok(())
    }

    /// Goals Claude planned that nobody has run yet, and the ones it couldn't plan.
    fn plans(&mut self) -> Result<()> {
        for g in phone_needs::ready_plans(self.app)? {
            if home::put_off_until(self.app, &format!("{}{}", home::PLAN_ID, g.id())).is_some() {
                continue;
            }
            let (name, goal_name, project, r) = (self.name.clone(), g.st("name"), g.st("project"), rf("goal", g.id()));
            let about = About { mac: &name, key: plan_key(&self.mac, &g), re: Some(r.clone()), goal: Some(r), goal_name: Some(&goal_name), project: Some(&project) };
            self.add(match (g.i("plan"), g.s("run_dropped")) {
                (Some(plan), Some(why)) => about.plan_dropped(plan, why),
                (plan, _) => about.plan_ready(plan, g.i0("n")),
            });
        }
        for t in self.app.db.q(
            "SELECT t.*, p.id AS plan, p.run_dropped FROM goal_plans p JOIN tasks t ON t.id = p.task_id WHERE p.state = 'planned' AND p.run = 0 \
             AND t.status = 'planned' AND COALESCE(t.start_at, '') = ''",
            p![],
        )? {
            let (name, project, title) = (self.name.clone(), t.st("project"), t.st("title"));
            let key = ask_key(&self.mac, &["goal-plan", &t.i0("plan").to_string(), "task"]);
            let about = About { mac: &name, key, re: Some(rf("task", t.id())), project: Some(&project), ..Default::default() };
            self.add(match t.s("run_dropped") {
                Some(why) => about.task_not_started(t.i0("plan"), &title, why),
                None => about.task_planned(t.i0("plan"), &title),
            });
        }
        for f in self.app.db.q("SELECT * FROM goal_plans WHERE state = 'failed'", p![])? {
            let (name, project, id) = (self.name.clone(), f.st("project"), f.id());
            let key = ask_key(&self.mac, &["goal-plan", &id.to_string(), &f.st("updated_at")]);
            self.add(About { mac: &name, key, project: Some(&project), ..Default::default() }.plan_failed(id, &f.st("words")));
        }
        Ok(())
    }

    fn releases(&mut self) -> Result<()> {
        for r in self.app.db.q("SELECT * FROM releases WHERE failed_at > ?", p![hours_ago(NEWS_FOR * 24)])? {
            let (name, project) = (self.name.clone(), r.st("project"));
            let about = About {
                mac: &name,
                key: ask_key(&self.mac, &["release", &r.id().to_string(), &r.st("failed_at")]),
                re: Some(rf("release", r.id())),
                project: Some(&project),
                ..Default::default()
            };
            let alert = about.release_failed(&r.st("name"), &r.st("failed_reason"));
            self.up.push(Up { alert, stays: true });
        }
        Ok(())
    }

    /// Goals that finished lately and still are. One that isn't any more is forgotten, so it's news again
    /// when it finishes.
    fn finished(&mut self) -> Result<()> {
        let app = self.app;
        for f in app.db.q("SELECT * FROM phone_finished", p![])? {
            let id = f.i0("goal");
            let goal = board::find_goal(app, Some(id))?;
            let old = f.st("at") < hours_ago(NEWS_FOR * 24);
            let Some(g) = goal.filter(|_| !old && board::goal_finished(app, id).unwrap_or(true)) else {
                if old {
                    app.db.x("UPDATE phone_pushes SET stays = 1 WHERE kind = 'finished' AND key = ?", p![finished_key(&self.mac, &f)])?;
                }
                app.db.x("DELETE FROM phone_finished WHERE goal = ?", p![id])?;
                continue;
            };
            let (name, goal_name, project, r) = (self.name.clone(), g.st("name"), g.st("project"), rf("goal", id));
            let about = About { mac: &name, key: finished_key(&self.mac, &f), re: Some(r.clone()), goal: Some(r), goal_name: Some(&goal_name), project: Some(&project) };
            self.add(about.finished(g.s("outcome").filter(|o| !o.trim().is_empty()).or(g.s("tldr")).unwrap_or("")));
        }
        Ok(())
    }
}

/// Whether a needs item is main being broken (`breaks`).
fn is_break(item: &Value) -> bool {
    item["key"].as_str().is_some_and(|k| k.starts_with(BREAK))
}

fn finished_key(mac: &str, f: &Row) -> String {
    ask_key(mac, &["finished", &f.i0("goal").to_string(), &f.st("at")])
}

/// A goal just finished (`board::on_goal_finished`): news for the phones, once for each time it does.
pub fn goal_finished(app: &App, goal: i64) -> Result<()> {
    if phones::on(app)? {
        app.db.x("INSERT OR IGNORE INTO phone_finished(goal, at) VALUES(?, ?)", p![goal, now_iso()])?;
    }
    Ok(())
}

/// What broke main, in a few words.
fn broken_by(b: &Row) -> String {
    if let Some(title) = b.s("verdict_title").filter(|t| !t.trim().is_empty()) {
        return title.to_string();
    }
    let checks = jloads_arr(b.s("checks"));
    let names: Vec<&str> = checks.iter().filter_map(|c| c.as_str().or(c["name"].as_str())).collect();
    match names.as_slice() {
        [] => "Its checks fail.".into(),
        [one] => format!("{one} fails."),
        [one, rest @ ..] => format!("{one} and {} more fail.", rest.len()),
    }
}

// ------------------------------------------------------------------ nothing running

/// Goals nobody has run yet that aren't set to start by themselves, at a time or after another.
fn ready_goals(app: &App) -> Result<i64> {
    app.db.count(
        "SELECT COUNT(*) FROM goals g WHERE COALESCE(archived, 0) = 0 AND COALESCE(paused, 0) = 0 AND COALESCE(deprioritized, 0) = 0 \
         AND ran_at IS NULL AND COALESCE(start_at, '') = '' AND COALESCE(after_goals, '[]') IN ('', '[]') AND EXISTS (SELECT 1 FROM tasks t WHERE t.goal_id = g.id) \
         AND NOT EXISTS (SELECT 1 FROM tasks t WHERE t.goal_id = g.id AND t.status <> 'planned')",
        p![],
    )
}

fn anything_runs(app: &App) -> Result<bool> {
    let n = app.db.count(
        "SELECT (SELECT COUNT(*) FROM tasks WHERE status = 'working' OR (status = 'queued' AND start_job IS NOT NULL)) \
         + (SELECT COUNT(*) FROM sessions s JOIN tasks t ON t.session_id = s.id WHERE s.status = 'working')",
        p![],
    )?;
    Ok(n > 0)
}

// ------------------------------------------------------------------ sending

/// A wait that doubles with each failure.
#[derive(Default)]
struct Wait {
    tries: u32,
    until: Option<Instant>,
}

impl Wait {
    fn over(&self, now: Instant) -> bool {
        self.until.is_none_or(|u| now >= u)
    }

    fn longer(&mut self, now: Instant) {
        let wait = WAIT.saturating_mul(1 << self.tries.min(10)).min(WAIT_MOST);
        self.tries += 1;
        self.until = Some(now + wait);
    }
}

/// How sending to one phone went, for the rest of this look.
enum Next {
    GoOn,
    /// Nothing more to this phone now.
    NextPhone,
    /// Nothing more to anyone now.
    Stop,
}

/// The push thread's own state.
#[derive(Default)]
pub struct Pusher {
    client: Option<Client>,
    key: Option<Key>,
    key_read: Option<Instant>,
    /// The key Apple refused last. It's still tried now and then: Apple may take it later.
    refused: Option<Key>,
    /// Apple can't be reached or refuses the key, so nobody gets anything.
    all: Wait,
    /// Apple is busy with one phone's.
    phone: HashMap<String, Wait>,
    /// Since when work has been ready with nothing running.
    idle_since: Option<Instant>,
    /// The last thing that went wrong, so it's logged once.
    told: String,
}

pub fn run(app: Arc<App>) {
    let mut pusher = Pusher::default();
    while !app.stopping() {
        let at = app.db.writes();
        if let Err(e) = crate::reqcache::scope(|| pusher.step(&app, Instant::now())) {
            app.info(format!("phone push: {}", e.message));
            app.sleep(EVERY.as_secs_f64());
        }
        app.db.wait_write(at, EVERY);
        app.sleep(TOGETHER);
    }
}

impl Pusher {
    /// One look at the board: sends what's new to each phone and takes back what's over.
    pub fn step(&mut self, app: &App, now: Instant) -> Result<()> {
        if !phones::on(app)? {
            self.idle_since = None;
            return rest(app);
        }
        let (Some(mac), true) = (app.phone_access.mac_id(), app.db.count("SELECT COUNT(*) FROM phones", p![])? > 0) else { return Ok(()) };
        if !self.read_key(app, now) {
            return Ok(());
        }
        if self.key.is_none() {
            // Kept while Apple refuses the key: the next one may do. Without any, start over when there is one.
            return if *app.pushes.have.lock() == Have::No { rest(app) } else { Ok(()) };
        }
        let idle = self.idle(app, now)?;
        let phones = app.db.q("SELECT * FROM phones WHERE push_token IS NOT NULL ORDER BY paired_at, id", p![])?;
        if phones.is_empty() {
            return Ok(());
        }
        let mut look = Look { app, name: app.phone_access.name(), mac: mac.clone(), up: vec![] };
        look.all()?;
        if let Some((key, ready)) = idle {
            let name = look.name.clone();
            look.add(About { mac: &name, key, ..Default::default() }.idle(ready));
        }
        let up = look.up;
        self.phone.retain(|id, _| phones.iter().any(|p| p.st("id") == *id));
        for phone in &phones {
            catch_up(app, phone, &up)?;
        }
        if !self.all.over(now) {
            return Ok(());
        }
        for phone in &phones {
            let id = phone.st("id");
            if self.phone.get(&id).is_some_and(|w| !w.over(now)) {
                continue;
            }
            if let Next::Stop = self.serve(app, &id, &mac, &up, now)? {
                break;
            }
        }
        Ok(())
    }

    /// Reads the key when it's time. False when the Keychain couldn't be read, so nothing is known.
    fn read_key(&mut self, app: &App, now: Instant) -> bool {
        let again = if self.key.is_some() && self.refused.is_none() { KEY_CHECK } else { KEY_AGAIN };
        if self.key_read.is_some_and(|at| now.saturating_duration_since(at) < again) {
            return true;
        }
        let stand = app.pushes.stand.lock().clone();
        let got = match &stand {
            Some((key, _)) => Ok(Some(key.clone())),
            None if app.cfg.accounts_sandbox => Ok(None),
            None => apns::load(),
        };
        self.key_read = Some(now);
        let key = match got {
            Ok(k) => k,
            Err(why) => {
                self.tell(app, format!("phone push: {why}"));
                return self.key.is_some();
            }
        };
        if key.is_some() && self.client.is_none() {
            match Client::new(stand.map(|(_, s)| s)) {
                Ok(c) => self.client = Some(c),
                Err(why) => {
                    self.tell(app, format!("phone push: can't open a connection to Apple: {why}"));
                    return false;
                }
            }
        }
        *app.pushes.have.lock() = match (&key, &self.refused) {
            (None, _) => Have::No,
            (Some(k), Some(r)) if k.same(r) => Have::Refused,
            (Some(_), Some(_)) => {
                self.refused = None;
                self.all = Wait::default();
                Have::Yes
            }
            (Some(_), None) => Have::Yes,
        };
        self.key = key;
        true
    }

    fn tell(&mut self, app: &App, what: String) {
        if self.told != what {
            app.info(&what);
            self.told = what;
        }
    }

    /// Work that's ready with nothing running for `IDLE_AFTER` in work hours: told once, until something
    /// runs. It only tells. The alert's key and how many goals were ready, while it's up.
    fn idle(&mut self, app: &App, now: Instant) -> Result<Option<(String, i64)>> {
        let told = app.db.get_setting(IDLE)?.map(|s| jloads_obj(Some(&s)));
        if anything_runs(app)? {
            self.idle_since = None;
            if told.is_some() {
                app.db.set_setting(IDLE, None)?;
            }
            return Ok(None);
        }
        let ready = ready_goals(app)?;
        let open = hours::is_open(app) && ready > 0;
        if let Some(mut told) = told {
            if !open && told.b("up") {
                told.insert("up".into(), json!(false));
                app.db.set_setting(IDLE, Some(&jdumps(&Value::Object(told.clone()))))?;
            }
            return Ok(told.b("up").then(|| (told.st("key"), told.i0("ready"))));
        }
        if !open || !hours::may_start(app) {
            self.idle_since = None;
            return Ok(None);
        }
        let since = *self.idle_since.get_or_insert(now);
        if now.saturating_duration_since(since) < IDLE_AFTER {
            return Ok(None);
        }
        let key = ask_key(&app.phone_access.mac_id().unwrap_or_default(), &["idle", &now_iso()]);
        app.db.set_setting(IDLE, Some(&jdumps(&json!({"key": key, "ready": ready, "up": true}))))?;
        Ok(Some((key, ready)))
    }

    /// Brings one phone in line with `up`.
    fn serve(&mut self, app: &App, id: &str, mac: &str, up: &[Up], now: Instant) -> Result<Next> {
        let sent: HashMap<String, Row> = app.db.q("SELECT * FROM phone_pushes WHERE phone = ?", p![id])?.into_iter().map(|r| (r.st("key"), r)).collect();
        let still: HashSet<&str> = up.iter().map(|u| u.alert.key.as_str()).collect();
        let mut back = vec![];
        for (key, row) in sent.iter().filter(|(k, _)| !still.contains(k.as_str())) {
            let gone = row.s("gone_at");
            if row.s("said") == Some(SEEN) || row.b("stays") || gone.is_some_and(|at| at < hours_ago(TAKE_BACK_FOR).as_str()) {
                app.db.x("DELETE FROM phone_pushes WHERE phone = ? AND key = ?", p![id, key])?;
                continue;
            }
            if gone.is_none() {
                app.db.x("UPDATE phone_pushes SET gone_at = ? WHERE phone = ? AND key = ?", p![now_iso(), id, key])?;
            }
            back.push(key.clone());
        }
        back.sort();
        for keys in back.chunks(KEYS_MOST) {
            match self.send(app, id, None, withdrawal(mac, keys), now)? {
                (true, _) => {
                    for key in keys {
                        app.db.x("DELETE FROM phone_pushes WHERE phone = ? AND key = ?", p![id, key])?;
                    }
                }
                (false, next) => return Ok(next),
            }
        }
        for u in up {
            let a = &u.alert;
            let said = format!("{WORDING}{}", crate::phone_sign::b64(&Sha256::digest(a.says())));
            let row = sent.get(&a.key);
            // One on its way back when it returned is sent again: the phone may have dropped it by now.
            if row.is_some_and(|r| r.s("gone_at").is_none() && (r.s("said") == Some(SEEN) || r.s("said") == Some(said.as_str()))) {
                continue;
            }
            if row.is_some_and(|r| r.s("gone_at").is_none() && r.s("said").is_some_and(|s| !s.is_empty() && !s.starts_with(WORDING))) {
                app.db.x("UPDATE phone_pushes SET said = ? WHERE phone = ? AND key = ?", p![said, id, a.key])?;
                continue;
            }
            let Some(phone) = phones::find(app, id)?.filter(|p| caught_up(p).contains(a.kind.as_str()) && choices(p)[a.kind.as_str()] == true) else { continue };
            if phone.s("push_token").is_none() {
                return Ok(Next::NextPhone);
            }
            // Kept before it goes: if the answer never comes, it may be on the phone and must be taken back.
            app.db.x(
                "INSERT INTO phone_pushes(phone, key, kind, said, stays, at) VALUES(?1, ?2, ?3, '', ?4, ?5) \
                 ON CONFLICT(phone, key) DO UPDATE SET said = '', gone_at = NULL",
                p![id, a.key, a.kind.as_str(), u.stays as i64, now_iso()],
            )?;
            match self.send(app, id, Some(&a.key), a.payload(mac), now)? {
                (true, _) => app.db.x("UPDATE phone_pushes SET said = ?, at = ? WHERE phone = ? AND key = ?", p![said, now_iso(), id, a.key]).map(|_| ())?,
                (false, next) => return Ok(next),
            }
        }
        self.phone.remove(id);
        Ok(Next::GoOn)
    }

    /// Sends one push to a phone, to the token it has right now. True when it's dealt with: Apple took it,
    /// or never will.
    fn send(&mut self, app: &App, id: &str, key: Option<&str>, payload: Value, now: Instant) -> Result<(bool, Next)> {
        let phone = phones::find(app, id)?;
        let Some((phone, token)) = phone.and_then(|p| p.s("push_token").map(str::to_string).map(|t| (p, t))) else { return Ok((false, Next::NextPhone)) };
        let (Some(client), Some(apple_key)) = (self.client.as_mut(), self.key.as_ref()) else { return Ok((false, Next::Stop)) };
        let env = phone.st("push_env");
        let push = Push { token: token.clone(), sandbox: env == "sandbox", collapse: key.map(str::to_string), payload };
        let sent = client.send(apple_key, &push);
        let name = phone.st("name");
        match sent {
            Sent::Yes => {
                self.all = Wait::default();
                self.told.clear();
                if self.refused.take().is_some() {
                    *app.pushes.have.lock() = Have::Yes;
                }
                return Ok((true, Next::GoOn));
            }
            Sent::Never(why) => {
                app.info(format!("phone push: Apple won't take one for {name}: {why}"));
                return Ok((true, Next::GoOn));
            }
            Sent::BadToken(why) => {
                app.info(format!("phone push: Apple refused {name}'s token: {why}"));
                app.db.tx(|| {
                    // Unless the app sent a new one meanwhile.
                    if phones::find(app, id)?.is_some_and(|p| p.s("push_token") == Some(token.as_str()) && p.st("push_env") == env) {
                        forget_token(app, id)?;
                        app.db.update("phones", &json!(id), fields!["push_refused" => token_name(&token, &env), "push_refused_at" => now_iso()])?;
                    }
                    Ok(())
                })?;
                return Ok((false, Next::NextPhone));
            }
            Sent::BadKey(why) => {
                self.tell(app, format!("phone push: Apple doesn't take this Mac's push key: {why}"));
                *app.pushes.have.lock() = Have::Refused;
                self.refused = self.key.take();
                self.key_read = Some(now);
                self.all.longer(now);
            }
            Sent::Offline(why) => {
                self.tell(app, format!("phone push: can't reach Apple: {why}"));
                self.all.longer(now);
            }
            Sent::Busy(why) => {
                self.tell(app, format!("phone push: Apple is busy: {why}"));
                self.phone.entry(id.to_string()).or_default().longer(now);
                return Ok((false, Next::NextPhone));
            }
        }
        Ok((false, Next::Stop))
    }
}

/// Notifications are off for everyone: forget what was sent, so turning them on starts from then.
fn rest(app: &App) -> Result<()> {
    if app.db.count("SELECT (SELECT COUNT(*) FROM phone_pushes) + (SELECT COUNT(*) FROM phone_finished) + (SELECT COUNT(*) FROM phones WHERE push_kinds IS NOT NULL)", p![])? > 0 {
        app.db.tx(|| {
            app.db.x("DELETE FROM phone_pushes", p![])?;
            app.db.x("DELETE FROM phone_finished", p![])?;
            app.db.x("UPDATE phones SET push_kinds = NULL", p![]).map(|_| ())
        })?;
    }
    Ok(())
}

/// The kinds a phone is caught up on.
fn caught_up(phone: &Row) -> HashSet<String> {
    phone.s("push_kinds").unwrap_or("").split(' ').filter(|k| !k.is_empty()).map(str::to_string).collect()
}

/// For each kind the phone just turned on, marks what already waits as seen. One it turned off stays
/// quiet, and what was sent before is still taken back when it's over.
fn catch_up(app: &App, phone: &Row, up: &[Up]) -> Result<()> {
    let (id, had, wants) = (phone.st("id"), caught_up(phone), choices(phone));
    let want: HashSet<String> = Kind::ALL.iter().map(|k| k.as_str().to_string()).filter(|k| wants[k] == true).collect();
    if had == want {
        return Ok(());
    }
    app.db.tx(|| {
        for u in up.iter().filter(|u| want.contains(u.alert.kind.as_str()) && !had.contains(u.alert.kind.as_str())) {
            app.db.x(
                "INSERT OR IGNORE INTO phone_pushes(phone, key, kind, said, stays, at) VALUES(?, ?, ?, ?, ?, ?)",
                p![id, u.alert.key, u.alert.kind.as_str(), SEEN, u.stays as i64, now_iso()],
            )?;
        }
        let mut want: Vec<String> = want.into_iter().collect();
        want.sort();
        app.db.update("phones", &json!(id), fields!["push_kinds" => want.join(" ")])
    })
}

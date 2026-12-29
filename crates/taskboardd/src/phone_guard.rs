//! What stands between a phone's request and the board (docs/PHONE-API.md, "How the daemon checks a
//! request"): the fixed list of routes, the checks in the contract's order, the limit on bad attempts,
//! and the phone as the origin of what it does.
//!
//! A request that passes is the owner's, from the phone. That origin is a value of the thread that acts
//! on it (`acting`), set here and nowhere else, so no header, query or field of any request claims it.

use std::cell::RefCell;
use std::collections::HashMap;
use std::net::IpAddr;
use std::ops::RangeInclusive;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{HeaderMap, Response, StatusCode};
use axum::response::IntoResponse;
use parking_lot::Mutex;
use serde_json::{json, Map, Value};

use crate::api::{self, Query};
use crate::app::App;
use crate::phone_sign::{Code, Head, KeyType, PublicKey, Signed, Signer, WINDOW_MS};
use crate::util::{iso, now_iso, now_ts, ApiError, RowExt};
use crate::{board, p, phone_acts, phone_files, phone_reads};

/// A used nonce is kept a day past its time's window, so a Mac whose clock is set back takes none again.
const NONCES_KEPT_MS: i64 = WINDOW_MS + 24 * 3600 * 1000;
/// `last_seen` is written once in this many seconds at most.
const SEEN_EVERY: f64 = 60.0;

// ------------------------------------------------------------------ the routes

/// Whether a request needs the Face ID key's signature too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Face {
    No,
    Yes,
    /// `needs_face` decides from the request, and for a wave from the board.
    Depends,
}

/// Who answers a request that passed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum To {
    /// The main API's route of the same path.
    Board,
    File,
    Events,
    Mac,
    Leave,
    /// `phone_reads`, or `phone_acts` for an action: the phone's own.
    Phone,
    /// `phone_files`: the body is the file, and what it is goes in the query.
    Upload,
}

#[derive(Debug)]
pub struct Route {
    pub method: &'static str,
    /// As in routes.json.
    pub path: &'static str,
    /// The query's (of a `GET` or an upload) or body's fields: `name:type`, text when it has no type, with `!` when required. A
    /// body's `request_id` and `for` aren't here.
    pub fields: &'static str,
    pub face: Face,
    /// The body has `for`, the needs item it answers.
    pub item: bool,
    pub to: To,
}

const fn get(path: &'static str, fields: &'static str, to: To) -> Route {
    Route { method: "GET", path, fields, face: Face::No, item: false, to }
}

const fn act(path: &'static str, fields: &'static str, face: Face, to: To) -> Route {
    Route { method: "POST", path, fields, face, item: false, to }
}

/// An action on something that needs the owner, which `for` names, so an answer never lands on another
/// question than the one the owner saw.
const fn item(path: &'static str, fields: &'static str, face: Face) -> Route {
    Route { method: "POST", path, fields, face, item: true, to: To::Board }
}

/// Everything a phone may ask, besides pairing. docs/phone-api/routes.json has the same list.
pub static ROUTES: &[Route] = &[
    get("/phone/mac", "", To::Mac),
    get("/phone/me", "", To::Phone),
    get("/phone/projects", "limit cursor", To::Phone),
    get("/phone/needs", "project later limit cursor", To::Phone),
    get("/phone/needs/held", "project limit cursor", To::Phone),
    get("/phone/needs/closed", "project limit cursor", To::Phone),
    get("/phone/goals", "state! project limit cursor", To::Phone),
    get("/phone/goals/:id", "", To::Phone),
    get("/phone/goal-plans", "limit cursor", To::Phone),
    get("/phone/goal-plans/:id", "", To::Phone),
    get("/phone/tasks", "goal state group q wave project limit cursor", To::Phone),
    get("/phone/tasks/:id", "", To::Phone),
    get("/phone/history", "of! limit cursor", To::Phone),
    get("/phone/attachments", "of! limit cursor", To::Phone),
    get("/phone/text", "of! field! from", To::Phone),
    get("/phone/ideas", "project state limit cursor", To::Phone),
    get("/phone/ideas/:ref", "", To::Phone),
    get("/phone/backlog", "project kind limit cursor", To::Phone),
    get("/phone/backlog/:id", "", To::Phone),
    get("/phone/releases/:ref", "project", To::Phone),
    get("/phone/releases/:ref/work", "project limit cursor", To::Phone),
    get("/phone/events", "", To::Events),
    get("/handled", "project limit before", To::Board),
    get("/releases", "project! limit before", To::Board),
    get("/search", "q! kind project open limit", To::Board),
    get("/tasks/files/:id", "", To::File),
    item("/tasks/:id/answer", "text! when! files:list keep:list", Face::No),
    item("/tasks/:id/pick", "answers:list! other:list when files:list keep:list", Face::No),
    item("/tasks/:id/take-back", "", Face::No),
    item("/tasks/:id/design/approve", "", Face::No),
    item("/tasks/:id/design/changes", "note! files:list", Face::No),
    item("/tasks/:id/did", "note files:list", Face::No),
    item("/tasks/:id/owner-answer", "answer! note until files:list", Face::No),
    act("/tasks/:id/owner-reopen", "", Face::No, To::Board),
    item("/goals/:id/waves/:n/continue", "", Face::Depends),
    act("/alerts/:id/snooze", "mins:int until after_goal", Face::No, To::Board),
    act("/alerts/:id/dismiss", "", Face::No, To::Board),
    act("/alerts/:id/restore", "", Face::No, To::Board),
    act("/handled/:id/pull-back", "", Face::No, To::Board),
    act("/goals/:id/run", "now:bool at past_limit:bool", Face::Depends, To::Board),
    act("/goals/:id", "paused:bool!", Face::Depends, To::Board),
    act("/goals/:id/restart", "", Face::Yes, To::Board),
    act("/tasks/stop", "refs:list!", Face::No, To::Board),
    act("/tasks", "title! detail project! goal_id:int status pickup:object not_backlog:bool files:list", Face::Depends, To::Board),
    act("/tasks/:id/start", "mode! at past_limit:bool", Face::Depends, To::Board),
    act("/tasks/:id/resume", "mode!", Face::Yes, To::Board),
    act("/tasks/:id/requeue", "", Face::Yes, To::Board),
    act("/phone/files", "name! sha256!", Face::No, To::Upload),
    act("/phone/files/:id/drop", "", Face::No, To::Phone),
    act("/phone/tasks/:id/edit", "title detail done_when project files:list remove:list", Face::No, To::Phone),
    act("/phone/tasks/:id/drop", "", Face::No, To::Phone),
    act("/phone/goal-plans", "words! project! run:bool! as files:list copy:list", Face::Depends, To::Phone),
    act("/phone/goal-plans/:id/retry", "words run:bool!", Face::Depends, To::Phone),
    act("/phone/goal-plans/:id/drop", "", Face::No, To::Phone),
    act("/phone/goal-plans/:id/plan-as", "as!", Face::No, To::Phone),
    act("/phone/goals/:id/drop", "", Face::No, To::Phone),
    act("/phone/goals/:id/restore", "", Face::No, To::Phone),
    act("/phone/goals/:id/replan", "", Face::No, To::Phone),
    act("/ideas", "title! detail project! files:list", Face::No, To::Board),
    act("/ideas/:ref/answer", "round:any! question:any! answer!", Face::No, To::Board),
    act("/ideas/:ref/dig", "focus web:bool", Face::No, To::Board),
    act("/ideas/:ref/stop", "", Face::No, To::Board),
    act("/ideas/:ref/plan", "", Face::No, To::Board),
    act("/ideas/:ref/shelve", "", Face::No, To::Board),
    act("/ideas/:ref/drop", "", Face::No, To::Board),
    act("/backlog", "title! kind! project! detail files:list", Face::No, To::Board),
    act("/backlog/:id/promote", "where!", Face::Yes, To::Board),
    act("/backlog/:id/critical", "approve:bool!", Face::No, To::Board),
    act("/backlog/:id/drop", "reason", Face::No, To::Board),
    act("/backlog/:id/reopen", "", Face::No, To::Board),
    act("/releases", "name! project! notes now:bool after:list", Face::Yes, To::Board),
    act("/releases/pending/cancel", "project!", Face::No, To::Board),
    act("/hours", "today_until!", Face::No, To::Board),
    act("/phone/push", "token! environment!", Face::No, To::Phone),
    act("/phone/alerts", "question:bool approve:bool broken:bool idle:bool finished:bool", Face::No, To::Phone),
    act("/phone/leave", "", Face::No, To::Leave),
];

impl Route {
    /// The path as phones send it. Attached files are at the main API's own address for them.
    fn full(&self) -> String {
        match self.to {
            To::File => self.path.to_string(),
            _ => format!("/tasks/api{}", self.path),
        }
    }

    fn takes(&self, parts: &[String]) -> bool {
        let full = self.full();
        let mine: Vec<&str> = full.split('/').skip(1).collect();
        mine.len() == parts.len() && mine.iter().zip(parts).enumerate().all(|(i, (m, p))| if m.starts_with(':') { fits(mine[i - 1], p) } else { m == p })
    }

    /// Its fields: (name, type, required).
    fn listed(&self) -> impl Iterator<Item = (&'static str, &'static str, bool)> {
        self.fields.split_whitespace().map(|f| {
            let (f, must) = f.strip_suffix('!').map_or((f, false), |f| (f, true));
            let (name, kind) = f.split_once(':').unwrap_or((f, "text"));
            (name, kind, must)
        })
    }
}

/// `part` can be the id after `of` in a path. An id never reads as another of the board's routes.
fn fits(of: &str, part: &str) -> bool {
    let number = |s: &str| (1..=18).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_digit());
    match of {
        "tasks" | "goals" | "backlog" | "ideas" => number(part.strip_prefix(|c: char| c.is_ascii_alphabetic()).unwrap_or(part)),
        "waves" | "handled" | "files" | "goal-plans" => number(part),
        _ => part.len() <= 200,
    }
}

/// A route and the path that asked for it, decoded and split.
#[derive(Debug)]
pub struct Match {
    pub route: &'static Route,
    pub(crate) parts: Vec<String>,
}

impl Match {
    /// The path as the main API has it, below `/tasks/api`.
    pub(crate) fn path(&self) -> String {
        format!("/{}", self.parts[if self.route.to == To::File { 0 } else { 2 }..].join("/"))
    }
}

/// `%41` and the like as what they stand for; None when it isn't well formed.
fn decoded(s: &str) -> Option<String> {
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s.bytes();
    while let Some(b) = rest.next() {
        out.push(match b {
            b'%' => {
                let mut digit = || (rest.next()? as char).to_digit(16);
                (digit()? * 16 + digit()?) as u8
            }
            b => b,
        });
    }
    String::from_utf8(out).ok()
}

/// The route a request asks for. Nothing about the phone is known yet.
pub fn find(method: &str, path: &str) -> Result<Match, Code> {
    let clean = |s: String| (!s.is_empty() && s != "." && s != ".." && !s.contains('/') && !s.chars().any(char::is_control)).then_some(s);
    let parts: Option<Vec<String>> = path.strip_prefix('/').and_then(|p| p.split('/').map(|s| decoded(s).and_then(clean)).collect());
    let parts = parts.ok_or(Code::NotListed)?;
    let mut there = ROUTES.iter().filter(|r| r.takes(&parts)).peekable();
    if there.peek().is_none() {
        return Err(Code::NotListed);
    }
    let route = there.find(|r| r.method == method).ok_or(Code::WrongMethod)?;
    Ok(Match { route, parts })
}

// ------------------------------------------------------------------ the checks

/// A request as it came.
#[derive(Clone, Copy)]
pub struct Asked<'a> {
    pub method: &'a str,
    /// Path and query exactly as sent.
    pub target: &'a str,
    pub headers: &'a HeaderMap,
    pub body: &'a [u8],
}

/// A request that passed: whose it is, and its query or body with nothing but listed fields.
#[derive(Debug)]
pub struct Checked {
    pub phone: String,
    pub name: String,
    pub fields: Map<String, Value>,
    /// The answer to the same request, sent before.
    pub again: Option<Value>,
}

/// The Mac's clock as phones send theirs.
pub fn now_ms() -> i64 {
    (now_ts() * 1000.0) as i64
}

/// The contract's checks 4 to 14, for the Mac `mac` that speaks `apis`, at `now` (`now_ms`).
pub fn check(app: &App, mac: &str, apis: RangeInclusive<i64>, now: i64, m: &Match, asked: Asked) -> Result<Checked, Code> {
    let head = Head::read_for(asked.headers, apis)?;
    let row = crate::phones::find(app, &head.phone).map_err(|e| broke(app, e))?.ok_or(Code::Unpaired)?;
    let key = |which: &str| {
        // A type this daemon doesn't know counts as the weaker one.
        let real = row.st(&format!("{which}_type")) == KeyType::SecureEnclave.as_str();
        PublicKey { kind: if real { KeyType::SecureEnclave } else { KeyType::Software }, public: row.st(which) }
    };
    let (request, face) = (key("request_key"), key("face_key"));
    if app.trust().released() && [&request, &face].iter().any(|k| k.kind == KeyType::Software) {
        return Err(Code::SoftwareKey);
    }
    let signed = Signed { mac, method: asked.method, target: asked.target, body: asked.body };
    // An upload is checked before its body is read, by what its query says the body hashes to. Whether it
    // does is known once it's here (`phone_files::keep`).
    let upload = (m.route.to == To::Upload).then(|| claimed(asked.target));
    let lines = |signer| match &upload {
        Some(sum) => signed.lines_with(signer, &head, sum),
        None => signed.lines(signer, &head),
    };
    if !request.signed(&lines(Signer::Request), &head.signature) {
        return Err(Code::BadSignature);
    }
    if !head.in_window(now) {
        return Err(Code::Clock(now));
    }
    first_time(app, &head, now).map_err(|e| broke(app, e))?.then_some(()).ok_or(Code::Replayed)?;

    let fields = fields(m.route, asked.target.split_once('?').map(|(_, q)| q), asked.body).map_err(Code::BadRequest)?;
    let again = phone_acts::before(app, m, &head.phone, &fields)?;
    if again.is_some() {
        return Ok(Checked { phone: head.phone, name: row.st("name"), fields, again });
    }
    let needed = needs_face(app, m, &fields).map_err(|e| broke(app, e))?;
    match head.face {
        Some(sig) if face.signed(&lines(Signer::Face), &sig) => {}
        None if !needed => {}
        _ => return Err(Code::NeedsFaceId),
    }
    Ok(Checked { phone: head.phone, name: row.st("name"), fields, again })
}

/// The SHA-256 an upload's query says its body has; empty when it says none, which nothing hashes to.
fn claimed(target: &str) -> String {
    let query = target.split_once('?').map_or("", |(_, q)| q);
    read_query(query).ok().and_then(|q| q.get("sha256")?.as_str().map(String::from)).unwrap_or_default()
}

/// Something failed on the Mac: its log says what, the phone hears only that it did.
pub(crate) fn broke(app: &App, e: ApiError) -> Code {
    app.info(format!("phones: a request failed: {}", e.message));
    Code::Failed
}

/// Keeps the request's nonce; false when this phone used it before. Also notes that the phone was here.
fn first_time(app: &App, head: &Head, now: i64) -> crate::util::Result<bool> {
    let row = p![head.phone, head.nonce, head.time];
    if app.db.changed("INSERT OR IGNORE INTO phone_nonces(phone, nonce, time) VALUES(?, ?, ?)", row)? == 0 {
        return Ok(false);
    }
    let before = iso(now as f64 / 1000.0 - SEEN_EVERY);
    let (now_at, seen) = (now_iso(), "UPDATE phones SET last_seen = ? WHERE id = ? AND (last_seen IS NULL OR last_seen NOT BETWEEN ? AND ?)");
    if app.db.changed(seen, p![now_at, head.phone, before, now_at])? > 0 {
        app.db.x("DELETE FROM phone_nonces WHERE time < ?", p![now - NONCES_KEPT_MS])?;
    }
    Ok(true)
}

/// The query (of a `GET` or an upload) or body (of another `POST`) when it holds only what the route lists, each of its
/// type; else what's wrong with it.
pub fn fields(route: &Route, query: Option<&str>, body: &[u8]) -> Result<Map<String, Value>, String> {
    let (reads, upload) = (route.method == "GET", route.to == To::Upload);
    if reads && !body.is_empty() {
        return Err("This takes no body.".into());
    }
    if !reads && !upload && query.is_some() {
        return Err("This takes no query.".into());
    }
    let given = if reads || upload { read_query(query.unwrap_or(""))? } else { read_body(body)? };
    let own: &[(&str, &str, bool)] = match (reads, route.item) {
        (true, _) => &[],
        (_, false) => &[("request_id", "uuid", true)],
        (_, true) => &[("request_id", "uuid", true), ("for", "item", true)],
    };
    let listed: Vec<_> = own.iter().copied().chain(route.listed()).collect();
    if let Some(name) = given.keys().find(|k| !listed.iter().any(|(n, ..)| n == k)) {
        return Err(format!("This doesn't take \"{}\".", crate::util::clip(name, 40)));
    }
    for (name, kind, must) in listed {
        match given.get(name) {
            None if must => return Err(format!("\"{name}\" is missing.")),
            Some(v) if !(if reads { good_text(name, v) } else { is(kind, v) }) => return Err(format!("\"{name}\" isn't right.")),
            _ => {}
        }
    }
    // A read may share its path with an action, and decides nothing.
    if !reads {
        agree(route.path, &given)?;
    }
    Ok(given)
}

fn is(kind: &str, v: &Value) -> bool {
    match kind {
        "text" => v.is_string(),
        "item" => v.as_str().is_some_and(|s| !s.is_empty()),
        "bool" => v.is_boolean(),
        "int" => v.is_i64(),
        "list" => v.is_array(),
        "object" => v.is_object(),
        "uuid" => v.as_str().is_some_and(uuid),
        _ => !v.is_null(),
    }
}

/// Everything in a query is text; how many to list is a number the board is asked to load.
fn good_text(name: &str, v: &Value) -> bool {
    name != "limit" || v.as_str().is_some_and(|s| s.bytes().all(|b| b.is_ascii_digit()) && s.parse::<u32>().is_ok_and(|n| (1..=100).contains(&n)))
}

fn uuid(s: &str) -> bool {
    s.len() == 36 && s.bytes().enumerate().all(|(i, b)| if matches!(i, 8 | 13 | 18 | 23) { b == b'-' } else { b.is_ascii_hexdigit() })
}

fn read_query(q: &str) -> Result<Map<String, Value>, String> {
    let mut out = Map::new();
    for pair in q.split('&').filter(|_| !q.is_empty()) {
        let (k, v) = pair.split_once('=').ok_or("The query isn't well formed.")?;
        let (Some(k), Some(v)) = (decoded(k), decoded(v)) else { return Err("The query isn't well formed.".into()) };
        if out.insert(k, json!(v)).is_some() {
            return Err("The query says something twice.".into());
        }
    }
    Ok(out)
}

fn read_body(body: &[u8]) -> Result<Map<String, Value>, String> {
    serde_json::from_slice(body).map_err(|_| "The body isn't a JSON object.".into())
}

/// The values whose meaning decides what a request does: only the ones the contract lists, so what Face
/// ID was asked for is what the board then does.
fn agree(path: &str, f: &Map<String, Value>) -> Result<(), String> {
    let text = |k: &str| f.get(k).and_then(Value::as_str);
    let one_of = |k: &str, of: &[&str]| match text(k) {
        Some(v) if !of.contains(&v) => Err(format!("\"{k}\" isn't right.")),
        _ => Ok(()),
    };
    match path {
        "/phone/files" => {
            let sum = text("sha256").is_some_and(|s| s.len() == 64 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f')));
            if !sum {
                return Err("\"sha256\" isn't right.".into());
            }
            if text("name").is_none_or(|n| n.trim().is_empty()) {
                return Err("\"name\" isn't right.".into());
            }
            Ok(())
        }
        "/phone/goal-plans" => one_of("as", &["task", "goal", "auto"]),
        "/phone/goal-plans/:id/plan-as" => one_of("as", &["task", "goal"]),
        "/tasks" => {
            one_of("status", &["planned"])?;
            match (f.get("status"), f.get("pickup")) {
                (Some(_), None) => Ok(()),
                (None, Some(p)) if *p == json!({"mode": "new"}) => Ok(()),
                _ => Err("Say either to save the task or to start it.".into()),
            }
        }
        "/tasks/:id/start" => one_of("mode", &["new"]),
        "/tasks/:id/resume" => one_of("mode", &["fresh", "reopen"]),
        "/backlog/:id/promote" => one_of("where", &["board"]),
        "/releases" => match (f.get("now"), f.get("after").and_then(Value::as_array)) {
            (Some(Value::Bool(true)), None) => Ok(()),
            (None, Some(after)) if (1..=20).contains(&after.len()) && after.iter().all(Value::is_string) => Ok(()),
            _ => Err("Say either to cut it now or what it waits for.".into()),
        },
        _ => Ok(()),
    }
}

/// The request needs Face ID: it makes something run, or may.
fn needs_face(app: &App, m: &Match, f: &Map<String, Value>) -> crate::util::Result<bool> {
    let on = |k: &str| f.get(k) == Some(&json!(true));
    Ok(match (m.route.face, m.route.path) {
        (Face::No, _) => false,
        (Face::Yes, _) => true,
        (_, "/goals/:id") => !on("paused"),
        (_, "/goals/:id/run" | "/tasks/:id/start") => f.get("at") != Some(&json!("off")),
        (_, "/tasks") => f.get("status") != Some(&json!("planned")),
        (_, "/phone/goal-plans" | "/phone/goal-plans/:id/retry") => on("run"),
        (_, "/goals/:id/waves/:n/continue") => !review_stop(app, &m.parts[3], &m.parts[5])?,
        // One that isn't thought of here.
        _ => true,
    })
}

/// The goal isn't paused and its wave waits at a review stop, where going on is the review's answer.
fn review_stop(app: &App, goal: &str, wave: &str) -> crate::util::Result<bool> {
    let Some(id) = crate::util::parse_ref_str(goal, "goal").ok().flatten() else { return Ok(false) };
    let Some(g) = board::find_goal(app, Some(id))? else { return Ok(false) };
    if g.b("paused") {
        return Ok(false);
    }
    let waves = crate::waves::waves(app, &g, &board::goal_tasks(app, id)?)?;
    Ok(waves.iter().any(|w| w["wave"].to_string() == wave && w["state"] == "stopped"))
}

// ------------------------------------------------------------------ bad attempts

const TRIES: usize = 20;
const TRIES_WITHIN: Duration = Duration::from_secs(60);
const STOPPED_FOR: Duration = Duration::from_secs(60);
/// Addresses remembered at once.
const ADDRESSES: usize = 4096;

/// The refusals each source address had in the last minute, and the addresses stopped for them.
#[derive(Default)]
pub struct Limit(Mutex<HashMap<IpAddr, Tries>>);

#[derive(Default)]
struct Tries {
    at: Vec<Instant>,
    until: Option<Instant>,
}

impl Limit {
    /// The seconds an address still has to wait, when it's stopped.
    pub fn stopped(&self, from: IpAddr, now: Instant) -> Option<u64> {
        let left = self.0.lock().get(&from)?.until?.checked_duration_since(now)?;
        (!left.is_zero()).then(|| left.as_secs_f64().ceil() as u64)
    }

    /// Counts a refusal; true when it's the one that stops the address.
    pub fn refused(&self, from: IpAddr, now: Instant) -> bool {
        let recent = |t: &Instant| now.duration_since(*t) < TRIES_WITHIN;
        let mut all = self.0.lock();
        if all.len() >= ADDRESSES && !all.contains_key(&from) {
            all.retain(|_, t| t.until.is_some_and(|u| u > now) || t.at.last().is_some_and(recent));
            // Still full: the one quiet for longest makes room, one that's stopped last of all.
            let quiet = all.iter().min_by_key(|(_, t)| (t.until, t.at.last().copied())).map(|(ip, _)| *ip);
            if let Some(ip) = quiet.filter(|_| all.len() >= ADDRESSES) {
                all.remove(&ip);
            }
        }
        let t = all.entry(from).or_default();
        if t.until.is_some_and(|u| u > now) {
            return false;
        }
        t.until = None;
        t.at.retain(recent);
        t.at.push(now);
        if t.at.len() < TRIES {
            return false;
        }
        *t = Tries { at: vec![], until: Some(now + STOPPED_FOR) };
        true
    }
}

/// A refusal that counts as a bad attempt; every refusal of a pairing request does too.
pub fn bad_attempt(code: &Code) -> bool {
    matches!(code, Code::Unsigned | Code::Unpaired | Code::SoftwareKey | Code::BadSignature | Code::Clock(_) | Code::Replayed)
}

/// Whom a request's refusals count against: the connection's own address. Behind `tailscale serve`
/// (`forwarded`), which connects from this Mac, it's the address that adds, the last one in the header.
pub fn source(forwarded: bool, from: IpAddr, headers: &HeaderMap) -> IpAddr {
    let from = from.to_canonical();
    if !forwarded || !from.is_loopback() {
        return from;
    }
    let last = headers.get_all("x-forwarded-for").iter().next_back().and_then(|v| v.to_str().ok()?.rsplit(',').next()?.trim().parse().ok());
    last.map_or(from, |ip: IpAddr| ip.to_canonical())
}

// ------------------------------------------------------------------ the phone as an origin

thread_local! {
    /// Its id and its name.
    static ACTING: RefCell<Option<(String, String)>> = const { RefCell::new(None) };
}

/// The name of the phone whose checked request this thread is carrying out.
pub fn acting() -> Option<String> {
    ACTING.with(|a| a.borrow().as_ref().map(|(_, name)| name.clone()))
}

/// The id of that phone.
pub fn acting_id() -> Option<String> {
    ACTING.with(|a| a.borrow().as_ref().map(|(id, _)| id.clone()))
}

/// `text` of something the owner did, saying which phone it came from when it came from one.
pub fn said_from(who: &str, text: &str) -> String {
    match acting().filter(|_| who == board::OWNER) {
        Some(phone) if !text.contains(&format!("from {phone}")) => format!("{text} (from {phone})"),
        _ => text.to_string(),
    }
}

/// Runs `f` as the owner's action from the phone `id`, called `name`.
fn from_phone<T>(id: &str, name: &str, f: impl FnOnce() -> T) -> T {
    // The blocking pool reuses its threads: the next request on this one is nobody's, even after a panic.
    struct End;
    impl Drop for End {
        fn drop(&mut self) {
            ACTING.with(|a| a.borrow_mut().take());
        }
    }
    let _end = End;
    ACTING.with(|a| *a.borrow_mut() = Some((id.to_string(), name.to_string())));
    f()
}

// ------------------------------------------------------------------ carrying it out

/// What the phone hears when the board won't do it. A command to run on the Mac is left out.
pub(crate) fn said_no(app: &App, e: ApiError) -> Code {
    let why = || Some(crate::phone_text::no_commands(&e.message)).filter(|w| !w.trim().is_empty()).unwrap_or_else(|| "That can't be done now.".into());
    match e.status {
        403 => {
            app.info(format!("phones: the board refused a request: {}", e.message));
            Code::NotAllowed
        }
        404 => Code::NotFound(why()),
        409 => Code::Conflict(why()),
        501 | 503 => Code::Unavailable(e.status, why()),
        400..=499 => Code::BadRequest(why()),
        _ => broke(app, e),
    }
}

/// Answers a request that passed, except the event stream. An error here isn't a refusal of the phone.
pub fn answer(app: &Arc<App>, m: &Match, asked: Checked) -> Result<Response<Body>, Code> {
    let ok = |v: Value| Ok((StatusCode::OK, axum::Json(v)).into_response());
    let (route, path) = (m.route, m.path());
    if let Some(first) = asked.again {
        return ok(first);
    }
    match route.to {
        // The listener answers these itself.
        To::Events | To::Upload => Err(Code::NotListed),
        To::Mac => ok(crate::phone_rows::mac(app).map_err(|e| broke(app, e))?),
        To::File => file(app, m.parts.last().map_or("", |id| id)),
        To::Leave => {
            app.info(format!("phones: from {}: POST {path}", asked.name));
            crate::phones::remove(app, &asked.phone).map_err(|e| broke(app, e))?;
            ok(json!({"ok": true}))
        }
        To::Phone if route.method == "GET" => ok(phone_reads::read(app, m, &asked.phone, &asked.fields).map_err(|e| said_no(app, e))?),
        To::Board if route.method == "GET" => {
            let mut query: Query = asked.fields.into_iter().filter_map(|(k, v)| Some((k, v.as_str()?.to_string()))).collect();
            if route.listed().any(|(name, ..)| name == "limit") {
                query.entry("limit".into()).or_insert_with(|| "30".into());
            }
            ok(api::dispatch(app, "GET", &path, &query, &json!({})).map_err(|e| said_no(app, e))?)
        }
        To::Phone | To::Board => {
            let Some(once) = phone_acts::Once::take(app, m, &asked.phone, &asked.fields).map_err(|e| broke(app, e))? else {
                // The same request got here first. Failing frees its id, so then this one can be sent again.
                let first = phone_acts::repeat(app, m, &asked.phone, &asked.fields)?;
                return ok(first.ok_or_else(|| Code::Conflict("That didn't work. Try again.".into()))?);
            };
            app.info(format!("phones: from {}: POST {path}", asked.name));
            let answer = from_phone(&asked.phone, &asked.name, || phone_acts::act(app, m, &asked.phone, &asked.fields))?;
            once.done(&answer).map_err(|e| broke(app, e))?;
            ok(answer)
        }
    }
}

fn file(app: &App, id: &str) -> Result<Response<Body>, Code> {
    let path = api::attachment_file(app, id).map_err(|e| said_no(app, e))?;
    if std::fs::metadata(path).map_or(0, |m| m.len()) > phone_files::MAX {
        return Err(Code::TooBig);
    }
    let res = crate::server::serve_file(app, id);
    if !res.status().is_success() {
        return Err(Code::NotFound("That file can't be read.".into()));
    }
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apporigin::Trust;
    use crate::phone_sign::tests::{fixture, headers};

    fn board(team_signed: bool) -> (Arc<App>, tempfile::TempDir) {
        let dir = tempfile::tempdir().unwrap();
        let app = App::for_tests(crate::config::Config::for_tests(dir.path()));
        app.app_origin.set(Trust { requirement: None, runtime: team_signed, token: !team_signed, installed: None, app_key: None }).unwrap();
        (app, dir)
    }

    fn pair(app: &App, id: &str, request: &str, face: &str, kind: &str) {
        let row = crate::fields!["id" => id, "name" => "Alex's iPhone", "request_key" => request, "request_key_type" => kind,
            "face_key" => face, "face_key_type" => kind, "alerts" => "{}", "paired_at" => now_iso()];
        app.db.insert("phones", row).unwrap();
    }

    /// `path` with an id in each place for one.
    fn example(path: &str) -> String {
        path.replace(":id", "12").replace(":n", "1").replace(":ref", "3")
    }

    #[test]
    fn the_routes_are_the_contracts() {
        let f = fixture("routes.json");
        let words = |v: &Value| v.as_array().into_iter().flatten().map(|w| w.as_str().unwrap().to_string()).collect::<Vec<_>>();
        let listed = f["routes"].as_array().unwrap();
        assert_eq!(listed.len(), ROUTES.len());
        for l in listed {
            let (method, path) = (l["method"].as_str().unwrap(), l["path"].as_str().unwrap());
            let r = ROUTES.iter().find(|r| r.method == method && r.path == path).unwrap_or_else(|| panic!("no {method} {path}"));
            let face = match r.face {
                Face::No => "no",
                Face::Yes => "yes",
                Face::Depends => "depends",
            };
            assert_eq!(face, l["face"], "{path}");
            assert_eq!(r.item, l["for"] == true, "{path}");
            let sorted = |mut v: Vec<String>| {
                v.retain(|n| n != "request_id" && n != "for");
                v.sort();
                v
            };
            assert_eq!(sorted(r.listed().map(|f| f.0.into()).collect()), sorted(words(&l[if l["body"].is_null() { "query" } else { "body" }])), "{path}");
            assert_eq!(sorted(r.listed().filter(|f| f.2).map(|f| f.0.into()).collect()), sorted(words(&l["required"])), "{path}");
        }
    }

    #[test]
    fn a_path_is_one_route_or_none() {
        for r in ROUTES {
            let path = example(&r.full());
            let m = find(r.method, &path).unwrap();
            assert_eq!((m.route.path, m.route.method), (r.path, r.method));
            let parts: Vec<String> = path.split('/').skip(1).map(String::from).collect();
            assert_eq!(ROUTES.iter().filter(|o| o.method == r.method && o.takes(&parts)).count(), 1, "{path}");
            for method in ["PUT", "DELETE", "HEAD", "OPTIONS"] {
                assert_eq!(find(method, &path).unwrap_err(), Code::WrongMethod, "{method} {path}");
            }
        }
        for path in [
            "/", "", "*", "/tasks/api", "/tasks/api/", "/tasks/api/state", "/tasks/api/phones", "/tasks/api/phones/ph_1/remove", "/phone/mac",
            "/tasks/api/phone/mac/", "/tasks/api//phone/mac", "/tasks/api/phone/../state", "/tasks/api/phone/%2e%2e", "/tasks/api/tasks/stop/start",
            "/tasks/api/tasks/12%2Fpr/start", "/tasks/api/tasks/12%/start", "/tasks/api/tasks/%zz/start", "/tasks/api/tasks/12%00/start",
            "/tasks/api/tasks/start/start", "/tasks/api/tasks/-1/start", "/tasks/api/tasks/files/12", "/tasks/files/a", "/tasks/files/12/x",
            "/tasks/api/goals/new", "/tasks/api/goals/1/waves/G1/continue", "/tasks/api/handled/a/pull-back", "/tasks/api/tasks/T1/pr/merge",
            "http://mac/tasks/api/phone/mac",
        ] {
            for method in ["GET", "POST"] {
                assert_eq!(find(method, path).unwrap_err(), Code::NotListed, "{path}");
            }
        }
        assert_eq!(find("POST", "/tasks/api/alerts/stage%3AG5%3A1/snooze").unwrap().path(), "/alerts/stage:G5:1/snooze");
        assert_eq!(find("GET", "/tasks/files/12").unwrap().path(), "/tasks/files/12");
    }

    /// Every case in signing.json, in full.
    #[test]
    fn the_contracts_signed_requests() {
        let f = fixture("signing.json");
        let key = |k: &str| f["keys"][k]["public"].as_str().unwrap();
        for c in f["cases"].as_array().unwrap() {
            let s = |k: &str| c[k].as_str().unwrap();
            let (app, _dir) = board(c["team_signed"] != false);
            let phone = f["phone"].as_str().unwrap();
            pair(&app, phone, key("request"), key("face"), c["key_type"].as_str().unwrap_or("secure_enclave"));
            for nonce in f["seen"].as_array().unwrap() {
                app.db.x("INSERT INTO phone_nonces(phone, nonce, time) VALUES(?, ?, ?)", p![phone, nonce, f["now"]]).unwrap();
            }
            let apis = c["mac_min_api"].as_i64().unwrap_or(1)..=c["mac_api"].as_i64().unwrap_or(1);
            let headers = headers(&c["headers"]);
            let asked = Asked { method: s("method"), target: s("target"), headers: &headers, body: c["body"].as_str().unwrap_or("").as_bytes() };
            let got = find(asked.method, asked.target.split('?').next().unwrap())
                .and_then(|m| check(&app, f["mac"].as_str().unwrap(), apis, f["now"].as_i64().unwrap(), &m, asked));
            match c["code"].as_str() {
                // Its signature holds, and nothing on this board waits for its answer.
                None if c["body"].as_str().unwrap_or("").contains("\"for\"") => {
                    assert!(matches!(got, Err(Code::AlreadyHandled(_))), "{}", s("name"));
                }
                None => assert_eq!(got.unwrap().name, "Alex's iPhone", "{}", s("name")),
                Some(code) => {
                    let code_got = got.expect_err(s("name"));
                    assert_eq!((&code_got.json("Studio")["code"], code_got.status().as_u16() as i64), (&json!(code), c["status"].as_i64().unwrap()), "{}", s("name"));
                }
            }
        }
    }

    const ID: &str = "0b9d1f0e-5a53-4c4e-9f0e-2f6f0c3a7d11";

    /// What `fields` makes of a body or query, and whether it then needs Face ID.
    fn asks(app: &App, method: &str, path: &str, given: Value) -> Result<bool, String> {
        let m = find(method, &format!("/tasks/api{path}")).unwrap();
        let f = match given {
            Value::String(q) => fields(m.route, Some(&q), b"")?,
            mut body => {
                body["request_id"] = json!(ID);
                fields(m.route, None, body.to_string().as_bytes())?
            }
        };
        Ok(needs_face(app, &m, &f).unwrap())
    }

    #[test]
    fn what_runs_something_needs_face_id() {
        let (app, _dir) = board(true);
        let start = json!({"title": "Add login", "project": "webapp", "pickup": {"mode": "new"}});
        let save = json!({"title": "Add login", "project": "webapp", "status": "planned"});
        for (path, body, face) in [
            ("/goals/8/run", json!({}), true),
            ("/goals/8/run", json!({"at": "5pm"}), true),
            ("/goals/8/run", json!({"at": "off"}), false),
            ("/goals/8/run", json!({"at": "OFF"}), true),
            ("/goals/8", json!({"paused": false}), true),
            ("/goals/8", json!({"paused": true}), false),
            ("/goals/8/restart", json!({}), true),
            // No such goal, so no review stop either.
            ("/goals/8/waves/1/continue", json!({"for": "n1"}), true),
            ("/tasks", start, true),
            ("/tasks", save, false),
            ("/tasks/12/start", json!({"mode": "new"}), true),
            ("/tasks/12/start", json!({"mode": "new", "at": "off"}), false),
            ("/tasks/12/resume", json!({"mode": "fresh"}), true),
            ("/tasks/12/requeue", json!({}), true),
            ("/backlog/3/promote", json!({"where": "board"}), true),
            ("/backlog/3/reopen", json!({}), false),
            ("/phone/goal-plans", json!({"words": "a", "project": "webapp", "run": true}), true),
            ("/phone/goal-plans", json!({"words": "a", "project": "webapp", "run": false}), false),
            ("/phone/goal-plans/4/retry", json!({"run": true}), true),
            ("/phone/goals/8/drop", json!({}), false),
            ("/phone/goals/8/restore", json!({}), false),
            ("/releases", json!({"name": "v1", "project": "webapp", "now": true}), true),
            ("/releases", json!({"name": "v1", "project": "webapp", "after": ["G1"]}), true),
            ("/tasks/stop", json!({"refs": ["T1"]}), false),
        ] {
            assert_eq!(asks(&app, "POST", path, body.clone()), Ok(face), "{path} {body}");
        }
    }

    #[test]
    fn a_wave_at_a_review_stop_goes_on_without_face_id() {
        let (app, dir) = board(true);
        let repo = dir.path().join("webapp");
        std::fs::create_dir_all(&repo).unwrap();
        app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
        let owner: api::Query = [(api::FROM.to_string(), "app".to_string())].into_iter().collect();
        let post = |path: &str, body: Value| api::dispatch(&app, "POST", path, &owner, &body).unwrap();
        let goal = post("/goals", json!({"name": "Login", "project": "webapp"}))["id"].as_i64().unwrap();
        let task = |title: &str, wave: i64| post("/tasks", json!({"title": title, "project": "webapp", "goal_id": goal, "wave": wave}))["id"].as_i64().unwrap();
        let one = task("Form", 1);
        task("Logout", 2);
        post(&format!("/goals/G{goal}/waves/1"), json!({"stop_after": true}));
        post(&format!("/goals/G{goal}/run"), json!({}));
        let needs = |wave: i64| asks(&app, "POST", &format!("/goals/{goal}/waves/{wave}/continue"), json!({"for": "n1"})).unwrap();
        assert!(needs(1), "it's still running");
        let set = |sql: &str, id: i64| app.db.x(sql, p![id]).unwrap();
        set("UPDATE tasks SET status = 'done' WHERE id = ?", one);
        assert!(!needs(1), "at its review stop");
        assert!(needs(2), "the wave after it");
        // Going on would also start a paused goal again.
        set("UPDATE goals SET paused = 1 WHERE id = ?", goal);
        assert!(needs(1), "paused");
        set("UPDATE goals SET paused = 0 WHERE id = ?", goal);
        set("UPDATE tasks SET failed = 1 WHERE id = ?", one);
        assert!(needs(1), "past a failure");
    }

    #[test]
    fn only_listed_fields_of_the_right_kind_pass() {
        let (app, _dir) = board(true);
        for (method, path, given) in [
            ("POST", "/goals/8", json!({})),
            ("POST", "/goals/8", json!({"paused": null})),
            ("POST", "/goals/8", json!({"paused": "true"})),
            ("POST", "/goals/8", json!({"paused": true, "name": "x"})),
            ("POST", "/goals/8/run", json!({"via_session": "s1"})),
            ("POST", "/goals/8/run", json!({"_from": "app"})),
            ("POST", "/goals/8/run", json!({"for": "n1"})),
            ("POST", "/tasks/12/answer", json!({"text": "a", "when": "now"})),
            ("POST", "/tasks/12/answer", json!({"text": "a", "when": "now", "for": ""})),
            ("POST", "/tasks/12/start", json!({"mode": "attach"})),
            ("POST", "/tasks/12/resume", json!({"mode": "queue"})),
            ("POST", "/tasks", json!({"title": "a", "project": "b"})),
            ("POST", "/tasks", json!({"title": "a", "project": "b", "status": "queued"})),
            ("POST", "/tasks", json!({"title": "a", "project": "b", "status": "planned", "pickup": {"mode": "new"}})),
            ("POST", "/tasks", json!({"title": "a", "project": "b", "pickup": {"mode": "new", "session_id": "s"}})),
            ("POST", "/backlog/3/promote", json!({"where": "queue"})),
            ("POST", "/releases", json!({"name": "a", "project": "b"})),
            ("POST", "/releases", json!({"name": "a", "project": "b", "now": false})),
            ("POST", "/releases", json!({"name": "a", "project": "b", "now": true, "after": ["G1"]})),
            ("POST", "/releases", json!({"name": "a", "project": "b", "after": []})),
            ("GET", "/search", json!("")),
            ("GET", "/search", json!("q")),
            ("GET", "/search", json!("q=a&q=b")),
            ("GET", "/search", json!("q=a&_from=app")),
            ("GET", "/search", json!("q=%zz")),
            ("GET", "/search", json!("q=a&limit=101")),
            ("GET", "/search", json!("q=a&limit=0")),
            ("GET", "/search", json!("q=a&limit=+5")),
        ] {
            assert!(asks(&app, method, path, given.clone()).is_err(), "{path} {given}");
        }
        assert_eq!(asks(&app, "GET", "/search", json!("q=gift%20card&limit=100")), Ok(false));
        for given in ["project=b", "project=b&limit=20", "project=b&limit=20&before=3"] {
            assert_eq!(asks(&app, "GET", "/releases", json!(given)), Ok(false), "{given}");
        }
        assert!(asks(&app, "GET", "/releases", json!("project=b&now=true")).is_err());
        let route = |method, path: &str| find(method, &format!("/tasks/api{path}")).unwrap().route;
        let good = format!("{{\"request_id\": \"{ID}\"}}");
        assert!(fields(route("POST", "/goals/8/restart"), None, good.as_bytes()).is_ok());
        assert!(fields(route("POST", "/goals/8/restart"), Some("a=b"), good.as_bytes()).is_err());
        for body in ["", "[]", "null", "{}", r#"{"request_id": "1"}"#, &good.replace('-', "0")] {
            assert!(fields(route("POST", "/goals/8/restart"), None, body.as_bytes()).is_err(), "{body}");
        }
        assert!(fields(route("GET", "/phone/mac"), None, b"{}").is_err());
    }

    #[test]
    fn a_nonce_is_used_once_by_a_phone() {
        let (app, _dir) = board(true);
        let head = |phone: &str, time: i64| Head { phone: phone.into(), time, nonce: "n".into(), signature: [0; 64], face: None };
        let now = now_ms();
        assert!(first_time(&app, &head("ph_1", now), now).unwrap());
        assert!(!first_time(&app, &head("ph_1", now), now).unwrap());
        assert!(first_time(&app, &head("ph_2", now), now).unwrap());

        // One is dropped a day after it could still be used, and with its phone.
        pair(&app, "ph_1", "a", "b", "secure_enclave");
        let left = || app.db.count("SELECT COUNT(*) FROM phone_nonces", p![]).unwrap();
        let mut later = head("ph_1", now + 1000);
        later.nonce = "m".into();
        first_time(&app, &later, now).unwrap();
        assert_eq!(left(), 3);
        crate::phones::remove(&app, "ph_1").unwrap();
        assert_eq!(left(), 1);
        pair(&app, "ph_1", "a", "b", "secure_enclave");
        let much_later = now + NONCES_KEPT_MS + 5000;
        first_time(&app, &head("ph_1", much_later), much_later).unwrap();
        assert_eq!(left(), 1);
    }

    #[test]
    fn a_used_nonce_is_still_used_after_a_restart() {
        let dir = tempfile::tempdir().unwrap();
        let now = now_ms();
        let head = Head { phone: "ph_1".into(), time: now, nonce: "n".into(), signature: [0; 64], face: None };
        for first in [true, false] {
            let app = App::new(crate::config::Config::for_tests(dir.path()), false).unwrap();
            assert_eq!(first_time(&app, &head, now).unwrap(), first);
        }
    }

    #[test]
    fn twenty_bad_attempts_in_a_minute_stop_an_address_for_a_minute() {
        let (limit, start) = (Limit::default(), Instant::now());
        let (one, two): (IpAddr, IpAddr) = ("192.168.1.8".parse().unwrap(), "192.168.1.9".parse().unwrap());
        let at = |secs: u64| start + Duration::from_secs(secs);
        for i in 0..19 {
            assert!(!limit.refused(one, at(i)), "{i}");
        }
        assert_eq!(limit.stopped(one, at(19)), None);
        // The first is a minute old by now, so this is the 19th.
        assert!(!limit.refused(one, at(60)));
        assert!(limit.refused(one, at(60)));
        assert_eq!((limit.stopped(one, at(60)), limit.stopped(one, at(119)), limit.stopped(two, at(60))), (Some(60), Some(1), None));
        assert_eq!(limit.stopped(one, at(120)), None);
        // It starts from nothing again.
        assert!(!limit.refused(one, at(121)));
    }

    #[test]
    fn many_addresses_dont_free_a_stopped_one_or_fill_the_memory() {
        let (limit, now) = (Limit::default(), Instant::now());
        let hog: IpAddr = "192.168.1.8".parse().unwrap();
        (0..TRIES).for_each(|_| _ = limit.refused(hog, now));
        for i in 0..ADDRESSES as u32 + 50 {
            limit.refused(IpAddr::V4((0x0a00_0000 + i).into()), now + Duration::from_millis(i as u64));
        }
        assert_eq!(limit.0.lock().len(), ADDRESSES);
        assert!(limit.stopped(hog, now + Duration::from_secs(5)).is_some());
    }

    #[test]
    fn only_tailscales_listener_reads_the_forwarded_address() {
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let mut h = HeaderMap::new();
        h.append("x-forwarded-for", "1.2.3.4, 100.101.102.103".parse().unwrap());
        assert_eq!(source(false, ip("127.0.0.1"), &h), ip("127.0.0.1"));
        assert_eq!(source(false, ip("192.168.1.8"), &h), ip("192.168.1.8"));
        assert_eq!(source(true, ip("192.168.1.8"), &h), ip("192.168.1.8"));
        // The last is the one it added; the phone could have sent the others.
        assert_eq!(source(true, ip("127.0.0.1"), &h), ip("100.101.102.103"));
        h.append("x-forwarded-for", "100.64.0.9".parse().unwrap());
        assert_eq!(source(true, ip("::1"), &h), ip("100.64.0.9"));
        h.append("x-forwarded-for", "someone".parse().unwrap());
        assert_eq!(source(true, ip("127.0.0.1"), &h), ip("127.0.0.1"));
    }

    #[test]
    fn a_phone_acts_only_while_its_request_runs() {
        assert_eq!(acting(), None);
        from_phone("p1", "Alex's iPhone", || {
            assert_eq!(acting_id().as_deref(), Some("p1"));
            assert_eq!(acting().as_deref(), Some("Alex's iPhone"));
            assert_eq!(said_from(board::OWNER, "Paused"), "Paused (from Alex's iPhone)");
            assert_eq!(said_from(board::OWNER, "Started from Alex's iPhone"), "Started from Alex's iPhone");
            assert_eq!(said_from("Board", "Queued"), "Queued");
            assert_eq!(std::thread::spawn(acting).join().unwrap(), None);
        });
        assert_eq!(said_from(board::OWNER, "Paused"), "Paused");
        let _ = std::panic::catch_unwind(|| from_phone("p1", "Alex's iPhone", || panic!("on purpose")));
        assert_eq!(acting(), None);
    }
}

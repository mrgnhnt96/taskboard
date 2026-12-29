//! What a phone does (docs/PHONE-API.md, "Acting"): each action once however often it's sent, only on an
//! item that still waits, and with the answer the app needs.

use std::collections::HashSet;

use parking_lot::{Condvar, Mutex};
use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::app::App;
use crate::board::{self, OWNER};
use crate::phone_guard::Match;
use crate::idea_plan::{split_done_when, with_done_when};
use crate::phone_files::{self, Of};
use crate::phone_reads::plan;
use crate::phone_sign::Code;
use crate::phone_text::no_commands;
use crate::util::*;
use crate::{api, dispatch, goal_plans, home, hours, human, ops, p, phone_needs, phone_push, usage_daily};

/// The actions each phone asked for in the last day, by the id it gave each, with what they answered: null
/// while one is under way.
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS phone_requests(
  phone TEXT NOT NULL, id TEXT NOT NULL, asked TEXT NOT NULL, answer TEXT, at TEXT NOT NULL,
  PRIMARY KEY(phone, id)) WITHOUT ROWID;
";
const KEPT_SECS: f64 = 24.0 * 3600.0;

type Fields = Map<String, Value>;

// ------------------------------------------------------------------ once

/// The actions under way now, by phone and request id. One in the table and not here was cut short.
#[derive(Default)]
pub struct Doing {
    ids: Mutex<HashSet<(String, String)>>,
    over: Condvar,
}

/// The request's place in the table, from before its action starts. Dropped without `done`, the action
/// failed, and the id is free again.
pub struct Once<'a> {
    app: &'a App,
    who: (String, String),
    done: bool,
}

/// What the request asks, whatever order its body has it in.
fn asked(m: &Match, f: &Fields) -> String {
    let mut body: Vec<_> = f.iter().filter(|(k, _)| *k != "request_id").map(|(k, v)| (k, v.to_string())).collect();
    body.sort();
    sha_hex(&format!("{}\n{body:?}", m.path()))
}

fn sha_hex(s: &str) -> String {
    Sha256::digest(s).iter().map(|b| format!("{b:02x}")).collect()
}

fn who(phone: &str, f: &Fields) -> (String, String) {
    (phone.to_string(), f.get("request_id").and_then(Value::as_str).unwrap_or("").to_ascii_lowercase())
}

/// The first answer to a request this phone already made, once there is one; None for a new one.
pub fn repeat(app: &App, m: &Match, phone: &str, f: &Fields) -> std::result::Result<Option<Value>, Code> {
    let who = who(phone, f);
    loop {
        // Held from the look at the table on, so the first can't end between that look and the wait.
        let mut doing = app.phone_doing.ids.lock();
        let row = app.db.q1("SELECT * FROM phone_requests WHERE phone = ? AND id = ? AND at > ?", p![who.0, who.1, iso(now_ts() - KEPT_SECS)]);
        let Some(row) = row.map_err(|e| crate::phone_guard::broke(app, e))? else { return Ok(None) };
        if row.st("asked") != asked(m, f) {
            return Err(Code::RequestIdReused);
        }
        if let Some(answer) = row.s("answer") {
            return Ok(Some(serde_json::from_str(answer).unwrap_or_else(|_| json!({"ok": true}))));
        }
        if !doing.contains(&who) {
            forget(app, &who).map_err(|e| crate::phone_guard::broke(app, e))?;
            return Err(Code::Conflict("Taskboard restarted while it did this. Check whether it's done before you try again.".into()));
        }
        app.phone_doing.over.wait(&mut doing);
    }
}

fn forget(app: &App, who: &(String, String)) -> Result<()> {
    app.db.x("DELETE FROM phone_requests WHERE phone = ? AND id = ?", p![who.0, who.1]).map(|_| ())
}

impl<'a> Once<'a> {
    /// Takes the request's id, or None when the same request came in just before.
    pub fn take(app: &'a App, m: &Match, phone: &str, f: &Fields) -> Result<Option<Once<'a>>> {
        let who = who(phone, f);
        let mut doing = app.phone_doing.ids.lock();
        app.db.x("DELETE FROM phone_requests WHERE at <= ?", p![iso(now_ts() - KEPT_SECS)])?;
        let row = p![who.0, who.1, asked(m, f), now_iso()];
        if app.db.changed("INSERT OR IGNORE INTO phone_requests(phone, id, asked, at) VALUES(?, ?, ?, ?)", row)? == 0 {
            return Ok(None);
        }
        doing.insert(who.clone());
        drop(doing);
        Ok(Some(Once { app, who, done: false }))
    }

    /// Keeps the action's answer for a repeat.
    pub fn done(mut self, answer: &Value) -> Result<()> {
        // It happened, so the id stays taken even if this can't be saved.
        self.done = true;
        self.app.db.x("UPDATE phone_requests SET answer = ? WHERE phone = ? AND id = ?", p![answer.to_string(), self.who.0, self.who.1]).map(|_| ())
    }
}

impl Drop for Once<'_> {
    fn drop(&mut self) {
        let mut doing = self.app.phone_doing.ids.lock();
        if !self.done {
            if let Err(e) = forget(self.app, &self.who) {
                self.app.info(format!("phones: a failed request's id is still taken: {}", e.message));
            }
        }
        doing.remove(&self.who);
        self.app.phone_doing.over.notify_all();
    }
}

// ------------------------------------------------------------------ what it's about

/// The contract's checks 12 and 13: the first answer when this request was made before, else whether it
/// can still be done.
pub fn before(app: &App, m: &Match, phone: &str, f: &Fields) -> std::result::Result<Option<Value>, Code> {
    if m.route.method != "POST" {
        return Ok(None);
    }
    too_long(m, f)?;
    if m.route.to == crate::phone_guard::To::Upload {
        return phone_files::before(app, phone, f);
    }
    if let Some(first) = repeat(app, m, phone, f)? {
        return Ok(Some(first));
    }
    match still_waits(app, m, f) {
        Ok(()) => Ok(None),
        // The same request may have dealt with it since the look for it.
        Err(no) => repeat(app, m, phone, f)?.ok_or(no).map(Some),
    }
}

/// The longest each text can be, in characters. One that's longer is refused, never cut.
fn limits(path: &str) -> &'static [(&'static str, usize)] {
    match path {
        "/tasks/:id/answer" => &[("text", 4000)],
        "/ideas/:ref/answer" => &[("answer", 4000)],
        "/tasks/:id/design/changes" | "/tasks/:id/did" | "/tasks/:id/owner-answer" => &[("note", 2000)],
        "/tasks" | "/backlog" => &[("title", 300)],
        "/ideas" => &[("title", 200), ("detail", 20_000)],
        "/ideas/:ref/dig" => &[("focus", 1000)],
        "/backlog/:id/drop" => &[("reason", 300)],
        "/releases" => &[("name", 80), ("notes", 2000)],
        "/phone/goal-plans" | "/phone/goal-plans/:id/retry" => &[("words", 20_000)],
        "/phone/files" => &[("name", 200)],
        "/phone/tasks/:id/edit" => &[("title", 300), ("detail", 20_000), ("done_when", 4_000)],
        _ => &[],
    }
}

/// What's wrong with a text that's too long.
fn too_long(m: &Match, f: &Fields) -> std::result::Result<(), Code> {
    for (name, most) in limits(m.route.path) {
        if f.get(*name).and_then(Value::as_str).is_some_and(|t| t.chars().count() > *most) {
            return Err(Code::BadRequest(format!("\"{name}\" can be up to {} characters.", comma(*most))));
        }
    }
    Ok(())
}

fn comma(n: usize) -> String {
    if n < 1000 { n.to_string() } else { format!("{},{:03}", n / 1000, n % 1000) }
}

/// The name in an item's `can` of what the request does.
fn action(m: &Match, f: &Fields) -> String {
    let said = |k: &str| f.get(k).and_then(Value::as_str).unwrap_or("");
    match m.route.path {
        "/tasks/:id/answer" if said("when") == "morning" => "answer_later",
        "/tasks/:id/pick" if said("when") == "morning" => "pick_later",
        "/tasks/:id/take-back" => "take_back",
        "/tasks/:id/did" => "done",
        "/tasks/:id/owner-answer" => said("answer"),
        path => path.rsplit('/').next().unwrap_or(""),
    }
    .to_string()
}

/// The needs item in `for` still waits, is about what the path names, and offers this action.
fn still_waits(app: &App, m: &Match, f: &Fields) -> std::result::Result<(), Code> {
    if !m.route.item {
        return Ok(());
    }
    let broke = |e| crate::phone_guard::broke(app, e);
    let of_goal = m.parts[2] == "goals";
    let task = if of_goal { None } else { board::find_task(app, home::number(&m.parts[3])).map_err(broke)? };
    let goal = if of_goal { parse_ref_str(&m.parts[3], "goal").ok().flatten() } else { None };
    let item = phone_needs::find(app, f.get("for").and_then(Value::as_str).unwrap_or("")).map_err(broke)?;
    let Some(item) = item else {
        return Err(Code::AlreadyHandled(handled(app, task.as_ref().map(Row::id)).map_err(broke)?));
    };
    let here = match (&task, goal) {
        (Some(t), _) => item["ref"] == human::task_ref(t),
        (_, Some(g)) => item["ref"] == rf("goal", g) && item["wave"].to_string() == m.parts[5],
        _ => false,
    };
    if !here {
        return Err(Code::Conflict("That item is about something else. Load the list again.".into()));
    }
    if item["can"].as_array().is_some_and(|c| c.iter().any(|c| *c == action(m, f))) {
        return Ok(());
    }
    Err(Code::Conflict(match item["kind"].as_str() {
        Some("lost") => "Its terminal closed, so there's no question to answer. Resume it instead.".into(),
        Some("question") => "Pick one of its answers instead.".into(),
        _ => "That can't be done with this item.".into(),
    }))
}

/// Whether the owner answered what task `id` waited for or dealt with it another way since `since`, where
/// and when. The log has what the owner did, and names the phone when it was from one.
fn dealt_with(app: &App, id: Option<i64>, since: &str) -> Result<Option<(bool, String, Option<f64>)>> {
    let last = app.db.q1("SELECT * FROM events WHERE task_id = ? AND who = ? AND at >= ? AND kind NOT IN ('note', 'handled') ORDER BY id DESC LIMIT 1", p![id, OWNER, since])?;
    Ok(last.map(|e| {
        let text = e.st("text");
        let place = match text.rsplit_once("(from ").and_then(|(_, p)| p.strip_suffix(')')) {
            Some(phone) => format!("from {phone}"),
            None => "on the Mac".into(),
        };
        (e.s("kind") == Some("answer"), place, e.s("at").and_then(parse_iso))
    }))
}

/// Why an action on an item that's gone does nothing, as a sentence.
fn handled(app: &App, task: Option<i64>) -> Result<String> {
    let Some((answered, place, at)) = dealt_with(app, task, &iso(now_ts() - KEPT_SECS))? else { return Ok("That was handled already.".into()) };
    let at = at.map(|t| format!(" at {}", hours::say_when(&local_dt(t).format("%Y-%m-%dT%H:%M").to_string()))).unwrap_or_default();
    Ok(format!("You {} this {place}{at}.", if answered { "answered" } else { "dealt with" }))
}

/// How the needs item `item` went, as a sentence, and when the owner dealt with it.
pub fn gone(app: &App, item: &Value) -> Result<(String, Option<String>)> {
    let task = item["ref"].as_str().filter(|r| !r.starts_with('G')).and_then(home::number);
    Ok(match dealt_with(app, task, item["at"].as_str().unwrap_or(""))? {
        Some((answered, place, at)) => (format!("{} {place}.", if answered { "Answered" } else { "Dealt with" }), at.map(iso)),
        None => ("It doesn't need you now.".into(), None),
    })
}

// ------------------------------------------------------------------ doing it

/// Does what the request asks as the owner, and says what the app needs to know.
pub fn act(app: &std::sync::Arc<App>, m: &Match, phone: &str, f: &Fields) -> std::result::Result<Value, Code> {
    let mut body = f.clone();
    body.remove("request_id");
    body.remove("for");
    let body = Value::Object(body);
    if m.route.path == "/tasks" && !as_bool(body.get("not_backlog"), false) {
        let (title, project) = (body_str(&body, "title"), body_str(&body, "project"));
        let like = ops::backlog_like(app, title.trim(), &project, body["goal_id"].as_i64()).map_err(|e| crate::phone_guard::broke(app, e))?;
        if !like.is_empty() {
            return Err(Code::BacklogMatch(like.iter().map(|b| json!({"ref": rf("issue", b.id()), "title": b.v("title")})).collect()));
        }
    }
    let mut answer = done(app, m, phone, &body).map_err(|e| crate::phone_guard::said_no(app, e))?;
    answer["ok"] = json!(true);
    Ok(answer)
}

fn done(app: &std::sync::Arc<App>, m: &Match, phone: &str, body: &Value) -> Result<Value> {
    let id = || m.parts[4].parse::<i64>().map_err(|_| ApiError::new(404, "That goal isn't there any more."));
    match m.route.path {
        "/phone/files/:id/drop" => return phone_files::drop(app, phone, &m.parts[4]).map(|_| json!({})),
        "/phone/tasks/:id/edit" => return edit(app, phone, &m.parts[4], body),
        "/phone/tasks/:id/drop" => return drop_task(app, &m.parts[4]),
        "/phone/goal-plans" => return Ok(json!({"plan": plan(app, &goal_plans::start(app, phone, body)?)?})),
        "/phone/goal-plans/:id/retry" => return Ok(json!({"plan": plan(app, &goal_plans::retry(app, id()?, body)?)?})),
        "/phone/goal-plans/:id/plan-as" => return Ok(json!({"plan": plan(app, &goal_plans::plan_as(app, id()?, &body_str(body, "as"))?)?})),
        "/phone/goal-plans/:id/drop" => return goal_plans::drop(app, id()?).map(|_| json!({})),
        "/phone/goals/:id/drop" => return goal_plans::drop_goal(app, id()?),
        "/phone/goals/:id/restore" => return goal_plans::restore_goal(app, id()?).map(|_| json!({})),
        "/phone/goals/:id/replan" => return Ok(json!({"plan": plan(app, &goal_plans::replan(app, id()?)?)?})),
        "/phone/push" => return Ok(json!({"push": phone_push::register(app, phone, body)?})),
        "/phone/alerts" => return Ok(json!({"alerts": phone_push::choose(app, phone, body)?})),
        "/alerts/:id/dismiss" => return dismiss(app, &m.parts[3]).map(|_| json!({})),
        "/alerts/:id/restore" => return restore(app, &m.parts[3]).map(|_| json!({})),
        _ => {}
    }
    let v = match body["files"].as_array() {
        // A reply takes its own files (`reply_files`), which go with it to the agent.
        _ if m.route.item => api::dispatch(app, "POST", &m.path(), &api::Query::new(), body)?,
        Some(files) if !files.is_empty() => with_files(app, m, phone, body)?,
        _ => api::dispatch(app, "POST", &m.path(), &api::Query::new(), &without(body, "files"))?,
    };
    if matches!(m.route.path, "/goals/:id/run" | "/tasks/:id/start") {
        goal_plans::settle_pairs(app)?;
    }
    let refs = |rows: &Value| rows.as_array().into_iter().flatten().map(|t| t["ref"].clone()).collect::<Vec<_>>();
    Ok(match m.route.path {
        "/tasks/:id/answer" | "/tasks/:id/pick" => json!({"held_until": v["held_until"], "files": v["files"]}),
        "/handled/:id/pull-back" => json!({"said": v["said"].as_str().map(no_commands)}),
        "/goals/:id/run" | "/tasks/:id/start" => json!({"limit_hint": v["limit_hint"].as_str().and_then(|_| waits_for_limit(app))}),
        "/goals/:id/restart" => json!({"restarted_now": v["restarted_now"]}),
        "/tasks/stop" => json!({"tasks": refs(&v["tasks"]), "paused": v["paused"]}),
        "/tasks" | "/ideas" | "/backlog" => json!({"ref": v["ref"]}),
        "/backlog/:id/promote" => json!({"ref": v["task"]["ref"], "status": v["task"]["status"]}),
        "/hours" => json!({"hours": crate::phone_rows::hours(app)}),
        _ => json!({}),
    })
}

fn without(body: &Value, key: &str) -> Value {
    let mut body = body.clone();
    if let Some(b) = body.as_object_mut() {
        b.remove(key);
    }
    body
}

/// Makes a task, idea or backlog item together with the files `phone` sent for it: with one of them gone
/// there's no item, and no agent sees the item before its files.
fn with_files(app: &App, m: &Match, phone: &str, body: &Value) -> Result<Value> {
    app.db.tx(|| {
        let v = api::dispatch(app, "POST", &m.path(), &api::Query::new(), &without(body, "files"))?;
        let r = v["ref"].as_str().unwrap_or("");
        let id = r.get(1..).and_then(|n| n.parse().ok()).ok_or_else(|| ApiError::new(500, "new work from a phone has no number"))?;
        let of = match m.route.path {
            "/ideas" => Of::Idea(id),
            "/backlog" => Of::Issue(id),
            _ => Of::Task(id),
        };
        phone_files::attach(app, phone, &body["files"], of)?;
        Ok(v)
    })
}

/// The task, while it's planned and an agent's.
fn planned(app: &App, id: &str) -> Result<Row> {
    match board::find_task(app, home::number(id))? {
        None => err(404, "That task isn't there any more."),
        Some(t) if t.s("status") != Some("planned") => err(409, "Work on it has begun."),
        Some(t) if human::is(&t) => err(409, "That one is yours to do."),
        Some(t) => Ok(t),
    }
}

/// Changes a planned task. What the request leaves out stays as it is.
fn edit(app: &App, phone: &str, id: &str, body: &Value) -> Result<Value> {
    app.db.tx(|| {
        let t = planned(app, id)?;
        let mut new = serde_json::Map::new();
        for k in ["title", "project"] {
            if let Some(v) = body.get(k).filter(|v| !v.is_null()) {
                new.insert(k.into(), v.clone());
            }
        }
        let said = |k: &str| body.get(k).and_then(Value::as_str);
        if said("detail").or(said("done_when")).is_some() {
            let whole = t.st("detail");
            let (detail, done_when) = split_done_when(&whole);
            let (detail, done_when) = (said("detail").unwrap_or(detail), said("done_when").or(done_when).unwrap_or(""));
            new.insert("detail".into(), json!(with_done_when(detail, done_when)));
        }
        if !new.is_empty() {
            api::patch_task(app, t.id(), &Value::Object(new))?;
        }
        phone_files::detach(app, &body["remove"], t.id())?;
        phone_files::attach(app, phone, &body["files"], Of::Task(t.id()))?;
        Ok(json!({"ref": rf("task", t.id())}))
    })
}

/// Turns down a planned task that's in no goal.
fn drop_task(app: &App, id: &str) -> Result<Value> {
    let t = planned(app, id)?;
    if t.i("goal_id").is_some() {
        return err(409, "It's part of a goal.");
    }
    api::delete_task(app, t.id()).map(|_| json!({}))
}

fn waits_for_limit(app: &App) -> Option<String> {
    let when = hours::say_when(&usage_daily::limited_until(app)?);
    Some(match when.split_once(' ').filter(|(day, _)| day.starts_with(char::is_alphabetic)) {
        Some((day, at)) => format!("It starts when today's usage limit resets, {day} at {at}."),
        None => format!("It starts when today's usage limit resets, at {when}."),
    })
}

/// Dismisses an alert whose item offers it.
fn dismiss(app: &App, id: &str) -> Result<()> {
    app.db.tx(|| {
        let up = phone_needs::all(app)?.into_iter().find(|i| i["kind"] == "alert" && i["put_off_id"] == id);
        match up {
            Some(i) if i["can"].as_array().is_some_and(|c| c.iter().any(|c| c == "dismiss")) => dispatch::dismiss_alert(app, id),
            Some(_) => err(409, "It stays until it's settled."),
            None => Ok(()),
        }
    })
}

/// Brings a needs item back that was put off or dismissed.
fn restore(app: &App, id: &str) -> Result<()> {
    if home::not_an_alert(id) {
        return app.db.tx(|| home::end_put_off(app, id));
    }
    app.db.tx(|| if dispatch::end_snooze(app, id)? { Ok(()) } else { dispatch::restore_alert(app, id) })
}

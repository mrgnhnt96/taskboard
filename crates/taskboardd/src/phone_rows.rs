//! The rows a phone shows (docs/PHONE-API.md, "Shapes"), and which of them a board write changed.

use crate::app::App;
use crate::board::{self, find_goal, find_task};
use crate::phone_groups::{self, Group};
use crate::p;
use crate::util::*;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};

const API: i64 = 1;
const MIN_API: i64 = 1;

/// What pairing knows about this Mac: its id, its name and where phones reach it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Identity {
    pub id: String,
    pub name: String,
    pub local_url: Option<String>,
    pub away_url: Option<String>,
}

pub(crate) fn hours(app: &App) -> Value {
    let h = crate::hours::state(app);
    json!({"on": h["on"], "open": h["open"], "span": h["span"], "today_until": h["today_until"], "next_open": h["next_open"]})
}

/// The `mac` object.
pub fn mac(app: &App) -> Result<Value> {
    let who = app.phones.identity.lock().clone();
    let running = app.db.q1(
        "SELECT COUNT(*) AS tasks, COUNT(DISTINCT goal_id) AS goals FROM tasks \
         WHERE status = 'working' OR (status = 'queued' AND start_job IS NOT NULL)",
        p![],
    )?;
    let n = |k: &str| running.as_ref().and_then(|r| r.i(k)).unwrap_or(0);
    let usage = crate::usage::state(app)["windows"].as_array().cloned().unwrap_or_default();
    Ok(json!({
        "id": who.id, "name": who.name, "version": env!("CARGO_PKG_VERSION"),
        "local_url": who.local_url, "away_url": who.away_url,
        "api": API, "min_api": MIN_API, "features": ["closed", "reopen", "held", "goal_filters", "stop_research", "files", "task_plans", "reply_files"], "tz": time_zone(),
        "running": {"goals": n("goals"), "tasks": n("tasks")}, "needs": crate::phone_needs::list(app, false)?.len(),
        "hours": hours(app),
        "usage": usage,
    }))
}

/// This PC's time zone by name ("America/Denver"), which Windows calls something else.
#[cfg(windows)]
fn time_zone() -> String {
    iana_time_zone::get_timezone().unwrap_or_else(|_| "UTC".into())
}

/// This Mac's time zone by name ("America/Denver"), from the link macOS keeps to it.
#[cfg(not(windows))]
fn time_zone() -> String {
    std::fs::read_link("/etc/localtime")
        .ok()
        .and_then(|p| p.to_str().and_then(|s| s.split_once("zoneinfo/")).map(|(_, z)| z.to_string()))
        .unwrap_or_else(|| "UTC".into())
}

fn goal_of(app: &App, id: Option<i64>) -> Result<Value> {
    Ok(find_goal(app, id)?.map(|g| json!({"ref": rf("goal", g.id()), "name": g.v("name")})).unwrap_or(Value::Null))
}

/// Whether `g` is ready to run, running (paused or not) or finished.
pub fn goal_state(app: &App, g: &Row) -> Result<&'static str> {
    Ok(state_of(g, &board::goal_dict(app, g)?))
}

fn state_of(g: &Row, d: &Value) -> &'static str {
    let touched = ["active", "queued", "done", "failed"].iter().any(|k| d[k].as_i64().unwrap_or(0) > 0);
    match () {
        _ if !d["finished_at"].is_null() => "finished",
        _ if !touched && !has(g.s("ran_at")) => "ready",
        _ => "running",
    }
}

/// A `goal_row`.
pub fn goal_row(app: &App, g: &Row) -> Result<Value> {
    let d = board::goal_dict(app, g)?;
    let n = |k: &str| d[k].as_i64().unwrap_or(0);
    let peek = d["peek"].as_array().cloned().unwrap_or_default();
    let state = state_of(g, &d);
    let still = n("active") + n("starting") == 0;
    let stuck = match () {
        _ if state != "running" => Value::Null,
        _ if !d["stopped"].is_null() => d["stopped"].clone(),
        _ if d["state"].as_str().is_some_and(|s| s.starts_with("Outcome not met")) => d["state"].clone(),
        _ if !d["after_blocker"].is_null() => d["after_blocker"].clone(),
        _ if still => peek.iter().map(|t| t["why"].clone()).find(|w| !w.is_null()).unwrap_or(Value::Null),
        _ => Value::Null,
    };
    let now: Vec<Value> = peek
        .iter()
        .filter(|t| t["status"] == "working")
        .take(3)
        .map(|t| json!({"ref": t["ref"], "title": t["title"], "status": t["status"]}))
        .collect();
    Ok(json!({
        "ref": d["ref"], "name": d["name"], "project": d["project"], "tldr": clip(g.s("tldr").unwrap_or(""), 200),
        "state": state, "paused": d["paused"], "start_at": d["start_at"],
        "total": d["total"], "done": d["done"], "active": d["active"], "queued": d["queued"], "needs": d["needs"], "failed": d["failed"],
        "counts": phone_groups::counts(app, &crate::shared::counted_tasks(app, g.id())?)?,
        "now": now, "stuck": stuck, "stop": crate::stop_close::of_goal(app, g.id())?, "finished_at": d["finished_at"], "updated_at": g.v("updated_at"),
    }))
}

/// A `task_row`.
pub fn task_row(app: &App, t: &Row) -> Result<Value> {
    let queued = t.s("status") == Some("queued");
    let pr = match board::pr_card(app, t) {
        Value::Null => Value::Null,
        pr => json!({"num": pr["num"], "checks": pr["checks"], "review": pr["review"]}),
    };
    Ok(json!({
        "ref": crate::human::task_ref(t), "title": t.v("title"), "project": t.v("project"),
        "goal": goal_of(app, t.i("goal_id"))?, "wave": t.v("wave"), "kind": t.s("kind").filter(|k| !k.is_empty()).unwrap_or("agent"),
        "status": t.v("status"), "failed": t.b("failed"), "lost": t.b("lost"), "stopped": crate::waitsfor::stopped(t), "starting": queued && t.i("start_job").is_some(),
        "stop": crate::stop_close::of_task(app, t)?,
        "group": Group::of(app, t)?.name(),
        "latest": t.s("latest").map(|s| clip(s, 240)),
        "waiting": if queued { crate::waitsfor::waiting_line(app, t)? } else { Value::Null },
        "start_at": t.v("start_at"), "pr": pr, "updated_at": t.v("updated_at"),
    }))
}

/// An `idea_row`.
pub fn idea_row(app: &App, i: &Row) -> Result<Value> {
    let d = crate::ideas::dict(app, i)?;
    let mut out = json!({});
    for k in ["ref", "title", "project", "state", "planning", "questions", "goal", "updated_at"] {
        out[k] = d[k].clone();
    }
    out["researching_since"] = match i.s("state") {
        Some("digging") => app.db.val(
            "SELECT started_at FROM idea_rounds WHERE idea_id = ? AND finished_at IS NULL ORDER BY id DESC LIMIT 1",
            p![i.id()],
        )?,
        _ => Value::Null,
    };
    Ok(out)
}

/// An `issue_row`.
pub fn issue_row(app: &App, b: &Row) -> Result<Value> {
    Ok(json!({
        "ref": rf("issue", b.id()), "kind": b.v("kind"), "title": b.v("title"), "project": b.v("project"),
        "goal": goal_of(app, b.i("goal_id"))?, "created_at": b.v("created_at"),
    }))
}

/// Something a phone shows that a write can change.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Thing {
    Task(i64),
    /// A task that was deleted, by its ref: the row that said whether it's a T or an H is gone.
    TaskGone(String),
    Goal(i64),
    Idea(i64),
    Issue(i64),
    GoalPlan(i64),
    Releases(String),
    Handled(String),
}

/// The event that says how `thing` is now, with its data.
pub fn event(app: &App, thing: &Thing) -> Result<Option<(&'static str, Value)>> {
    let row = |sql: &str, id: i64| app.db.q1(sql, p![id]);
    Ok(Some(match thing {
        Thing::Task(id) => match find_task(app, Some(*id))? {
            Some(t) => ("task", json!({"task": task_row(app, &t)?})),
            None => return Ok(None),
        },
        Thing::TaskGone(r) => ("task_gone", json!({"ref": r})),
        Thing::Goal(id) => match find_goal(app, Some(*id))?.filter(|g| !g.b("archived")) {
            Some(g) => ("goal", json!({"goal": goal_row(app, &g)?})),
            None => ("goal_gone", json!({"ref": rf("goal", *id)})),
        },
        Thing::Idea(id) => match row("SELECT * FROM ideas WHERE id = ?", *id)? {
            Some(i) => ("idea", json!({"idea": idea_row(app, &i)?})),
            None => ("idea_gone", json!({"ref": rf("idea", *id)})),
        },
        Thing::Issue(id) => match row("SELECT * FROM issues WHERE id = ? AND state = 'open'", *id)? {
            Some(b) => ("issue", json!({"issue": issue_row(app, &b)?})),
            None => ("issue_gone", json!({"ref": rf("issue", *id)})),
        },
        Thing::GoalPlan(id) => match row("SELECT * FROM goal_plans WHERE id = ? AND state != 'dropped'", *id)? {
            Some(g) => ("goal_plan", json!({"plan": crate::phone_reads::plan(app, &g)?})),
            None => ("goal_plan_gone", json!({"id": id})),
        },
        Thing::Releases(p) => ("releases", json!({"project": p})),
        Thing::Handled(p) => ("handled", json!({"project": p})),
    }))
}

/// What the page of `thing` shows that its row doesn't have: a goal's plan check, and its waves' names and
/// holds. One that changes leaves the row as it was, and the page still has to be read again.
pub fn page_only(app: &App, thing: &Thing) -> Result<Value> {
    let Thing::Goal(id) = thing else { return Ok(Value::Null) };
    let check = app.db.q1("SELECT id, finished_at FROM plan_reviews WHERE goal_id = ? ORDER BY id DESC LIMIT 1", p![id])?;
    let waves = app.db.q("SELECT * FROM goal_waves WHERE goal_id = ? ORDER BY wave", p![id])?;
    Ok(json!([check.map(|r| json!([r.id(), r.v("finished_at")])), waves]))
}

/// Tables whose rows are part of something else: how to find what a row belongs to, as `k`.
/// The first ones lose rows, so what theirs belonged to is remembered.
const PARTS: &[(&str, &str, fn(&Row) -> Option<Thing>)] = &[
    ("task_goals", "SELECT x.rowid AS n, x.goal_id AS k FROM task_goals x", goal_part),
    ("goal_waves", "SELECT x.rowid AS n, x.goal_id AS k FROM goal_waves x", goal_part),
    ("releases", "SELECT x.rowid AS n, x.project AS k FROM releases x", release_part),
    ("pending_cuts", "SELECT x.rowid AS n, x.project AS k FROM pending_cuts x", release_part),
    ("release_lines", "SELECT x.rowid AS n, x.project AS k FROM release_lines x", release_part),
    ("line_runs", "SELECT x.rowid AS n, l.project AS k FROM line_runs x JOIN release_lines l ON l.id = x.line_id", release_part),
    ("line_tags", "SELECT x.rowid AS n, l.project AS k FROM line_tags x JOIN release_lines l ON l.id = x.line_id", release_part),
    ("release_tasks", "SELECT x.rowid AS n, l.project AS k FROM release_tasks x JOIN release_lines l ON l.id = x.line_id", release_part),
    ("plan_reviews", "SELECT x.rowid AS n, x.goal_id AS k FROM plan_reviews x", goal_part),
    ("idea_notes", "SELECT x.rowid AS n, x.idea_id AS k FROM idea_notes x", idea_part),
    ("idea_rounds", "SELECT x.rowid AS n, x.idea_id AS k FROM idea_rounds x", idea_part),
    ("jobs", "SELECT x.rowid AS n, t.id AS k FROM jobs x JOIN tasks t ON t.id = x.task_id AND (t.status IN ('queued', 'needs') OR x.purpose = 'stop')", task_part),
    ("events", "SELECT x.rowid AS n, t.project AS k FROM events x JOIN tasks t ON t.id = x.task_id AND x.kind = 'handled'", handled_part),
];
const REMEMBERED: usize = 5;

fn goal_part(r: &Row) -> Option<Thing> {
    r.i("k").map(Thing::Goal)
}
fn idea_part(r: &Row) -> Option<Thing> {
    r.i("k").map(Thing::Idea)
}
fn task_part(r: &Row) -> Option<Thing> {
    r.i("k").map(Thing::Task)
}
fn release_part(r: &Row) -> Option<Thing> {
    r.s("k").map(|p| Thing::Releases(p.into()))
}
fn handled_part(r: &Row) -> Option<Thing> {
    r.s("k").map(|p| Thing::Handled(p.into()))
}

/// What rows belonged to when last seen: a deleted row, or a task that moved, no longer says.
#[derive(Default)]
pub struct Seen {
    /// Each task's ref and goal.
    tasks: HashMap<i64, (String, Option<i64>)>,
    parts: HashMap<(&'static str, i64), Thing>,
}

impl Seen {
    pub fn read(app: &App) -> Result<Seen> {
        let mut seen = Seen::default();
        for t in app.db.q("SELECT id, kind, goal_id FROM tasks", p![])? {
            seen.tasks.insert(t.id(), (crate::human::task_ref(&t), t.i("goal_id")));
        }
        for (table, sql, thing) in &PARTS[..REMEMBERED] {
            for r in app.db.q(sql, p![])? {
                if let (Some(n), Some(t)) = (r.i("n"), thing(&r)) {
                    seen.parts.insert((table, n), t);
                }
            }
        }
        Ok(seen)
    }

    /// Everything a phone shows that the changed `rows` (table, rowid) are part of, each once.
    pub fn things(&mut self, app: &App, rows: &[(String, i64)]) -> Result<Vec<Thing>> {
        let mut out = HashSet::new();
        let mut tasks = HashSet::new();
        for (table, id) in rows.iter().collect::<HashSet<_>>() {
            match table.as_str() {
                "tasks" => {
                    tasks.insert(*id);
                    self.task(app, *id, &mut out)?;
                }
                "goals" => {
                    out.insert(Thing::Goal(*id));
                    // Its tasks' rows show its name, and wait while it's paused. One that failed is done with
                    // once the goal finishes without it.
                    let open = app.db.q("SELECT id FROM tasks WHERE goal_id = ? AND (status != 'done' OR failed = 1)", p![id])?;
                    out.extend(open.iter().map(|t| Thing::Task(t.id())));
                }
                "ideas" => _ = out.insert(Thing::Idea(*id)),
                "issues" => _ = out.insert(Thing::Issue(*id)),
                "goal_plans" => _ = out.insert(Thing::GoalPlan(*id)),
                other => self.part(app, other, *id, &mut out)?,
            }
        }
        for id in &tasks {
            // A plan has the row of the task it made.
            out.extend(crate::goal_plans::that_made(app, crate::phone_files::Of::Task(*id))?.map(|g| Thing::GoalPlan(g.id())));
        }
        if !tasks.is_empty() {
            // A queued task says what it waits for, so it changes with the tasks it waits for.
            for t in app.db.q("SELECT * FROM tasks WHERE status = 'queued'", p![])? {
                if crate::waitsfor::deps(&t).iter().any(|d| tasks.contains(d)) {
                    out.insert(Thing::Task(t.id()));
                }
            }
        }
        let mut out: Vec<Thing> = out.into_iter().collect();
        out.sort();
        Ok(out)
    }

    fn task(&mut self, app: &App, id: i64, out: &mut HashSet<Thing>) -> Result<()> {
        let before = match find_task(app, Some(id))? {
            Some(t) => {
                out.insert(Thing::Task(id));
                out.extend(crate::shared::goal_ids(app, id)?.into_iter().map(Thing::Goal));
                out.extend(t.i("goal_id").map(Thing::Goal));
                self.tasks.insert(id, (crate::human::task_ref(&t), t.i("goal_id")))
            }
            None => {
                let was = self.tasks.remove(&id);
                out.insert(Thing::TaskGone(was.as_ref().map(|w| w.0.clone()).unwrap_or_else(|| rf("task", id))));
                was
            }
        };
        out.extend(before.and_then(|b| b.1).map(Thing::Goal));
        Ok(())
    }

    fn part(&mut self, app: &App, table: &str, id: i64, out: &mut HashSet<Thing>) -> Result<()> {
        let Some(i) = PARTS.iter().position(|(t, ..)| *t == table) else { return Ok(()) };
        let (name, sql, thing) = PARTS[i];
        let is = app.db.q1(&format!("{sql} WHERE x.rowid = ?"), p![id])?.as_ref().and_then(thing);
        if i < REMEMBERED {
            out.extend(match &is {
                Some(t) => self.parts.insert((name, id), t.clone()),
                None => self.parts.remove(&(name, id)),
            });
        }
        match &is {
            // A failed task is done with once its goal goes on past its wave.
            Some(Thing::Goal(g)) if name == "goal_waves" => {
                let failed = app.db.q("SELECT id FROM tasks WHERE goal_id = ? AND status = 'done' AND failed = 1", p![g])?;
                out.extend(failed.iter().map(|t| Thing::Task(t.id())));
            }
            // An answer held for later moves its task to another of its goal's counts.
            Some(Thing::Task(t)) => {
                out.extend(crate::shared::goal_ids(app, *t)?.into_iter().map(Thing::Goal));
                out.extend(find_task(app, Some(*t))?.and_then(|t| t.i("goal_id")).map(Thing::Goal));
            }
            _ => {}
        }
        out.extend(is);
        Ok(())
    }
}

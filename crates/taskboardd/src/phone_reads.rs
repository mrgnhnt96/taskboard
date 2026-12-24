//! What a phone reads (docs/PHONE-API.md, "New routes"): small rows a page at a time, and one thing in full.

use std::collections::HashSet;

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use serde_json::{json, Map, Value};

use crate::app::App;
use crate::board::{self, find_goal};
use crate::idea_plan::split_done_when;
use crate::phone_files::{self, Of};
use crate::phone_groups::{self, Group};
use crate::phone_guard::Match;
use crate::phone_rows::{goal_row, idea_row, issue_row, task_row};
use crate::phone_text::{cut, no_commands, no_paths, page};
use crate::util::*;
use crate::{days, goal_plans, home, human, ideas, p, phone_needs, phone_push, plan_review, projects, releases, waves};

type Asked = Map<String, Value>;

/// The answer to `GET` route `m`, asked with `f` by `phone`.
pub fn read(app: &App, m: &Match, phone: &str, f: &Asked) -> Result<Value> {
    let last = m.parts.last().map_or("", String::as_str);
    match m.route.path {
        "/phone/me" => me(app, phone),
        "/phone/projects" => project_list(app, f),
        "/phone/needs" => needs(app, f),
        "/phone/needs/held" => listed(phone_needs::held(app)?, f),
        "/phone/needs/closed" => closed(app, f),
        "/phone/goals" => goals(app, f),
        "/phone/goals/:id" => goal(app, &live_goal(app, last)?),
        "/phone/goal-plans" => plans(app, f),
        "/phone/goal-plans/:id" => plan(app, &goal_plans::get(app, plan_id(last)?)?),
        "/phone/tasks" => tasks(app, f),
        "/phone/tasks/:id" => task(app, &found_task(app, last)?),
        "/phone/history" => history(app, f),
        "/phone/attachments" => attachments(app, f),
        "/phone/text" => text(app, f),
        "/phone/ideas" => idea_list(app, f),
        "/phone/ideas/:ref" => idea(app, &ideas::get(app, last)?),
        "/phone/backlog" => backlog(app, f),
        "/phone/backlog/:id" => issue(app, &found_issue(app, last)?),
        "/phone/releases/:ref" => release(app, last, f),
        "/phone/releases/:ref/work" => release_work(app, &m.parts[4], f),
        path => err(404, format!("Nothing answers {path}.")),
    }
}

fn asked<'a>(f: &'a Asked, k: &str) -> Option<&'a str> {
    f.get(k).and_then(Value::as_str).filter(|s| !s.is_empty())
}

/// One page of `rows`, which come newest (or first) first, each with a name that stays its own. The
/// cursor names the last row sent and where it stood, so a page goes on from there after rows move.
fn paged<T>(rows: Vec<(String, T)>, f: &Asked, show: impl Fn(&T) -> Result<Value>) -> Result<Value> {
    let limit = match asked(f, "limit").map(str::parse::<usize>) {
        None => 30,
        Some(Ok(n)) => n.clamp(1, 100),
        Some(Err(_)) => return err(400, "`limit` is a number from 1 to 100."),
    };
    let from = match asked(f, "cursor") {
        None => 0,
        Some(c) => {
            let bad = || ApiError::new(400, "That page can't be found. Load the list again.");
            let c = c.strip_prefix("c_").and_then(|c| URL_SAFE_NO_PAD.decode(c).ok()).and_then(|b| String::from_utf8(b).ok());
            let (at, name) = c.as_deref().and_then(|c| c.split_once(' ')).ok_or_else(bad)?;
            let at: usize = at.parse().map_err(|_| bad())?;
            rows.iter().position(|(n, _)| n == name).map_or(at, |i| i + 1)
        }
    };
    let total = rows.len();
    let end = from.saturating_add(limit).min(total);
    let some = rows.get(from..end).unwrap_or(&[]);
    let next = some.last().filter(|_| end < total).map(|(name, _)| format!("c_{}", URL_SAFE_NO_PAD.encode(format!("{end} {name}"))));
    let items = some.iter().map(|(_, r)| show(r)).collect::<Result<Vec<_>>>()?;
    Ok(json!({"items": items, "total": total, "next": next}))
}

fn named(rows: Vec<Row>) -> Vec<(String, Row)> {
    rows.into_iter().map(|r| (r.id().to_string(), r)).collect()
}

/// Rows of `sql`, whose `project` is the one asked for when one is.
fn of_project(app: &App, sql: &str, order: &str, f: &Asked) -> Result<Vec<Row>> {
    let project = json!(asked(f, "project"));
    app.db.q(&format!("{sql} AND (? IS NULL OR project = ?) ORDER BY {order}"), p![project, project])
}

fn add(row: &mut Value, more: Value) {
    if let (Some(row), Value::Object(more)) = (row.as_object_mut(), more) {
        row.extend(more);
    }
}

/// `field` cut to size, or null when there's none.
fn maybe(row: &mut Value, field: &str, text: Option<&str>) {
    row[field] = Value::Null;
    if let Some(t) = text.filter(|t| !t.trim().is_empty()) {
        cut(row, field, t);
    }
}

fn me(app: &App, phone: &str) -> Result<Value> {
    let Some(p) = crate::phones::find(app, phone)? else { return err(404, "This iPhone isn't paired any more.") };
    Ok(json!({
        "phone": {"id": p.v("id"), "name": p.v("name"), "key_type": p.v("request_key_type"), "paired_at": p.v("paired_at")},
        "alerts": phone_push::choices(&p), "push": phone_push::state(app, &p),
    }))
}

fn project_list(app: &App, f: &Asked) -> Result<Value> {
    let rows = projects::list_projects(app)?.into_iter().map(|p| (p["name"].as_str().unwrap_or("").to_string(), p)).collect();
    paged(rows, f, |p| {
        let here = p["path"].as_str().is_some_and(|d| !d.is_empty() && expand_home(d).is_dir());
        Ok(json!({"name": p["name"], "can_run": here, "releases": releases::on(app, p["name"].as_str().unwrap_or(""))}))
    })
}

fn needs(app: &App, f: &Asked) -> Result<Value> {
    let later = matches!(asked(f, "later"), Some("1" | "true"));
    listed(phone_needs::list(app, later)?, f)
}

/// A page of needs items, of one project when it's asked for.
fn listed(items: Vec<Value>, f: &Asked) -> Result<Value> {
    let project = asked(f, "project");
    let rows = items.into_iter().filter(|i| project.is_none_or(|p| i["project"] == p));
    paged(rows.map(|i| (i["key"].as_str().unwrap_or("").to_string(), i)).collect(), f, |i| Ok(i.clone()))
}

/// The owner's to-dos they closed today without doing them, which Reopen puts back.
fn closed(app: &App, f: &Asked) -> Result<Value> {
    let project = json!(asked(f, "project"));
    let rows = app.db.q(
        "SELECT t.* FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id WHERE t.kind = ? AND t.status = 'done' AND t.owner_answer IN (?, ?) \
         AND t.finished_at >= ? AND COALESCE(g.archived, 0) = 0 AND (? IS NULL OR t.project = ?) ORDER BY t.finished_at DESC, t.id DESC",
        p![human::KIND, human::NOT_NEEDED, human::CANT_DO, iso(days::start_of(days::today())), project, project],
    )?;
    paged(named(rows), f, |t| {
        let goal = find_goal(app, t.i("goal_id"))?.map(|g| json!({"ref": rf("goal", g.id()), "name": g.v("name")}));
        Ok(json!({"ref": human::task_ref(t), "title": t.v("title"), "project": t.v("project"), "goal": goal, "how": t.v("owner_answer"), "at": t.v("finished_at")}))
    })
}

fn goals(app: &App, f: &Asked) -> Result<Value> {
    let state = asked(f, "state").unwrap_or("");
    if !["running", "ready", "finished"].contains(&state) {
        return err(400, "`state` is running, ready or finished.");
    }
    let mut rows = of_project(app, "SELECT * FROM goals WHERE COALESCE(archived, 0) = 0", "updated_at DESC, id DESC", f)?;
    let mut failed = None;
    rows.retain(|g| match crate::phone_rows::goal_state(app, g) {
        Ok(s) => s == state,
        Err(e) => {
            failed = Some(e);
            false
        }
    });
    match failed {
        Some(e) => Err(e),
        None => paged(named(rows), f, |g| goal_row(app, g)),
    }
}

fn live_goal(app: &App, r: &str) -> Result<Row> {
    match find_goal(app, parse_ref_str(r, "goal")?)?.filter(|g| !g.b("archived")) {
        Some(g) => Ok(g),
        None => err(404, "That goal isn't there any more."),
    }
}

fn found_task(app: &App, r: &str) -> Result<Row> {
    match board::find_task(app, home::number(r))? {
        Some(t) => Ok(t),
        None => err(404, "That task isn't there any more."),
    }
}

fn found_issue(app: &App, r: &str) -> Result<Row> {
    match app.db.q1("SELECT * FROM issues WHERE id = ?", p![parse_ref_str(r, "issue")?])? {
        Some(b) => Ok(b),
        None => err(404, "That backlog item isn't there any more."),
    }
}

/// What a goal's or task's own page offers: what it needs first, then `more`, each with whether it needs
/// Face ID.
fn offers(row: &mut Value, item: Option<Value>, more: &[(&str, bool)]) {
    let list = |k: &str| item.as_ref().and_then(|i| i[k].as_array().cloned()).unwrap_or_default();
    let (mut can, mut face) = (list("can"), list("face_id"));
    for (what, needs_face) in more {
        if !can.iter().any(|c| c == what) {
            can.push(json!(what));
            if *needs_face {
                face.push(json!(what));
            }
        }
    }
    add(row, json!({"needs_key": item.map(|i| i["key"].clone()), "can": can, "face_id": face}));
}

/// A `goal`.
pub fn goal(app: &App, g: &Row) -> Result<Value> {
    let mut row = goal_row(app, g)?;
    let tasks = board::goal_tasks(app, g.id())?;
    let list = if waves::uses_waves(&tasks) { waves::waves(app, g, &tasks)? } else { vec![] };
    let stages: Vec<Value> = list
        .iter()
        .take(100)
        .map(|w| {
            let failed = w["failed"].as_array().map_or(0, Vec::len);
            Ok(json!({"wave": w["wave"], "name": w["name"], "state": w["state"], "total": w["total"], "done": w["done"], "failed": failed, "stop_after": w["stop_after"],
                "counts": phone_groups::counts(app, tasks.iter().filter(|t| t.i("wave") == w["wave"].as_i64()))?}))
        })
        .collect::<Result<_>>()?;
    let review = plan_review::card(app, g.id())?;
    let problems = review["findings"].as_array().into_iter().flatten().take(20).map(|p| p["short"].clone()).collect::<Vec<_>>();
    let has_problems = review["state"] == "done" && !problems.is_empty();
    let checked = if review.is_null() { Value::Null } else { json!({"state": review["state"], "problems": problems}) };
    add(&mut row, json!({"cut": [], "waves": stages, "plan_check": checked, "attachments": attached(app, None, Some(g.id()))?.len(), "plan": made_from(app, Of::Goal(g.id()))?}));
    cut(&mut row, "outcome", g.s("outcome").unwrap_or(""));
    let result = goal_result(&row, &tasks);
    maybe(&mut row, "result", result.as_deref());

    let mut can = vec![];
    let n = |k: &str| row[k].as_i64().unwrap_or(0);
    let untouched = n("total") > n("done") + n("failed") + n("active") + n("queued") + n("needs");
    match row["state"].as_str() {
        Some("finished") => {}
        _ if g.b("paused") => can.push(("unpause", true)),
        state => {
            if untouched {
                can.extend([("run", true), ("run_at", true)]);
            }
            if state == Some("running") {
                can.push(("pause", false));
            } else if !has(g.s("start_at")) {
                can.push(("drop", false));
                if has_problems {
                    can.push(("replan", false));
                }
            }
        }
    }
    if has(g.s("start_at")) {
        can.push(("unschedule", false));
    }
    if !home::stopped_tasks(app, g.id())?.is_empty() {
        can.push(("restart", true));
    }
    for t in &tasks {
        if t.s("status") != Some("done") && board::live_session(app, t)?.is_some() {
            can.push(("stop", false));
            break;
        }
    }
    offers(&mut row, phone_needs::about(app, &rf("goal", g.id()))?, &can);
    Ok(row)
}

/// What a finished goal did: its tasks' own summaries.
fn goal_result(row: &Value, tasks: &[Row]) -> Option<String> {
    let done = tasks.iter().filter(|t| row["state"] == "finished" && t.s("status") == Some("done") && !t.b("failed"));
    let lines: Vec<&str> = done.filter_map(|t| t.s("summary").map(str::trim).filter(|s| !s.is_empty())).collect();
    (!lines.is_empty()).then(|| lines.join("\n\n"))
}

fn plan_id(s: &str) -> Result<i64> {
    s.parse().map_err(|_| ApiError::new(404, "That isn't being planned any more."))
}

fn plans(app: &App, f: &Asked) -> Result<Value> {
    goal_plans::settle(app)?;
    // A goal has a list of its own. A task outside goals has only this one.
    let rows = app.db.q(
        "SELECT * FROM goal_plans WHERE state IN ('planning', 'failed') OR (state = 'planned' AND task_id IN \
         (SELECT id FROM tasks WHERE goal_id IS NULL AND status != 'done')) ORDER BY id DESC",
        p![],
    )?;
    paged(named(rows), f, |g| plan(app, g))
}

/// A `goal_plan`.
pub fn plan(app: &App, g: &Row) -> Result<Value> {
    let made = board::find_task(app, g.i("task_id"))?.filter(|t| t.i("goal_id").is_none() && t.s("status") != Some("done"));
    let mut row = json!({
        "id": g.id(), "project": g.v("project"), "created_at": g.v("created_at"), "state": g.v("state"), "step": g.v("step"),
        "error": g.s("error").map(no_commands), "goal": rf_opt("goal", g.i("goal_id")), "run": g.b("run"), "run_dropped": g.s("run_dropped").map(no_commands), "cut": [],
        "as": goal_plans::into(g).name(), "task": rf_opt("task", g.i("task_id")),
        "row": made.map(|t| task_row(app, &t)).transpose()?, "attachments": phone_files::count(app, Of::Plan(g.id()))?,
        "other": other_plan(app, g)?,
    });
    cut(&mut row, "words", &g.st("words"));
    Ok(row)
}

/// The plan of the same words as the other kind.
fn other_plan(app: &App, g: &Row) -> Result<Value> {
    let Some(o) = goal_plans::other(app, g)? else { return Ok(Value::Null) };
    Ok(json!({"id": o.id(), "as": goal_plans::into(&o).name(), "state": o.v("state"), "ref": rf_opt("task", o.i("task_id")).as_str().map(String::from).or(rf_opt("goal", o.i("goal_id")).as_str().map(String::from))}))
}

/// What a task's or goal's page says about the plan it was made from: the owner's words, and the plan of
/// them as the other kind.
fn made_from(app: &App, of: Of) -> Result<Value> {
    let Some(g) = goal_plans::that_made(app, of)? else { return Ok(Value::Null) };
    let mut row = json!({"id": g.id(), "cut": [], "other": other_plan(app, &g)?});
    cut(&mut row, "words", &g.st("words"));
    Ok(row)
}

fn tasks(app: &App, f: &Asked) -> Result<Value> {
    let state = match asked(f, "state") {
        None => "1",
        Some("running") => "(status = 'working' OR (status = 'queued' AND start_job IS NOT NULL))",
        Some("queued") => "status = 'queued' AND start_job IS NULL",
        Some("needs") => "status = 'needs'",
        Some("planned") => "status = 'planned'",
        Some("done") => "status = 'done'",
        Some(_) => return err(400, "`state` is running, needs, queued, planned or done."),
    };
    let newest = "updated_at DESC, id DESC";
    if ["group", "q", "wave"].iter().any(|k| asked(f, k).is_some()) && matches!(asked(f, "goal"), None | Some("none")) {
        return err(400, "`group`, `q` and `wave` find tasks of one `goal`.");
    }
    let rows = match asked(f, "goal") {
        None => of_project(app, &format!("SELECT * FROM tasks WHERE {state}"), newest, f)?,
        Some("none") => of_project(app, &format!("SELECT * FROM tasks WHERE {state} AND goal_id IS NULL"), newest, f)?,
        Some(r) => {
            let id = live_goal(app, r)?.id();
            let wave = match asked(f, "wave").map(str::parse::<i64>) {
                None => String::new(),
                Some(Ok(n)) => format!(" AND wave = {n}"),
                Some(Err(_)) => return err(400, "`wave` is a wave's number."),
            };
            let rows = of_project(app, &format!("SELECT * FROM tasks WHERE {state} AND goal_id = {id}{wave}"), "position, id", f)?;
            let groups = asked(f, "group").map(Group::read).transpose()?;
            phone_groups::find(app, rows, groups.as_deref(), asked(f, "q"))?
        }
    };
    paged(named(rows), f, |t| task_row(app, t))
}

/// A `task`.
pub fn task(app: &App, t: &Row) -> Result<Value> {
    let mut row = task_row(app, t)?;
    let pr = board::pr_card(app, t);
    if !pr.is_null() {
        let flow = jloads_obj(t.s("pr_flow"));
        let failing = flow.get("rec").map(|r| crate::prflow::failing(app, t, &flow, r)).unwrap_or_default();
        row["pr"] = json!({
            "num": pr["num"], "url": pr["url"], "title": pr["title"], "checks": pr["checks"], "review": pr["review"],
            "label": pr["stage"]["label"], "failing": failing.into_iter().take(10).collect::<Vec<_>>(),
        });
    }
    let done = t.s("status") == Some("done");
    add(&mut row, json!({
        "cut": [], "started_at": t.v("started_at"), "finished_at": t.v("finished_at"), "attachments": attached(app, Some(t.id()), None)?.len(),
        "plan": made_from(app, Of::Task(t.id()))?, "est_min": t.v("est_min"),
    }));
    // While it can be edited, its details and when it's done are two texts.
    let planned = t.s("status") == Some("planned") && !human::is(t);
    let (detail, done_when) = match t.s("detail").unwrap_or("") {
        d if planned => split_done_when(d),
        d => (d, None),
    };
    cut(&mut row, "detail", detail);
    maybe(&mut row, "done_when", done_when);
    maybe(&mut row, "result", t.s("summary").filter(|_| done));

    let mut can = vec![];
    let waits = matches!(t.s("status"), Some("planned" | "queued")) && t.i("start_job").is_none();
    if waits && !human::is(t) {
        can.extend([("start", true), ("start_at", true)]);
        if has(t.s("start_at")) {
            can.push(("unschedule", false));
        }
        if crate::waitsfor::stopped(t) {
            can.push(("resume", true));
        }
    }
    if planned {
        can.push(("edit", false));
        if t.i("goal_id").is_none() {
            can.push(("drop", false));
        }
    }
    // One closed by hand asks nothing of the owner, so no item of theirs offers this.
    if !done && t.b("lost") {
        can.push(("resume", true));
    }
    if !done && board::live_session(app, t)?.is_some() {
        can.push(("stop", false));
    }
    offers(&mut row, phone_needs::about(app, &human::task_ref(t))?, &can);
    Ok(row)
}

/// A task or backlog item's log, without what a terminal or an agent said to another.
fn history(app: &App, f: &Asked) -> Result<Value> {
    let of = asked(f, "of").unwrap_or("");
    let rows = if of.starts_with(['B', 'b']) {
        app.db.q("SELECT * FROM issue_events WHERE issue_id = ? ORDER BY at DESC, id DESC", p![found_issue(app, of)?.id()])?
    } else {
        app.db.q("SELECT * FROM events WHERE task_id = ? AND kind NOT IN ('handoff', 'midna') ORDER BY at DESC, id DESC", p![found_task(app, of)?.id()])?
    };
    let line = |e: Row| {
        let text = no_paths(&no_commands(&e.st("text")));
        (!text.is_empty()).then(|| (e.id().to_string(), json!({"id": e.id(), "at": e.v("at"), "who": e.v("who"), "text": clip(&text, crate::phone_text::FIELD)})))
    };
    paged(rows.into_iter().filter_map(line).collect(), f, |e| Ok(e.clone()))
}

fn attached(app: &App, task: Option<i64>, goal: Option<i64>) -> Result<Vec<Row>> {
    let rows = app.db.q(
        "SELECT * FROM attachments WHERE removed_at IS NULL AND (task_id = ? OR goal_id = ? OR task_id IN (SELECT id FROM tasks WHERE goal_id = ?)) ORDER BY at DESC, id DESC",
        p![task, goal, goal],
    )?;
    // One attached to the goal and to a task of it shows once.
    let mut seen = HashSet::new();
    Ok(rows.into_iter().filter(|a| seen.insert(a.st("url"))).collect())
}

fn attachments(app: &App, f: &Asked) -> Result<Value> {
    let of = asked(f, "of").unwrap_or("");
    let newest = |app: &App, of: Of| phone_files::attached(app, of).map(|all| all.into_iter().rev().collect::<Vec<_>>());
    let rows = match of.get(..1).unwrap_or("") {
        "G" | "g" => attached(app, None, Some(live_goal(app, of)?.id()))?,
        "I" | "i" => newest(app, Of::Idea(ideas::get(app, of)?.id()))?,
        "B" | "b" => newest(app, Of::Issue(found_issue(app, of)?.id()))?,
        "p" => newest(app, Of::Plan(goal_plans::get(app, plan_id(of.strip_prefix("plan:").unwrap_or(""))?)?.id()))?,
        _ => attached(app, Some(found_task(app, of)?.id()), None)?,
    };
    paged(named(rows), f, |a| {
        let url = a.st("url");
        let web = url.starts_with("https://") || url.starts_with("http://");
        let of = match board::find_task(app, a.i("task_id"))? {
            Some(t) => json!(human::task_ref(&t)),
            None => ["goal", "idea", "issue"].into_iter().map(|k| rf_opt(k, a.i(&format!("{k}_id")))).find(|r| !r.is_null()).unwrap_or(Value::Null),
        };
        Ok(json!({
            "id": a.id(), "kind": a.v("kind"), "title": board::attachment_title(&a.st("title"), &url), "at": a.v("at"), "ref": of,
            "url": web.then_some(&url), "file": (!web).then(|| format!("/tasks/files/{}", a.id())),
        }))
    })
}

/// The rest of a field an answer cut.
fn text(app: &App, f: &Asked) -> Result<Value> {
    let (of, field) = (asked(f, "of").unwrap_or(""), asked(f, "field").unwrap_or(""));
    let from: usize = asked(f, "from").unwrap_or("0").parse().map_err(|_| ApiError::new(400, "`from` is a number of characters."))?;
    let whole = whole(app, of, field)?;
    let (text, next) = page(&whole, from);
    Ok(json!({"text": text, "next": next}))
}

fn whole(app: &App, of: &str, field: &str) -> Result<String> {
    let pick = |r: &Row, fields: &[&str]| match fields.contains(&field) {
        true => Ok(r.st(field)),
        false => err(400, format!("{of} has no text named {field}.")),
    };
    if let Some(id) = of.strip_prefix("plan:") {
        return pick(&goal_plans::get(app, plan_id(id)?)?, &["words"]);
    }
    if of.starts_with("k_") {
        if !phone_needs::LONG.contains(&field) {
            return err(400, format!("{of} has no text named {field}."));
        }
        return match phone_needs::whole_text(app, of, field)? {
            Some(t) => Ok(t),
            None => err(404, "That was handled already."),
        };
    }
    match (of.get(..1).unwrap_or("").to_ascii_uppercase().as_str(), field) {
        ("T" | "H", "result") => Ok(Some(found_task(app, of)?).filter(|t| t.s("status") == Some("done")).map(|t| t.st("summary")).unwrap_or_default()),
        ("T" | "H", "detail" | "done_when") => {
            let t = found_task(app, of)?;
            let whole = t.st("detail");
            Ok(match t.s("status") == Some("planned") && !human::is(&t) {
                true if field == "detail" => split_done_when(&whole).0.to_string(),
                _ if field == "detail" => whole,
                planned => split_done_when(&whole).1.filter(|_| planned).unwrap_or("").to_string(),
            })
        }
        ("T" | "H", _) => pick(&found_task(app, of)?, &[]),
        ("G", "result") => {
            let g = live_goal(app, of)?;
            Ok(goal_result(&goal_row(app, &g)?, &board::goal_tasks(app, g.id())?).unwrap_or_default())
        }
        ("G", _) => pick(&live_goal(app, of)?, &["outcome"]),
        ("I", _) => pick(&ideas::get(app, of)?, &["detail"]),
        ("B", _) => pick(&found_issue(app, of)?, &["detail", "said", "how"]),
        ("R", _) => pick(&releases::get(app, of)?, &["notes"]),
        _ => err(400, "`of` names a task, goal, goal plan, needs item, idea, backlog item or release."),
    }
}

fn idea_list(app: &App, f: &Asked) -> Result<Value> {
    let state = match asked(f, "state") {
        None => "state NOT IN ('shelved', 'dropped')".to_string(),
        Some(s) if ideas::STATES.contains(&s) => format!("state = '{s}'"),
        Some(_) => return err(400, format!("`state` is one of {}.", ideas::STATES.join(", "))),
    };
    let asks = format!("(state IN ('{}') AND {} > 0) DESC, updated_at DESC, id DESC", ideas::OPEN.join("', '"), ideas::QUESTIONS);
    paged(named(of_project(app, &format!("SELECT * FROM ideas WHERE {state}"), &asks, f)?), f, |i| idea_row(app, i))
}

/// An `idea`, with its latest report.
fn idea(app: &App, i: &Row) -> Result<Value> {
    let mut row = idea_row(app, i)?;
    let show = ideas::show(app, i)?;
    let rounds = show["rounds"].as_array().cloned().unwrap_or_default();
    let report = rounds.into_iter().find(|r| !r["report"].is_null());
    add(&mut row, json!({"cut": [], "report": report, "error": show["dig_error"].as_str().map(no_commands), "attachments": phone_files::count(app, Of::Idea(i.id()))?}));
    cut(&mut row, "detail", i.s("detail").unwrap_or(""));
    Ok(row)
}

fn backlog(app: &App, f: &Asked) -> Result<Value> {
    let kind = match asked(f, "kind") {
        None => String::new(),
        Some(k @ ("bug" | "gap" | "follow" | "clean")) => format!("AND kind = '{k}'"),
        Some(_) => return err(400, "`kind` is bug, gap, follow or clean."),
    };
    let sql = format!("SELECT * FROM issues WHERE state = 'open' {kind}");
    paged(named(of_project(app, &sql, "created_at DESC, id DESC", f)?), f, |b| issue_row(app, b))
}

/// An `issue`.
fn issue(app: &App, b: &Row) -> Result<Value> {
    let mut row = issue_row(app, b)?;
    add(&mut row, json!({"state": b.v("state"), "cut": [], "attachments": phone_files::count(app, Of::Issue(b.id()))?}));
    for field in ["detail", "said", "how"] {
        maybe(&mut row, field, b.s(field));
    }
    Ok(row)
}

/// The project whose unreleased work is asked for.
fn unreleased(app: &App, f: &Asked) -> Result<String> {
    match asked(f, "project") {
        None => err(400, "Say which `project`."),
        Some(p) if releases::on(app, p) => Ok(p.to_string()),
        Some(p) => err(404, format!("{p} has no releases on this board.")),
    }
}

/// A `release`, or what the next one would hold.
fn release(app: &App, r: &str, f: &Asked) -> Result<Value> {
    if r.eq_ignore_ascii_case("unreleased") {
        let project = unreleased(app, f)?;
        return Ok(json!({
            "ref": "unreleased", "project": project, "name": "", "notes": null, "tasks": releases::unreleased_rows(app, &project)?.len(), "state": "unreleased",
            "cut_at": null, "failed_at": null, "failed_reason": null, "run_url": null, "page_url": null, "cut": [],
        }));
    }
    let rel = releases::get(app, r)?;
    let d = releases::dict(app, &rel)?;
    let state = match () {
        _ if !d["failed_at"].is_null() => "failed",
        _ if d["shipped"] == true => "out",
        _ if d["shipped"] == false || d["run_looking"] == true => "building",
        _ => "unknown",
    };
    let mut row = json!({"state": state, "cut": []});
    for k in ["ref", "project", "name", "tasks", "cut_at", "failed_at", "failed_reason", "run_url", "page_url"] {
        row[k] = d[k].clone();
    }
    maybe(&mut row, "notes", rel.s("notes"));
    Ok(row)
}

fn release_work(app: &App, r: &str, f: &Asked) -> Result<Value> {
    let rows = if r.eq_ignore_ascii_case("unreleased") {
        releases::unreleased_rows(app, &unreleased(app, f)?)?
    } else {
        let rel = releases::get(app, r)?;
        // A failed release's work went back to Unreleased; its page still says what it held.
        if rel.s("failed_at").is_some() { releases::held_rows(app, &rel)? } else { releases::task_rows(app, &rel)? }
    };
    paged(named(rows), f, |t| Ok(json!({"ref": human::task_ref(t), "title": t.v("title"), "goal": rf_opt("goal", t.i("goal_id")), "pr": t.v("pr_num")})))
}

//! Work described in words: the owner says what they want (from the phone), and a headless `claude -p`
//! plans it the way it plans an idea (`idea_plan`), reading the project's checkout and what the owner
//! attached. It's planned into a goal, into one task, or into whichever Claude finds fits (`make`). The
//! board makes the goal and its planned tasks and has the plan reviewed, or makes the one planned task.
//!
//! The owner chooses up front whether it runs as soon as it's planned. A goal then runs once the plan review
//! finds nothing; a task starts at once. When planning fails or the review finds a problem it doesn't run,
//! `run_dropped` says why, and an alert tells the owner.
//!
//! The same words can be planned as the other kind too (`plan_as`). Both plans stay until work on one
//! begins, and the other is then dropped (`settle_pairs`).
//!
//! A plan being written is a row here, so one the board lost (it stopped while Claude read) is failed and
//! can be retried. Reads and the runner's tick settle those (`settle`).

use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::idea_plan::{Make, Plan};
use crate::phone_files::{self, Of};
use crate::{board, dig, dispatch, fields, idea_plan, p, plan_review, planning, triage};

pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS goal_plans (
  id          INTEGER PRIMARY KEY AUTOINCREMENT,
  words       TEXT NOT NULL,
  project     TEXT NOT NULL,
  state       TEXT NOT NULL,              -- planning | failed | planned | dropped
  step        TEXT,                       -- what it's doing now, while it's being planned or checked
  error       TEXT,                       -- why planning failed
  goal_id     INTEGER,                    -- the goal, once planned
  run         INTEGER NOT NULL DEFAULT 0, -- the owner wants it run as soon as it's planned
  ran         INTEGER NOT NULL DEFAULT 0, -- and it was
  run_dropped TEXT,                       -- why it wasn't after all
  replaces    INTEGER,                    -- the dropped goal it plans again, whose check found problems
  created_at  TEXT NOT NULL,
  updated_at  TEXT NOT NULL
);
";

pub const ADDED: &[(&str, &str, &str)] = &[
    ("goal_plans", "replaces", "INTEGER"),
    // What the owner asked for: task, goal (none given), or auto for Claude to pick.
    ("goal_plans", "make", "TEXT"),
    // The task, once planned into one.
    ("goal_plans", "task_id", "INTEGER"),
    // The plan of the same words as the other kind that this one was made from.
    ("goal_plans", "other", "INTEGER"),
];

const WORDS_MAX: usize = 20_000;
const FROM: &str = "Planned from the owner's words";
const LOST: &str = "The Mac's board stopped while Claude was planning this.";

pub fn get(app: &App, id: i64) -> Result<Row> {
    settle(app)?;
    match app.db.q1("SELECT * FROM goal_plans WHERE id = ? AND state != 'dropped'", p![id])? {
        Some(r) => Ok(r),
        None => err(404, "That isn't being planned any more."),
    }
}

/// What the owner asked for it to be planned into.
pub fn into(plan: &Row) -> Make {
    Make::read(&plan.st("make"))
}

fn clean_words(body: &Value) -> Result<String> {
    let words = body_str(body, "words").trim().to_string();
    match words.chars().count() {
        0 => err(400, "Say what you want."),
        n if n > WORDS_MAX => err(400, format!("What you want is {WORDS_MAX} characters at most.")),
        _ => Ok(words),
    }
}

/// Starts planning `words` in `project`: `as` is what to make, `run` runs it once it's planned. `files`
/// are what `phone` sent with it, and `copy` are attachments to take from work it was planned as before.
pub fn start(app: &App, phone: &str, body: &Value) -> Result<Row> {
    let words = clean_words(body)?;
    let project = body_str(body, "project").trim().to_string();
    if !crate::projects::list_projects(app)?.iter().any(|p| p["name"] == project.as_str()) {
        return err(404, format!("There's no project {project}."));
    }
    let now = now_iso();
    let make = Make::read(&body_str(body, "as")).name();
    let row = fields!["words" => words, "project" => project.as_str(), "make" => make, "state" => "planning", "created_at" => now, "updated_at" => now];
    launch(app, &project, as_bool(body.get("run"), false), |a| {
        let id = a.db.insert("goal_plans", row)?;
        phone_files::copy_ids(a, &body["copy"], Of::Plan(id))?;
        phone_files::attach(a, phone, &body["files"], Of::Plan(id))?;
        Ok(id)
    })
}

/// Plans the same words as the other kind too, and keeps the first plan until work on one begins.
pub fn plan_as(app: &App, id: i64, kind: &str) -> Result<Row> {
    let project = get(app, id)?.st("project");
    launch(app, &project, false, |a| {
        let r = get(a, id)?;
        match stands(a, &r)? {
            Stands::Ready(made) if made.name() == kind => return err(409, format!("It's planned as a {kind} already.")),
            Stands::Ready(_) => {}
            Stands::Begun => return err(409, "Work on it has begun."),
            Stands::Planning => return err(409, "It isn't planned yet."),
            Stands::Gone => return err(404, "That isn't there any more."),
        }
        if other(a, &r)?.is_some() {
            return err(409, "It's planned both ways already.");
        }
        let now = now_iso();
        let new = a.db.insert("goal_plans", fields!["words" => r.st("words"), "project" => project.as_str(), "make" => kind, "other" => id, "state" => "planning", "created_at" => now, "updated_at" => now])?;
        phone_files::copy(a, Of::Plan(id), Of::Plan(new))?;
        Ok(new)
    })
}

/// How far a plan has come.
enum Stands {
    Planning,
    /// Planned into this, with no work on it yet.
    Ready(Make),
    Begun,
    Gone,
}

fn stands(app: &App, r: &Row) -> Result<Stands> {
    if let Some(id) = r.i("task_id") {
        return Ok(match board::find_task(app, Some(id))? {
            None => Stands::Gone,
            Some(t) if t.s("status") == Some("planned") => Stands::Ready(Make::Task),
            Some(_) => Stands::Begun,
        });
    }
    if let Some(id) = r.i("goal_id") {
        return Ok(match board::find_goal(app, Some(id))? {
            Some(g) if g.b("archived") && crate::phone_rows::goal_state(app, &g)? == "ready" => Stands::Gone,
            Some(g) if crate::phone_rows::goal_state(app, &g)? == "ready" => Stands::Ready(Make::Goal),
            Some(_) => Stands::Begun,
            None => Stands::Gone,
        });
    }
    Ok(if r.s("state") == Some("dropped") { Stands::Gone } else { Stands::Planning })
}

/// The plan of the same words as the other kind, while there is one.
pub fn other(app: &App, r: &Row) -> Result<Option<Row>> {
    for o in app.db.q("SELECT * FROM goal_plans WHERE (other = ? OR id = ?) AND state != 'dropped' ORDER BY id DESC", p![r.id(), r.i("other")])? {
        if !matches!(stands(app, &o)?, Stands::Gone) {
            return Ok(Some(o));
        }
    }
    Ok(None)
}

/// The plan that task or goal `of` was made from.
pub fn that_made(app: &App, of: Of) -> Result<Option<Row>> {
    match of {
        Of::Task(id) => app.db.q1("SELECT * FROM goal_plans WHERE task_id = ?", p![id]),
        Of::Goal(id) => app.db.q1("SELECT * FROM goal_plans WHERE goal_id = ?", p![id]),
        _ => Ok(None),
    }
}

/// Drops the plan nobody chose once work on the other of its pair has begun. When work on both has, both stay.
pub fn settle_pairs(app: &App) -> Result<()> {
    for r in app.db.q("SELECT * FROM goal_plans WHERE other IS NOT NULL AND state != 'dropped'", p![])? {
        let Some(first) = app.db.q1("SELECT * FROM goal_plans WHERE id = ?", p![r.i("other")])? else { continue };
        let loser = match (stands(app, &first)?, stands(app, &r)?) {
            (Stands::Begun, Stands::Planning | Stands::Ready(_)) => &r,
            (Stands::Planning | Stands::Ready(_), Stands::Begun) => &first,
            (Stands::Begun, Stands::Begun) => {
                app.db.update("goal_plans", &json!(r.id()), fields!["other" => null])?;
                continue;
            }
            _ => continue,
        };
        let gone = match (loser.i("task_id"), loser.i("goal_id")) {
            (Some(t), _) => crate::api::delete_task(app, t).map(|_| ()),
            (_, Some(g)) => drop_goal(app, g).map(|_| ()),
            _ => drop(app, loser.id()),
        };
        // One set to run later stays, as the owner asked for it.
        if let Err(e) = gone {
            app.info(format!("goal plans: plan {} stays beside the one that began: {}", loser.id(), e.message));
            app.db.update("goal_plans", &json!(r.id()), fields!["other" => null])?;
        }
    }
    Ok(())
}

/// Plans a failed one again, from new `words` when they're given.
pub fn retry(app: &App, id: i64, body: &Value) -> Result<Row> {
    let g = get(app, id)?;
    let words = if body.get("words").is_some_and(|w| !w.is_null()) { clean_words(body)? } else { g.st("words") };
    launch(app, &g.st("project"), as_bool(body.get("run"), false), |a| {
        let now = p![words, now_iso(), id];
        if a.db.changed("UPDATE goal_plans SET state = 'planning', words = ?, error = NULL, run_dropped = NULL, updated_at = ? WHERE id = ? AND state = 'failed'", now)? == 0 {
            return err(409, "Only a plan that failed can be tried again.");
        }
        dispatch::clear_alert_key(a, &alert_key(id))?;
        Ok(id)
    })
}

/// Drops a goal whose plan check found problems, and plans it again from the same words without them.
pub fn replan(app: &App, goal: i64) -> Result<Row> {
    let project = untouched(app, goal)?.st("project");
    launch(app, &project, false, |a| {
        let from = drop_goal(a, goal)?;
        if problems(a, goal)?.is_empty() {
            return err(409, "Its plan check found nothing to put right.");
        }
        let now = now_iso();
        let old = that_made(a, Of::Goal(goal))?;
        let pair = old.as_ref().and_then(|o| o.i("other"));
        let id = a.db.insert("goal_plans", fields!["words" => body_str(&from, "words"), "project" => project.as_str(), "state" => "planning", "replaces" => goal, "other" => pair, "created_at" => now, "updated_at" => now])?;
        if let Some(o) = old {
            a.db.x("UPDATE goal_plans SET other = ? WHERE other = ?", p![id, o.id()])?;
            a.db.update("goal_plans", &json!(o.id()), fields!["other" => null])?;
        }
        phone_files::copy(a, Of::Goal(goal), Of::Plan(id))?;
        Ok(id)
    })
}

/// What the check of a goal's plan found.
fn problems(app: &App, goal: i64) -> Result<Vec<Value>> {
    let card = plan_review::card(app, goal)?;
    Ok(card["findings"].as_array().filter(|_| card["state"] == "done").cloned().unwrap_or_default())
}

/// Stops planning it, and takes it off the list. One that's planned already stays.
pub fn drop(app: &App, id: i64) -> Result<()> {
    let r = get(app, id)?;
    let gone = app.db.changed("UPDATE goal_plans SET state = 'dropped', step = NULL, updated_at = ? WHERE id = ? AND state IN ('planning', 'failed')", p![now_iso(), id])?;
    if gone == 0 {
        return err(409, format!("It's a {} already.", if r.i("task_id").is_some() { "task" } else { "goal" }));
    }
    app.shared.lock().goal_planning.remove(&id);
    dispatch::clear_alert_key(app, &alert_key(id))
}

/// Turns down a goal nobody has run: it's archived, and the idea it came from is open again. Answers with
/// the words it was planned from and its project, to plan it again with others.
pub fn drop_goal(app: &App, goal: i64) -> Result<Value> {
    app.db.tx(|| {
        let g = untouched(app, goal)?;
        if g.b("archived") {
            return err(404, "That goal isn't there any more.");
        }
        if g.s("start_at").is_some_and(|at| !at.is_empty()) {
            return err(409, "It's set to run later. Take that back first.");
        }
        let plan = app.db.q1("SELECT * FROM goal_plans WHERE goal_id = ?", p![goal])?;
        let idea = app.db.q1("SELECT * FROM ideas WHERE goal_id = ? AND state = 'planned'", p![goal])?;
        let words = match (&plan, &idea) {
            (Some(p), _) => p.st("words"),
            (_, Some(i)) => both(&i.st("title"), &i.st("detail")),
            _ => both(&g.st("name"), &g.st("outcome")),
        };
        board::update_goal(app, goal, fields!["archived" => 1, "updated_at" => now_iso()])?;
        if let Some(p) = plan {
            dispatch::clear_alert_key(app, &alert_key(p.id()))?;
        }
        if let Some(i) = idea {
            crate::ideas::goal_dropped(app, &i, goal)?;
        }
        Ok(json!({"words": words, "project": g.st("project")}))
    })
}

/// Takes `drop_goal` back.
pub fn restore_goal(app: &App, goal: i64) -> Result<()> {
    app.db.tx(|| {
        if !untouched(app, goal)?.b("archived") {
            return err(409, "It's there already.");
        }
        board::update_goal(app, goal, fields!["archived" => 0, "updated_at" => now_iso()])?;
        crate::ideas::goal_restored(app, goal)
    })
}

/// The goal, unless work on it has begun.
fn untouched(app: &App, goal: i64) -> Result<Row> {
    let Some(g) = board::find_goal(app, Some(goal))? else {
        return err(404, "That goal isn't there any more.");
    };
    if crate::phone_rows::goal_state(app, &g)? != "ready" {
        return err(409, "Work on it has begun.");
    }
    Ok(g)
}

fn both(title: &str, detail: &str) -> String {
    format!("{}\n\n{}", title.trim(), detail.trim()).trim().chars().take(WORDS_MAX).collect()
}

const ALERT: &str = "goal-plan:";

fn alert_key(id: i64) -> String {
    format!("{ALERT}{id}")
}

/// The plan an alert with this key is about, whatever became of it.
pub fn of_alert(app: &App, key: &str) -> Result<Option<Row>> {
    let Some(id) = key.strip_prefix(ALERT).and_then(|id| id.parse::<i64>().ok()) else { return Ok(None) };
    app.db.q1("SELECT * FROM goal_plans WHERE id = ?", p![id])
}

/// Keeps the row with `save`, which gives its id, and has Claude plan it.
fn launch(app: &App, project: &str, run: bool, save: impl FnOnce(&App) -> Result<i64>) -> Result<Row> {
    if crate::proc::which(&app.cfg.claude).is_none() {
        return err(501, crate::phone_net::here("Claude isn't installed on this Mac."));
    }
    let Some(repo) = dig::checkout(app, project)? else {
        return err(409, format!("{project} has no checkout on {} to plan from.", crate::phone_net::HERE));
    };
    let id = app.db.tx(|| {
        let id = save(app)?;
        app.db.update("goal_plans", &json!(id), fields!["run" => run as i64, "step" => "Waiting for Claude"])?;
        // Before the row can be read, or `settle` would take it for one the board lost.
        app.shared.lock().goal_planning.insert(id);
        Ok(id)
    })?;
    let (row, files) = (get(app, id)?, phone_files::paths(app, Of::Plan(id))?);
    let shown = row.clone();
    let project = project.to_string();
    app.queue_slow(Box::new(move |a: &App| {
        a.db.settle();
        let stopped = || !a.shared.lock().goal_planning.contains(&id);
        let (models, into) = (a.cfg.models.enabled, into(&row));
        let reading = match files.is_empty() {
            true => format!("Reading {project}'s code"),
            false => format!("Reading {} and {project}'s code", phone_files::counted(&files)),
        };
        let answer = step(a, id, &reading)
            .and_then(|_| prompt(a, &project, &row, &repo, &files))
            .map_err(|e| e.message)
            .and_then(|prompt| triage::ask_in_until(a, prompt, into.schema(models), Some(&repo), &phone_files::folders(&files), &[], idea_plan::TIMEOUT_SECS, &stopped))
            .and_then(|v| into.checked(&v, models));
        if let Err(e) = finish(a, id, answer) {
            a.info(format!("goal plans: recording plan {id} failed: {}", e.message));
        }
        a.shared.lock().goal_planning.remove(&id);
    }));
    Ok(shown)
}

fn step(app: &App, id: i64, what: &str) -> Result<()> {
    app.db.x("UPDATE goal_plans SET step = ?, updated_at = ? WHERE id = ? AND state = 'planning'", p![what, now_iso(), id]).map(|_| ())
}

fn prompt(app: &App, project: &str, plan: &Row, repo: &std::path::Path, files: &[std::path::PathBuf]) -> Result<String> {
    let (owner, words) = (&app.cfg.owner, plan.st("words"));
    let mut parts = vec![
        idea_plan::brief(app, repo, &format!("{owner} described something to build in {project}."), into(plan)),
        format!("In {owner}'s words:\n{words}"),
    ];
    parts.extend(phone_files::told(owner, files));
    if let Some(goal) = plan.i("replaces") {
        parts.push(earlier(app, goal)?);
    }
    parts.push(planning::block(app, Some(project), &words));
    Ok(parts.join("\n\n"))
}

/// The plan of a goal that's planned again, and what its check found.
fn earlier(app: &App, goal: i64) -> Result<String> {
    let line = |title: &str, detail: &str| format!("- {}: {}", one_line(title, 300), clip(&one_line(detail, 4_000), 1_500));
    let tasks: Vec<String> = board::goal_tasks(app, goal)?.iter().map(|t| line(&t.st("title"), &t.st("detail"))).collect();
    let found: Vec<String> = problems(app, goal)?.iter().map(|f| line(&body_str(f, "short"), &body_str(f, "detail"))).collect();
    Ok(format!(
        "It was planned before, and a check of that plan found problems. Plan it again without them, and keep what was right.\n\nThe tasks of that plan:\n{}\n\nThe problems:\n{}",
        tasks.join("\n"),
        found.join("\n")
    ))
}

/// Makes Claude's plan, or keeps why there's none. Nothing when the owner dropped it meanwhile.
fn finish(app: &App, id: i64, answer: std::result::Result<Plan, String>) -> Result<()> {
    let made = answer.map_err(|e| ApiError::new(500, e)).and_then(|plan| {
        app.db.tx(|| {
            let Some(r) = app.db.q1("SELECT * FROM goal_plans WHERE id = ? AND state = 'planning'", p![id])? else { return Ok(None) };
            let plan = match plan {
                Plan::Goal(plan) => plan,
                Plan::Task(plan) => {
                    let task = idea_plan::make_task(app, &r.st("project"), &plan, FROM)?;
                    phone_files::copy(app, Of::Plan(id), Of::Task(task))?;
                    app.db.update("goal_plans", &json!(id), fields!["state" => "planned", "task_id" => task, "step" => null, "updated_at" => now_iso()])?;
                    dispatch::clear_alert_key(app, &alert_key(id))?;
                    return Ok(Some(()));
                }
            };
            let gid = idea_plan::make_goal(app, &r.st("project"), &plan, FROM)?;
            phone_files::copy(app, Of::Plan(id), Of::Goal(gid))?;
            let note = format!("Planned from {}'s words: {}", app.cfg.owner, clip(&r.st("words"), 4_000));
            board::add_goal_note(app, gid, "decision", &note, Some(idea_plan::WHO), true, None)?;
            if let Some(old) = r.i("replaces") {
                crate::ideas::goal_replaced(app, old, gid)?;
            }
            let step = if r.i0("run") != 0 { json!("Checking the plan") } else { Value::Null };
            app.db.update("goal_plans", &json!(id), fields!["state" => "planned", "goal_id" => gid, "step" => step, "updated_at" => now_iso()])?;
            // In the same commit, so the goal is never seen planned with no review of it.
            plan_review::queue(app, gid, "it was planned from the owner's words", "goal_plan", None);
            dispatch::clear_alert_key(app, &alert_key(id))?;
            Ok(Some(()))
        })
    });
    match made {
        Ok(None) => Ok(()),
        Ok(Some(_)) => run_reviewed(app),
        Err(e) => failed(app, id, &one_line(&e.message, 1_000)),
    }
}

fn failed(app: &App, id: i64, why: &str) -> Result<()> {
    app.info(format!("goal plans: plan {id} failed: {why}"));
    let r = app.db.tx(|| {
        let r = app.db.q1("SELECT * FROM goal_plans WHERE id = ? AND state = 'planning'", p![id])?;
        if let Some(r) = &r {
            let dropped = (r.i0("run") != 0).then_some("Planning failed.");
            let now = now_iso();
            app.db.update("goal_plans", &json!(id), fields!["state" => "failed", "error" => why, "step" => null, "run" => 0, "run_dropped" => dropped, "updated_at" => now])?;
        }
        Ok(r)
    })?;
    let Some(r) = r else { return Ok(()) };
    let what = match into(&r) {
        Make::Task => "The task you described",
        Make::Goal => "The goal you described",
        Make::Auto => "What you described",
    };
    let text = format!("{what} couldn't be planned: “{}”. {why}", clip(&one_line(&r.st("words"), 200), 80));
    dispatch::add_alert_keyed(app, &text, None, None, &alert_key(id))
}

/// Fails the plans the board lost: being planned, with nothing planning them.
pub fn settle(app: &App) -> Result<()> {
    // Read the set after the rows: a plan joins it before its row can be read.
    for r in app.db.q("SELECT id FROM goal_plans WHERE state = 'planning'", p![])? {
        if !app.shared.lock().goal_planning.contains(&r.id()) {
            failed(app, r.id(), LOST)?;
        }
    }
    Ok(())
}

/// The runner's turn: settles lost plans and pairs, and runs what may run.
pub fn tick(app: &App) -> Result<()> {
    settle(app)?;
    run_reviewed(app)?;
    settle_pairs(app)?;
    // Nothing is wrong any more with a task that didn't start by itself, once it has started.
    for r in app.db.q(
        "SELECT id FROM goal_plans WHERE state = 'planned' AND run_dropped IS NOT NULL AND task_id IS NOT NULL \
         AND task_id NOT IN (SELECT id FROM tasks WHERE status = 'planned')",
        p![],
    )? {
        app.db.update("goal_plans", &json!(r.id()), fields!["run_dropped" => null])?;
        dispatch::clear_alert_key(app, &alert_key(r.id()))?;
    }
    Ok(())
}

/// Starts each task that was to run once planned, and runs each goal that was to run once planned and whose plan review found nothing, and drops the run of
/// one it found something in or couldn't check. A review still going is left for later.
pub fn run_reviewed(app: &App) -> Result<()> {
    for r in app.db.q("SELECT * FROM goal_plans WHERE state = 'planned' AND run = 1 AND ran = 0", p![])? {
        let gid = r.i0("goal_id");
        let didnt = |why: &str, task: Option<i64>, goal: Option<i64>, name: &str| {
            app.db.update("goal_plans", &json!(r.id()), fields!["run" => 0, "ran" => 0, "step" => null, "run_dropped" => why, "updated_at" => now_iso()])?;
            let me = task.map(|t| rf("task", t)).or(goal.map(|g| rf("goal", g))).unwrap_or_default();
            let text = format!("{me} “{}” is planned but didn't run. {why}", clip(name, 80));
            dispatch::add_alert_keyed(app, &text, task, goal, &alert_key(r.id()))
        };
        let over = |ran: bool| {
            let now = p![ran as i64, ran as i64, now_iso(), r.id()];
            app.db.changed("UPDATE goal_plans SET ran = ?, run = ?, step = NULL, updated_at = ? WHERE id = ? AND run = 1 AND ran = 0", now).map(|n| n > 0)
        };
        if let Some(id) = r.i("task_id") {
            let planned = board::find_task(app, Some(id))?.filter(|t| t.s("status") == Some("planned"));
            if let (true, Some(t)) = (over(planned.is_some())?, planned) {
                if let Err(e) = crate::api::start_once_planned(app, id) {
                    didnt(&e.message, Some(id), None, &t.st("title"))?;
                }
            }
            continue;
        }
        let g = board::find_goal(app, Some(gid))?.filter(|g| g.i0("archived") == 0);
        let Some(g) = g else {
            over(false)?;
            continue;
        };
        if g.s("ran_at").is_some_and(|at| !at.is_empty()) {
            over(true)?;
            continue;
        }
        if app.shared.lock().plan_reviewing.contains(&gid) {
            continue;
        }
        let no = match verdict(&plan_review::card(app, gid)?, app.cfg.planning.review) {
            None => continue,
            Some(Err(why)) => Some(why),
            // Taken first: a tick on another thread must not run it too.
            Some(Ok(())) if over(true)? => crate::api::run_goal_once_planned(app, gid).err().map(|e| e.message),
            Some(Ok(())) => continue,
        };
        let Some(why) = no else { continue };
        didnt(&why, None, Some(gid), &g.st("name"))?;
    }
    Ok(())
}

/// Whether a goal with this review may run, or why not. None while the review isn't over. With plan
/// reviews turned off (`reviews`), there's nothing to wait for.
fn verdict(card: &Value, reviews: bool) -> Option<std::result::Result<(), String>> {
    match card["state"].as_str() {
        Some("running") => None,
        Some("done") => Some(match card["findings"].as_array().map_or(&[][..], |f| f) {
            [] => Ok(()),
            [f] => Err(format!("The plan check found a problem: {}", sentence(f))),
            [f, rest @ ..] => Err(format!("The plan check found {} problems. The first: {}", rest.len() + 1, sentence(f))),
        }),
        _ if !reviews => Some(Ok(())),
        _ => Some(Err("The plan couldn't be checked, so it waits for you.".into())),
    }
}

fn sentence(finding: &Value) -> String {
    let s = finding["short"].as_str().unwrap_or("").trim().trim_end_matches('.');
    format!("{s}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_goal_runs_only_when_its_review_found_nothing() {
        let found = |f: Value| verdict(&json!({"state": "done", "findings": f}), true);
        assert_eq!(found(json!([])), Some(Ok(())));
        assert_eq!(found(json!([{"short": "two tasks change the same file at once"}])),
                   Some(Err("The plan check found a problem: two tasks change the same file at once.".into())));
        assert!(found(json!([{"short": "a"}, {"short": "b."}])).unwrap().unwrap_err().ends_with("2 problems. The first: a."));
        assert_eq!(verdict(&json!({"state": "running"}), true), None);
        for state in [json!({"state": "failed"}), json!({"state": "skipped"}), Value::Null] {
            assert!(verdict(&state, true).unwrap().is_err(), "a plan nobody checked doesn't run");
            assert_eq!(verdict(&state, false), Some(Ok(())), "unless the owner turned the check off");
        }
    }
}

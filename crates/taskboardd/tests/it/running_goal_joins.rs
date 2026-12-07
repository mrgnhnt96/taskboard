//! A task that joins a running goal (`tb propose`, `tb task new --goal`, `tb backlog task`,
//! `tb task set --goal`) comes in queued so the run picks it up; planned only when asked, or
//! when the goal isn't running.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::Row;
use taskboardd::util::RowExt;
use taskboardd::{board, fields, midna, p, reports, waitsfor};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config::for_tests(dir.path());
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let term = |id: &str, name: &str| json!({"id": id, "name": name, "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "idle"}});
    midna::sync(&app, &[term("s1", "Planner"), term("s2", "Session status check")], &[]).unwrap();
    Board { app, dir }
}

fn ids(r: &Value) -> Vec<i64> {
    r["created"].as_array().unwrap().iter().map(|x| x.as_str().unwrap()[1..].parse().unwrap()).collect()
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    fn report(&self, event: &str, extra: Value) -> Value {
        self.report_in("s1", event, extra).unwrap_or_else(|(_, m)| panic!("{event}: {m}"))
    }
    /// A report from terminal `sid`, or the board's refusal.
    fn report_in(&self, sid: &str, event: &str, extra: Value) -> Result<Value, (u16, String)> {
        let mut body = json!({"event": event, "session": sid});
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        reports::handle(&self.app, body, false).map_err(|e| (e.status, e.message))
    }
    /// A goal with tasks in waves 1 and 2, made in terminal s1, run or not.
    fn goal(&self, name: &str, run: bool) -> (i64, Vec<i64>) {
        let _ = &self.dir;
        let r = self.report("tb.goal", json!({"name": name, "project": "webapp", "est": "2h", "tasks": ["One::do it::1::est=1h", "Two::do it too::2::est=1h"]}));
        let g: i64 = r["goal"].as_str().unwrap()[1..].parse().unwrap();
        if run {
            api::dispatch(&self.app, "POST", &format!("goals/G{g}/run"), &[(api::FROM.to_string(), "app".to_string())].into_iter().collect::<Query>(), &json!({})).unwrap();
        }
        (g, ids(&r))
    }
    fn task(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    fn status(&self, id: i64) -> String {
        self.task(id).st("status")
    }
}

#[test]
fn proposed_tasks_join_a_running_goal_queued_and_wait_for_their_wave() {
    let b = new_board();
    let (g, t) = b.goal("Login", true);
    let r = b.report("tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Late::found later::2::est=1h"]}));
    assert_eq!(r["status"], "queued");
    assert_eq!(r["why"], format!("queued: G{g} is running"));
    let late = ids(&r)[0];
    assert_eq!(b.status(late), "queued");
    assert_eq!(b.task(late).st("pickup"), b.task(t[0]).st("pickup"), "picked up the way the run's own tasks are");
    assert!(waitsfor::waiting_line(&b.app, &b.task(late)).unwrap().as_str().unwrap().starts_with("Waits for wave 1 to start "), "queued, it still waits for its wave");

    let r = b.report("tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Later::next run::est=1h"], "planned": true}));
    assert_eq!(r["why"], "planned (asked)");
    assert_eq!(b.status(ids(&r)[0]), "planned");
}

#[test]
fn a_goal_that_isnt_running_still_gets_planned_tasks() {
    let b = new_board();
    let (g, _) = b.goal("Login", false);
    let r = b.report("tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Late::found later::est=1h"]}));
    assert_eq!(r["why"], format!("planned: G{g} isn't running"));
    assert_eq!(b.status(ids(&r)[0]), "planned");

    // A run that finished is no longer running.
    let (g2, t2) = b.goal("Done", true);
    for id in t2 {
        board::update_task(&b.app, id, fields!["status" => "done"]).unwrap();
    }
    assert_eq!(b.app.db.q1("SELECT * FROM goals WHERE id = ?", p![g2]).unwrap().unwrap().s("ran_at"), None, "finishing clears the run");
    let r = b.report("tb.new_task", json!({"est": "1h", "goal": format!("G{g2}"), "title": "Afterthought"}));
    assert_eq!(r["status"], "planned");

    // Starting that one task later doesn't make the finished run running again.
    board::update_task(&b.app, ids(&r)[0], fields!["status" => "working"]).unwrap();
    let r = b.report("tb.propose", json!({"goal": format!("G{g2}"), "tasks": ["Another::found later::est=1h"]}));
    assert_eq!(r["why"], format!("planned: G{g2} isn't running"));
}

#[test]
fn a_new_task_in_a_running_goal_is_queued_unless_asked_planned() {
    let b = new_board();
    let (g, _) = b.goal("Login", true);
    let r = b.report("tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Fix the form"}));
    assert_eq!(r["status"], "queued");
    assert_eq!(r["why"], format!("queued: G{g} is running"));
    assert_eq!(b.status(ids(&r)[0]), "queued");

    let r = b.report("tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Polish", "planned": true}));
    assert_eq!(r["status"], "planned");
    assert_eq!(r["why"], "planned (asked)");
}

#[test]
fn a_backlog_issue_made_a_task_in_a_running_goal_is_queued() {
    let b = new_board();
    let (g, _) = b.goal("Login", true);
    let issue = |title: &str| b.post("/backlog", json!({"title": title, "goal_id": format!("G{g}"), "kind": "bug"}))["id"].as_i64().unwrap();

    let r = b.post(&format!("backlog/B{}/promote", issue("Crash on save")), json!({"where": "goal"}));
    assert_eq!(r["why"], format!("queued: G{g} is running"));
    let t: i64 = r["task"]["id"].as_i64().unwrap();
    assert_eq!(b.status(t), "queued");

    let r = b.post(&format!("backlog/B{}/promote", issue("Slow list")), json!({"where": "goal", "planned": true}));
    let t: i64 = r["task"]["id"].as_i64().unwrap();
    assert_eq!(b.status(t), "planned");
}

#[test]
fn make_it_a_task_on_a_goal_that_isnt_running_joins_its_plan() {
    let b = new_board();
    let (idle, _) = b.goal("Later", false);
    let (run, _) = b.goal("Login", true);
    let issue = |title: &str, g: i64| b.post("/backlog", json!({"title": title, "goal_id": format!("G{g}"), "kind": "bug", "misses_goal": true}))["id"].as_i64().unwrap();

    let i = issue("Crash on save", idle);
    let r = b.post(&format!("backlog/B{i}/promote"), json!({"where": "board"}));
    assert_eq!(r["why"], format!("planned: G{idle} isn't running"));
    let t = r["task"]["id"].as_i64().unwrap();
    assert_eq!(b.status(t), "planned");
    assert_eq!(b.task(t).i("goal_id"), Some(idle));

    let r = b.post(&format!("backlog/B{}/promote", issue("Slow list", run)), json!({"where": "board"}));
    assert_eq!(r["why"], format!("queued: G{run} is running"));
    assert_eq!(b.status(r["task"]["id"].as_i64().unwrap()), "queued");
}

#[test]
fn moving_a_task_into_a_running_goal_queues_it() {
    let b = new_board();
    let (g, _) = b.goal("Login", true);
    let (idle, t) = b.goal("Later", false);
    let d = b.post(&format!("tasks/T{}", t[0]), json!({"goal_id": format!("G{g}")}));
    assert_eq!(d["why"], format!("queued: G{g} is running"));
    assert_eq!(b.status(t[0]), "queued");
    assert_eq!(b.task(t[0]).st("pickup"), b.task(t[1]).st("pickup"));

    let d = b.post(&format!("tasks/T{}", t[1]), json!({"goal_id": format!("G{g}"), "status": "planned"}));
    assert_eq!(d["why"], "planned (asked)");
    assert_eq!(b.status(t[1]), "planned");

    // Back into a goal that isn't running: planned again.
    let d = b.post(&format!("tasks/T{}", t[0]), json!({"goal_id": format!("G{idle}")}));
    assert_eq!(d["why"], format!("planned: G{idle} isn't running"));
    assert_eq!(b.status(t[0]), "planned");
}

#[test]
fn one_task_started_on_its_own_doesnt_make_the_goal_running() {
    let b = new_board();
    let (g, t) = b.goal("Login", false);
    board::update_task(&b.app, t[0], fields!["status" => "working"]).unwrap();
    let r = b.report("tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Late::found later::est=1h"]}));
    assert_eq!(r["why"], format!("planned: G{g} isn't running"), "the goal was never run");
    assert_eq!(b.status(ids(&r)[0]), "planned");

    // Queuing every task by hand isn't a Run either.
    for id in &t {
        board::update_task(&b.app, *id, fields!["status" => "queued"]).unwrap();
    }
    let r = b.report("tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Afterthought"}));
    assert_eq!(r["status"], "planned");
}

#[test]
fn a_task_kept_planned_doesnt_stop_the_run_taking_new_tasks() {
    let b = new_board();
    let (g, t) = b.goal("Login", true);
    let r = b.report("tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Later::next run::est=1h"], "planned": true}));
    assert_eq!(b.status(ids(&r)[0]), "planned");
    board::update_task(&b.app, t[1], fields!["status" => "planned"]).unwrap();

    let r = b.report("tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Fix::found now::est=1h"]}));
    assert_eq!(r["why"], format!("queued: G{g} is running"));
    assert_eq!(b.status(ids(&r)[0]), "queued");
}

#[test]
fn a_task_waiting_for_a_start_moved_into_a_running_goal_is_picked_up_by_the_run() {
    let b = new_board();
    let (g, _) = b.goal("Login", true);
    let lone = |title: &str| ids(&b.report("tb.new_task", json!({"est": "1h", "title": title, "project": "webapp"})))[0];

    let t = lone("Loose end");
    assert_eq!((b.status(t), b.task(t).st("pickup")), ("queued".to_string(), "manual".to_string()));
    b.post(&format!("tasks/T{t}"), json!({"goal_id": format!("G{g}")}));
    assert_eq!((b.status(t), b.task(t).st("pickup")), ("queued".to_string(), "queue".to_string()));

    let t = lone("Hands on");
    b.post(&format!("tasks/T{t}"), json!({"goal_id": format!("G{g}"), "pickup": "manual"}));
    assert_eq!(b.task(t).st("pickup"), "manual", "a pickup asked for with the move is kept");
}

#[test]
fn a_running_goal_starts_a_task_that_waited_for_start() {
    let b = new_board();
    let (_, t) = b.goal("Login", true);
    // It waited for Start before it joined, and kept that.
    board::update_task(&b.app, t[0], fields!["pickup" => "manual"]).unwrap();
    let why = waitsfor::waiting_line(&b.app, &b.task(t[0])).unwrap();
    assert!(!why.as_str().unwrap_or("").contains("press Start"), "{why}");
    assert!(taskboardd::runner::start_queued(&b.app).unwrap().contains(&t[0]), "the run starts it, no Start or Pause and Play");

    let (_, kept) = b.goal("Signup", false);
    board::update_task(&b.app, kept[0], fields!["status" => "queued", "pickup" => "manual"]).unwrap();
    assert_eq!(waitsfor::waiting_line(&b.app, &b.task(kept[0])).unwrap(), "Waits for you to press Start", "its goal wasn't run");
}

impl Board {
    /// Midna's event that trigger `name` opened terminal `sid` (a status check, a backlog sweep).
    fn opened_by_trigger(&self, sid: &str, name: &str) {
        let e = json!({"seq": 1, "at": "2026-12-07T17:00:00Z", "kind": "session.opened", "session_id": sid,
                       "actor": {"kind": "trigger", "name": name, "trigger": "t_417ac5"}});
        midna::closed_events(&self.app, &[e]).unwrap();
    }
    fn prompt_in(&self, sid: &str, text: &str) {
        self.report_in(sid, "hook.prompt", json!({"prompt": text})).unwrap();
    }
    fn tasks_in(&self, g: i64) -> usize {
        self.app.db.q("SELECT id FROM tasks WHERE goal_id = ?", p![g]).unwrap().len()
    }
    fn log_of(&self, id: i64) -> Vec<String> {
        self.app.db.q("SELECT text FROM events WHERE task_id = ? ORDER BY id", p![id]).unwrap().iter().map(|r| r.st("text")).collect()
    }
}

#[test]
fn a_job_terminal_cant_add_unrelated_work_to_a_running_goal() {
    let b = new_board();
    let (g, _) = b.goal("Login", true);
    b.opened_by_trigger("s2", "Claude cron: backlog sweep");
    // The trigger's prompt names the goal, but no one typed it.
    b.prompt_in("s2", &format!("Sweep the backlog: group items into a task in G{g}"));
    let before = b.tasks_in(g);

    let (code, why) = b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Unrelated fix"})).unwrap_err();
    assert_eq!(code, 409);
    assert!(why.starts_with(&format!("G{g} is running, so only its own work joins it now: nothing was added.")), "{why}");
    assert!(why.contains("tb goal new") && why.contains("--follow-up T<n>"), "says where the work goes instead: {why}");
    let (code, _) = b.report_in("s2", "tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Unrelated::fix::est=1h"]})).unwrap_err();
    assert_eq!(code, 409);
    let (code, _) = b.report_in("s2", "tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Unrelated::fix::est=1h"], "planned": true})).unwrap_err();
    assert_eq!(code, 409, "planned for its next run is still the running goal");
    assert_eq!(b.tasks_in(g), before, "nothing joined");

    // A goal of its own takes the work, and the job may keep filling the goal it made.
    let r = b.report_in("s2", "tb.goal", json!({"name": "Backlog fixes", "project": "webapp", "est": "2h", "tasks": ["Unrelated::fix::est=1h"]})).unwrap();
    let own = r["goal"].as_str().unwrap().to_string();
    api::dispatch(&b.app, "POST", &format!("goals/{own}/run"), &[(api::FROM.to_string(), "app".to_string())].into_iter().collect::<Query>(), &json!({})).unwrap();
    let r = b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": own, "title": "Another fix"})).unwrap();
    assert_eq!(r["status"], "queued");
}

#[test]
fn a_goal_that_isnt_running_still_takes_a_jobs_tasks() {
    let b = new_board();
    let (g, _) = b.goal("Later", false);
    b.opened_by_trigger("s2", "Claude cron: backlog sweep");
    let r = b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Fix it"})).unwrap();
    assert_eq!(r["status"], "planned");
}

#[test]
fn an_owners_terminal_adds_to_a_running_goal_only_when_they_name_it() {
    let b = new_board();
    let (g, _) = b.goal("Login", true);
    b.prompt_in("s2", "is there going to be a task that does a full e2e?");
    let add = || b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Full e2e run"}));
    assert_eq!(add().unwrap_err().0, 409, "the agent picked the running goal on its own");

    b.prompt_in("s2", &format!("add a task for the e2e to G{g}0"));
    assert_eq!(add().unwrap_err().0, 409, "another goal's ref isn't this one");

    b.prompt_in("s2", &format!("yes, put the e2e in g{g}"));
    let r = add().unwrap();
    assert_eq!(r["status"], "queued");
}

#[test]
fn a_running_goals_own_task_terminal_adds_its_follow_ups() {
    let b = new_board();
    let (g, t) = b.goal("Login", true);
    board::update_task(&b.app, t[0], fields!["status" => "working", "session_id" => "s2"]).unwrap();
    let r = b.report_in("s2", "tb.propose", json!({"goal": format!("G{g}"), "tasks": ["Rest of the form::found while fixing it::est=1h"]})).unwrap();
    assert_eq!(r["status"], "queued");

    // Still its own work once that task is handed in.
    board::update_task(&b.app, t[0], fields!["status" => "done", "finished_at" => "2026-12-07T18:00:00Z"]).unwrap();
    assert!(b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Its review fix"})).is_ok());

    // A task of another goal isn't.
    let (other, _) = b.goal("Signup", true);
    assert_eq!(b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{other}"), "title": "Not mine"})).unwrap_err().0, 409);
}

#[test]
fn a_named_follow_up_of_a_goals_task_joins_it_from_any_terminal() {
    let b = new_board();
    let (g, t) = b.goal("Login", true);
    let (other, o) = b.goal("Signup", true);
    b.opened_by_trigger("s2", "Claude cron: status check");

    let r = b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Retry the login fix", "follow_up": format!("T{}", t[0])})).unwrap();
    assert_eq!(r["status"], "queued");
    let id = ids(&r)[0];
    assert!(b.log_of(id).iter().any(|l| l == &format!("Added by Session status check as a follow-up of T{} and queued: G{g} is running", t[0])), "{:?}", b.log_of(id));

    let r = b.report_in("s2", "tb.propose", json!({"goal": format!("G{g}"), "tasks": ["More::of it::est=1h"], "follow_up": format!("T{}", t[1])})).unwrap();
    assert_eq!(r["status"], "queued");

    let (code, why) = b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Sneak in", "follow_up": format!("T{}", o[0])})).unwrap_err();
    assert_eq!(code, 400);
    assert_eq!(why, format!("T{} isn't in G{g}: --follow-up names the task of G{g} whose work this follows up.", o[0]));
    assert_eq!(b.tasks_in(other), 2);
}

#[test]
fn the_terminal_that_ran_a_goal_adds_to_it() {
    let b = new_board();
    let (g, _) = b.goal("Login", true);
    let add = || b.report_in("s2", "tb.new_task", json!({"est": "1h", "goal": format!("G{g}"), "title": "Full e2e run"}));
    assert_eq!(add().unwrap_err().0, 409);
    taskboardd::startword::note_ran_goal(&b.app, "s2", g).unwrap();
    assert_eq!(add().unwrap()["status"], "queued");
}

impl Board {
    /// An API call from terminal `sid` (what `tb` sends as `by_session`), or the board's refusal.
    fn post_in(&self, sid: &str, path: &str, mut body: Value) -> Result<Value, (u16, String)> {
        body["by_session"] = json!(sid);
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| (e.status, e.message))
    }
    /// A backlog item in goal `g`, found by task `by` when given.
    fn item_in(&self, g: i64, title: &str, by: Option<i64>) -> i64 {
        let mut body = json!({"title": title, "goal_id": format!("G{g}"), "kind": "bug"});
        if let Some(t) = by {
            body["task"] = json!(format!("T{t}"));
        }
        self.post("/backlog", body)["id"].as_i64().unwrap()
    }
}

#[test]
fn a_job_terminal_cant_make_an_unrelated_backlog_item_a_task_in_a_running_goal() {
    let b = new_board();
    let (g, t) = b.goal("Login", true);
    b.opened_by_trigger("s2", "Claude cron: backlog sweep");
    let before = b.tasks_in(g);

    let stray = b.item_in(g, "Unrelated crash", None);
    let (code, why) = b.post_in("s2", &format!("backlog/B{stray}/promote"), json!({"where": "goal"})).unwrap_err();
    assert_eq!(code, 409);
    assert!(why.starts_with(&format!("G{g} is running, so only its own work joins it now: B{stray} is still open.")), "{why}");
    assert!(why.contains(&format!("tb backlog move B{stray} G<n>")) && why.contains(&format!("tb backlog move B{stray} none")), "says where it goes instead: {why}");
    let (code, _) = b.post_in("s2", "backlog/bulk", json!({"action": "task", "ids": [format!("B{stray}")], "where": "goal", "planned": true})).unwrap_err();
    assert_eq!(code, 409, "tb backlog task, planned for its next run, is still the running goal");
    assert_eq!(b.tasks_in(g), before, "nothing joined");
    assert_eq!(board::get_issue(&b.app, stray).unwrap().st("state"), "open");

    // One a task of the goal found follows up its work.
    let found = b.item_in(g, "Rest of the form", Some(t[0]));
    let r = b.post_in("s2", &format!("backlog/B{found}/promote"), json!({"where": "goal"})).unwrap();
    assert_eq!(r["why"], format!("queued: G{g} is running"));

    // Moved out of the goal, it's a task of its own.
    b.post(&format!("backlog/B{stray}/move"), json!({"goal_id": null}));
    let r = b.post_in("s2", &format!("backlog/B{stray}/promote"), json!({"where": "board"})).unwrap();
    assert_eq!(b.task(r["task"]["id"].as_i64().unwrap()).i("goal_id"), None);
}

#[test]
fn a_job_terminal_cant_move_unrelated_work_into_a_running_goal() {
    let b = new_board();
    let (g, t) = b.goal("Login", true);
    let (later, o) = b.goal("Later", false);
    b.opened_by_trigger("s2", "Claude cron: status check");
    let mv = |id: i64, extra: Value| {
        let mut body = json!({"goal_id": format!("G{g}")});
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        b.post_in("s2", &format!("tasks/T{id}"), body)
    };

    let (code, why) = mv(o[0], json!({})).unwrap_err();
    assert_eq!(code, 409);
    assert!(why.starts_with(&format!("G{g} is running, so only its own work joins it now: T{} wasn't moved.", o[0])), "{why}");
    assert!(why.contains("tb goal new") && why.contains("--follow-up T<n>"), "says where it goes instead: {why}");
    assert_eq!(b.task(o[0]).i("goal_id"), Some(later));

    let (code, why) = mv(o[0], json!({"follow_up": format!("T{}", o[1])})).unwrap_err();
    assert_eq!(code, 400);
    assert_eq!(why, format!("T{} isn't in G{g}: --follow-up names the task of G{g} whose work this follows up.", o[1]));

    // A named follow-up of one of its tasks joins it.
    let d = mv(o[0], json!({"follow_up": format!("T{}", t[0])})).unwrap();
    assert_eq!(d["why"], format!("queued: G{g} is running"));
    assert_eq!(b.task(o[0]).i("goal_id"), Some(g));

    // So does a task that already finishes it, made its home.
    b.post(&format!("tasks/T{}", o[1]), json!({"also": [format!("G{g}")]}));
    assert!(mv(o[1], json!({})).is_ok());

    // Out of a running goal is always fine.
    assert!(b.post_in("s2", &format!("tasks/T{}", o[0]), json!({"goal_id": format!("G{later}")})).is_ok());
}

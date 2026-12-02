//! Open in Midna on any task: its open terminal comes up; with none, a Claude terminal opens to look
//! at it in, without starting the task, and a second press brings back the one still opening.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::RowExt;
use taskboardd::{board, fields, p};

fn board_up() -> (Arc<App>, tempfile::TempDir) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    app.shared.lock().midna_seen_at = Some(taskboardd::util::now_iso());
    (app, dir)
}

fn post(app: &App, path: &str) -> Result<Value, String> {
    api::dispatch(app, "POST", path, &Query::new(), &json!({})).map_err(|e| e.message)
}

fn job(app: &App, v: &Value) -> taskboardd::util::Row {
    let id: i64 = v["job"].as_str().unwrap()[1..].parse().unwrap();
    app.db.q1("SELECT * FROM jobs WHERE id = ?", p![id]).unwrap().unwrap()
}

fn task(app: &App, status: &str) -> i64 {
    let t = post_body(app, "tasks", json!({"title": "Fix the login", "detail": "The button does nothing.", "project": "web", "status": "queued"}));
    let id = t["id"].as_i64().or_else(|| t["task"]["id"].as_i64()).unwrap();
    board::update_task(app, id, fields!["status" => status]).unwrap();
    id
}

fn post_body(app: &App, path: &str, body: Value) -> Value {
    api::dispatch(app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("{}", e.message))
}

#[test]
fn a_done_task_opens_a_terminal_to_look_at_it_in() {
    let (app, _dir) = board_up();
    let id = task(&app, "done");
    let first = post(&app, &format!("tasks/T{id}/open")).unwrap();
    let j = job(&app, &first);
    assert_eq!((j.st("kind"), j.st("purpose")), ("agent".to_string(), "task_open".to_string()));
    let args = board::job_args(&j);
    assert_eq!(args["focus"], true);
    let ctx = args["context"].as_str().unwrap();
    assert!(ctx.contains(&format!("T{id}: Fix the login (status done)")) && ctx.contains("The button does nothing."), "{ctx}");
    assert!(j.i("task_id").is_none(), "the terminal isn't the task's");
    assert_eq!(post(&app, &format!("tasks/T{id}/open")).unwrap()["job"], first["job"], "a second press while it opens doesn't open another");
    let t = board::get_task(&app, id).unwrap();
    assert_eq!(t.st("status"), "done", "opening it doesn't start it");
}

#[test]
fn a_task_with_a_terminal_open_brings_that_one_up() {
    let (app, _dir) = board_up();
    let id = task(&app, "working");
    app.db.insert("sessions", fields!["id" => "S4", "agent" => "claude", "status" => "working"]).unwrap();
    board::update_task(&app, id, fields!["session_id" => "S4"]).unwrap();
    post(&app, &format!("tasks/T{id}/open")).unwrap();
    let f = app.db.q1("SELECT * FROM jobs ORDER BY id DESC LIMIT 1", p![]).unwrap().unwrap();
    assert_eq!((f.st("kind"), board::job_args(&f)["session"].clone()), ("focus".to_string(), json!("S4")));
}

#[test]
fn with_midna_down_it_says_so() {
    let (app, _dir) = board_up();
    app.shared.lock().midna_seen_at = None;
    let id = task(&app, "done");
    let e = post(&app, &format!("tasks/T{id}/open")).unwrap_err();
    assert!(e.starts_with("Midna isn't running"), "{e}");
}

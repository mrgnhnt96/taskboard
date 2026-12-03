//! `tb monitor advise`: what a Midna monitor tab may do with a terminal. A task's terminal gets the one
//! action the skill's monitor.md gives for its state (leave, or a nudge with its words); a tab with no
//! task is left to the monitor's own judgment, and a board tab to the board.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::{midna, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config::for_tests(dir.path());
    let web = dir.path().join("webapp");
    std::fs::create_dir_all(&web).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": web.to_string_lossy()}]).to_string())).unwrap();
    Board { app, dir }
}

impl Board {
    fn call(&self, method: &str, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, method, path, &Query::new(), &body).unwrap_or_else(|e| panic!("{method} {path}: {}", e.message))
    }
    fn report(&self, event: &str, sid: &str, extra: Value) -> Value {
        let mut b = json!({"event": event, "session": sid, "claude_session": format!("c-{sid}"), "cwd": "", "git": {"branch": "feature/x"}});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).unwrap_or_else(|e| panic!("{event}: {}", e.message))
    }
    /// Terminal `sid` as Midna lists it, named `name`, in `state` (working, idle, needs_you).
    fn terminal(&self, sid: &str, name: &str, state: &str) {
        let web = self.dir.path().join("webapp");
        let s = json!({"id": sid, "name": name, "agent": "claude", "cwd": web.to_string_lossy(), "status": {"state": state}});
        midna::sync(&self.app, &[s], &[]).unwrap();
    }
    /// A task taken by terminal `sid`, which is working on it.
    fn task_on(&self, sid: &str, title: &str) -> i64 {
        self.terminal(sid, &format!("Term {sid}"), "working");
        let id = self.call("POST", "/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
        self.report("tb.take", sid, json!({"task": format!("T{id}")}));
        id
    }
    fn advise(&self, target: &str) -> Value {
        let q = Query::from([("target".to_string(), target.to_string())]);
        api::dispatch(&self.app, "GET", "/monitor/advise", &q, &json!({})).unwrap_or_else(|e| panic!("advise {target}: {}", e.message))
    }
}

fn said(v: &Value) -> (&str, &str) {
    (v["state"].as_str().unwrap_or(""), v["action"].as_str().unwrap_or(""))
}

#[test]
fn a_tab_with_no_task_is_the_monitors_own_call() {
    let b = new_board();
    b.terminal("a1", "Scratch", "idle");
    let v = b.advise("a1");
    assert_eq!(said(&v), ("not_task", "own judgment"));
    assert!(v["task"].is_null());

    b.terminal("b2", "TB Plan G4", "idle");
    assert_eq!(said(&b.advise("b2")), ("board_tab", "leave"), "the board runs its own tabs");
}

#[test]
fn a_working_task_terminal_is_left_and_reads_the_same_by_task() {
    let b = new_board();
    let id = b.task_on("s1", "Add login");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("working", "leave"));
    assert_eq!(v["task"]["ref"], format!("T{id}"));
    let by_task = b.advise(&format!("T{id}"));
    assert_eq!(by_task["session"], "s1");
    assert_eq!(said(&by_task), ("working", "leave"));
}

#[test]
fn a_question_to_the_owner_is_left_for_them() {
    let b = new_board();
    b.task_on("s1", "Pick a colour");
    b.report("tb.question", "s1", json!({"text": "Blue or green?"}));
    b.terminal("s1", "Term s1", "idle");
    assert_eq!(said(&b.advise("s1")), ("question", "leave"));
}

#[test]
fn a_permission_prompt_is_left_for_the_owner() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("hook.attention", "s1", json!({"notification_type": "permission_prompt", "message": "Claude needs your permission to use Bash"}));
    b.terminal("s1", "Term s1", "needs_you");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("prompt", "leave"));
    assert!(v["why"].as_str().unwrap().contains("Never deny"));
    assert!(v["command"].is_null());
}

#[test]
fn an_idle_turn_that_asked_nothing_is_the_boards_to_nudge() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("hook.stop", "s1", json!({"last_message": "Wrote the form.", "reply": "Wrote the form."}));
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("idle", "leave"));
    assert!(v["text"].is_null());
}

#[test]
fn a_passing_api_error_gets_one_nudge_then_goes_to_the_owner() {
    let b = new_board();
    let id = b.task_on("s1", "Add login");
    let overloaded = json!({"error": "overloaded", "error_details": "529 overloaded_error"});
    b.report("hook.api_error", "s1", overloaded.clone());
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("api_error", "nudge"));
    let text = v["text"].as_str().unwrap();
    assert!(text.starts_with(&format!("Carry on with T{id}")), "{text}");
    assert_eq!(v["command"], format!("midna queue add --session s1 '{text}'"));

    // The nudge starts a turn, and it stops on the same error again.
    b.report("hook.prompt", "s1", json!({"prompt": text}));
    b.report("hook.api_error", "s1", overloaded);
    assert_eq!(said(&b.advise("s1")), ("api_error", "leave"));
}

#[test]
fn a_login_error_is_the_owners() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("hook.api_error", "s1", json!({"error": "authentication_failed", "error_details": "Please run /login"}));
    assert_eq!(said(&b.advise("s1")), ("account", "leave"));
}

#[test]
fn a_task_parked_on_another_is_waiting() {
    let b = new_board();
    let other = b.call("POST", "/tasks", json!({"title": "The API", "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
    let id = b.task_on("s1", "The UI");
    b.report("tb.wait_for", "s1", json!({"tasks": [format!("T{other}")], "why": "needs the API"}));
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(v["task"]["ref"], format!("T{id}"));
    assert_eq!(said(&v), ("waiting", "leave"));
}

#[test]
fn a_done_task_terminal_is_never_closed_by_a_monitor() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("tb.done", "s1", json!({"summary": "Not needed", "no_pr": "it was already there"}));
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("done", "leave"));
}

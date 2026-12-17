//! Brainstorm tasks (`tb task new --kind brainstorm`): a task whose work is thinking a problem through
//! where the owner wants a say. It ends with what it came up with attached instead of a PR, as research
//! does, but its submit waits for the owner's approval, as a design's does. It needs no goal or build task.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{Row, RowExt};
use taskboardd::{board, midna, p, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

fn from_app() -> Query {
    [(api::FROM.to_string(), "app".to_string())].into_iter().collect()
}

fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config::for_tests(dir.path());
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(cfg);
    app.db
        .set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string()))
        .unwrap();
    Board { app, dir }
}

impl Board {
    fn get(&self, path: &str) -> Value {
        api::dispatch(&self.app, "GET", path, &Query::new(), &json!({})).unwrap_or_else(|e| panic!("GET {path}: {}", e.message))
    }
    fn post(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| (e.status, e.message))
    }
    fn app_post(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        api::dispatch(&self.app, "POST", path, &from_app(), &body).map_err(|e| (e.status, e.message))
    }
    fn said(&self, prompt: &str) {
        self.report("hook.prompt", json!({"prompt": prompt})).unwrap();
    }
    fn tb_post(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        let mut body = body;
        body["by_session"] = json!("s1");
        self.post(path, body)
    }
    fn report(&self, event: &str, extra: Value) -> Result<Value, (u16, String)> {
        let mut b = json!({"event": event, "session": "s1", "claude_session": "c-s1", "cwd": "", "git": {}});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).map_err(|e| (e.status, e.message))
    }
    fn task(&self, title: &str, extra: Value) -> i64 {
        let mut body = json!({"title": title, "detail": "Do it.", "project": "webapp"});
        for (k, v) in extra.as_object().unwrap() {
            body[k] = v.clone();
        }
        self.post("/tasks", body).unwrap()["id"].as_i64().unwrap()
    }
    fn take(&self, id: i64) {
        let repo = self.dir.path().join("webapp");
        midna::sync(&self.app, &[json!({"id": "s1", "name": "Term", "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "working"}})], &[])
            .unwrap();
        self.report("tb.take", json!({"task": format!("T{id}")})).unwrap();
    }
    /// Brainstorm task `t`, taken in s1 with its ideas attached and handed in.
    fn hand_in(&self, t: i64) -> Value {
        self.take(t);
        self.report("tb.attach", json!({"url": "https://claude.ai/artifact/abc", "title": "Sync options", "kind": "results"})).unwrap();
        self.report("tb.done", json!({"summary": "Three directions"})).unwrap()
    }
    fn row(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    fn approval(&self, id: i64) -> Value {
        self.get(&format!("tasks/T{id}"))["design_approval"].clone()
    }
    fn jobs(&self, id: i64, purpose: &str) -> Vec<String> {
        let rows: Vec<Row> = self.app.db.q("SELECT args FROM jobs WHERE task_id = ? AND purpose = ? ORDER BY id", p![id, purpose]).unwrap();
        rows.iter().map(|r| r.st("args")).collect()
    }
}

#[test]
fn a_brainstorm_needs_no_goal_ships_no_pr_and_needs_its_ideas_attached() {
    let b = new_board();
    let t = b.task("How should sync work?", json!({"kind": "brainstorm"}));
    let row = b.row(t);
    assert_eq!((row.s("kind"), row.i("ships_pr"), row.i("goal_id")), (Some("brainstorm"), Some(0), None));
    b.take(t);
    let (status, why) = b.report("tb.done", json!({"summary": "Ideas"})).unwrap_err();
    assert_eq!(status, 409);
    assert!(why.contains("brainstorm task") && why.contains("tb attach"), "{why}");
}

#[test]
fn a_handed_in_brainstorm_waits_for_the_owners_approval() {
    let b = new_board();
    let t = b.task("How should sync work?", json!({"kind": "brainstorm"}));
    let v = b.hand_in(t);
    assert_eq!(v["design_approval"], json!(true), "{v}");
    assert!(v["message"].as_str().unwrap().contains("brainstorm"), "{v}");
    assert!(!v["message"].as_str().unwrap().contains("build"), "no build talk on a brainstorm: {v}");
    let row = b.row(t);
    assert_eq!((row.st("status"), row.st("needs_reason")), ("needs".to_string(), "approval".to_string()));
    assert!(row.st("question").starts_with(&format!("Approve the brainstorm for T{t}? Sync options")), "{}", row.st("question"));
    assert_eq!(b.approval(t)["state"], json!("waiting"));
    let (code, why) = b.post(&format!("tasks/T{t}"), json!({"kind": "research"})).unwrap_err();
    assert_eq!(code, 409, "its kind stays while it waits: {why}");

    b.app_post(&format!("tasks/T{t}/design/approve"), json!({"note": "Go with option 2"})).unwrap();
    assert_eq!(b.row(t).st("status"), "done");
    assert_eq!(b.approval(t)["state"], json!("approved"));
}

#[test]
fn changes_go_back_to_the_brainstorm_terminal_which_hands_in_again() {
    let b = new_board();
    let t = b.task("How should sync work?", json!({"kind": "brainstorm"}));
    b.hand_in(t);
    b.app_post(&format!("tasks/T{t}/design/changes"), json!({"note": "Look at offline first"})).unwrap();
    let row = b.row(t);
    assert_eq!((row.st("status"), row.s("session_id")), ("working".to_string(), Some("s1")));
    let sent = b.jobs(t, "design_changes");
    assert!(sent.len() == 1 && sent[0].contains("Look at offline first") && sent[0].contains("brainstorm"), "{sent:?}");

    b.report("tb.done", json!({"summary": "Offline first added"})).unwrap();
    let a = b.approval(t);
    assert_eq!((a["state"].clone(), a["round"].clone()), (json!("waiting"), json!(2)), "{a}");
}

#[test]
fn approval_from_a_terminal_takes_the_owners_word() {
    let b = new_board();
    let t = b.task("How should sync work?", json!({"kind": "brainstorm"}));
    b.hand_in(t);
    b.said("what's next?");
    assert_eq!(b.tb_post(&format!("tasks/T{t}/design/approve"), json!({})).unwrap_err().0, 403);
    b.said("approve the brainstorm");
    b.tb_post(&format!("tasks/T{t}/design/approve"), json!({})).unwrap();
    assert_eq!(b.row(t).st("status"), "done");
}

#[test]
fn build_tasks_in_a_goal_do_not_wait_for_its_brainstorm() {
    let b = new_board();
    let g = b.post("/goals", json!({"name": "Sync", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    b.task("How should sync work?", json!({"kind": "brainstorm", "goal_id": g}));
    let build = b.task("Build it", json!({"goal_id": g}));
    assert_eq!(b.row(build).s("waits_for"), None);
}

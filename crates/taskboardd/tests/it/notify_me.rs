//! A terminal that asked to hear when a task finishes (`tb notify-me`) gets a note queued into it
//! through Midna once the task is done, failed, or (with `--merged`) merged; then the ask is gone.

use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::{board, fields, notify_me, p};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

/// A board whose Midna logs each call, and refuses every call while a `down` file sits beside it.
fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    let exe = dir.path().join("fake-midna");
    std::fs::write(&exe, "#!/bin/sh\nd=$(dirname \"$0\")\n[ -f \"$d/down\" ] && { echo 'not running' >&2; exit 1; }\nprintf '%s %s\\n' \"$2\" \"$3\" >> \"$d/calls\"\necho '{}'\n").unwrap();
    std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
    cfg.midna = exe;
    Board { app: App::for_tests(cfg), dir }
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| e.message)
    }
    fn task(&self, title: &str) -> i64 {
        self.post("/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp"})).unwrap()["id"].as_i64().unwrap()
    }
    fn ask(&self, body: Value) -> String {
        self.post("/notify-me", body).unwrap()["text"].as_str().unwrap().to_string()
    }
    /// The text of each `queue.add` Midna got, with the terminal it went to; clears the log.
    fn queued(&self) -> Vec<(String, String)> {
        let f = self.dir.path().join("calls");
        let calls = std::fs::read_to_string(&f).unwrap_or_default();
        let _ = std::fs::remove_file(&f);
        calls
            .lines()
            .filter_map(|l| l.split_once(' '))
            .filter(|(m, _)| *m == "queue.add")
            .map(|(_, p)| {
                let v: Value = serde_json::from_str(p).unwrap();
                (v["session"].as_str().unwrap().to_string(), v["text"].as_str().unwrap().to_string())
            })
            .collect()
    }
    fn watches(&self) -> i64 {
        self.app.db.val("SELECT COUNT(*) FROM task_watches", p![]).unwrap().as_i64().unwrap()
    }
}

#[test]
fn a_terminal_with_no_task_hears_once_when_the_task_is_done() {
    let b = new_board();
    let t = b.task("Fix the tab bar");
    let text = b.ask(json!({"session": "S7", "tasks": [format!("T{t}")], "why": "report back to Morgan"}));
    assert!(text.contains("tells this terminal when it's done"), "{text}");

    notify_me::sweep(&b.app).unwrap();
    assert!(b.queued().is_empty(), "nothing until the task finishes");

    board::update_task(&b.app, t, fields!["status" => "done", "summary" => "The tab bar no longer jumps."]).unwrap();
    notify_me::sweep(&b.app).unwrap();
    let q = b.queued();
    assert_eq!(q.len(), 1, "{q:?}");
    assert_eq!(q[0].0, "S7");
    assert!(q[0].1.starts_with(&format!("[task-board] T{t} “Fix the tab bar” is done: The tab bar no longer jumps.")), "{}", q[0].1);
    assert!(q[0].1.contains("report back to Morgan"), "{}", q[0].1);

    notify_me::sweep(&b.app).unwrap();
    assert!(b.queued().is_empty(), "the note goes once");
    assert_eq!(b.watches(), 0);
}

#[test]
fn a_failed_task_says_so() {
    let b = new_board();
    let t = b.task("Port the parser");
    b.ask(json!({"session": "S7", "tasks": [format!("T{t}")], "merged": true}));
    board::update_task(&b.app, t, fields!["status" => "done", "failed" => 1, "summary" => "The grammar can't be ported."]).unwrap();
    notify_me::sweep(&b.app).unwrap();
    let q = b.queued();
    assert!(q[0].1.contains("“Port the parser” failed: The grammar can't be ported."), "{q:?}");
}

#[test]
fn a_merged_wait_holds_while_the_pr_is_open_and_says_when_it_merges() {
    let b = new_board();
    let t = b.task("Add the export");
    b.ask(json!({"session": "S7", "tasks": [format!("T{t}")], "merged": true}));
    board::update_task(&b.app, t, fields!["status" => "done", "pr_host" => "github", "pr_repo" => "me/webapp", "pr_num" => 41, "pr_state" => "OPEN"]).unwrap();
    notify_me::sweep(&b.app).unwrap();
    assert!(b.queued().is_empty(), "done, but its PR is still open");

    board::update_task(&b.app, t, fields!["pr_state" => "CLOSED"]).unwrap();
    notify_me::sweep(&b.app).unwrap();
    let q = b.queued();
    assert!(q[0].1.contains("its PR was closed without merging"), "{q:?}");
}

#[test]
fn a_finished_task_answers_at_once_and_keeps_no_watch() {
    let b = new_board();
    let t = b.task("Fix the tab bar");
    board::update_task(&b.app, t, fields!["status" => "done"]).unwrap();
    let text = b.ask(json!({"session": "S7", "tasks": [format!("T{t}")]}));
    assert!(text.contains("is done. Nothing to wait for."), "{text}");
    assert_eq!(b.watches(), 0);
}

#[test]
fn a_gone_terminal_gets_no_note_and_midna_down_keeps_the_watch() {
    let b = new_board();
    let t = b.task("Fix the tab bar");
    b.ask(json!({"session": "S7", "tasks": [format!("T{t}")]}));
    b.ask(json!({"session": "S8", "tasks": [format!("T{t}")]}));
    b.app.db.x("INSERT INTO sessions(id, status) VALUES('S8', 'gone')", p![]).unwrap();
    board::update_task(&b.app, t, fields!["status" => "done"]).unwrap();

    std::fs::write(b.dir.path().join("down"), "").unwrap();
    notify_me::sweep(&b.app).unwrap();
    assert_eq!(b.watches(), 1, "S8's is dropped; S7's waits for Midna");

    std::fs::remove_file(b.dir.path().join("down")).unwrap();
    notify_me::sweep(&b.app).unwrap();
    let q = b.queued();
    assert_eq!(q.iter().map(|(s, _)| s.as_str()).collect::<Vec<_>>(), ["S7"]);
    assert_eq!(b.watches(), 0);
}

#[test]
fn none_clears_a_terminal_s_watches_and_list_shows_them() {
    let b = new_board();
    let t = b.task("Fix the tab bar");
    let u = b.task("Add the export");
    b.ask(json!({"session": "S7", "tasks": [format!("T{t}"), format!("T{u}")]}));
    let list = b.ask(json!({"session": "S7", "list": true}));
    assert!(list.contains("Fix the tab bar") && list.contains("Add the export"), "{list}");
    assert!(b.ask(json!({"session": "S7", "tasks": "none"})).contains("2 tasks"));
    assert_eq!(b.watches(), 0);
    assert!(b.post("/notify-me", json!({"tasks": [format!("T{t}")]})).unwrap_err().contains("Midna terminal"));
}

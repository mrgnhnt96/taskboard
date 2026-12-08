//! `tb stop`: closes the terminals of tasks (or of a goal's tasks) on the owner's word in the terminal it's
//! run from, killing a busy command; `--cancel` also gives the tasks up. All or none.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::RowExt;
use taskboardd::{board, midna, p, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    Board { app, dir }
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| (e.status, e.message))
    }
    fn report(&self, sid: &str, event: &str, extra: Value) -> Value {
        let mut b = json!({"event": event, "session": sid, "claude_session": format!("c-{sid}"), "cwd": ""});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, crate::est::fill(b), false).unwrap()
    }
    fn task(&self, title: &str, goal: Option<i64>) -> i64 {
        self.post("/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp", "pickup": "manual", "goal_id": goal})).unwrap()["id"].as_i64().unwrap()
    }
    /// Terminals s1 (on task `on`, busy) and s2 (on no task, where the owner types), in Midna.
    fn terminals(&self, on: &[(&str, i64)]) {
        let repo = self.dir.path().join("webapp");
        let mut sessions: Vec<Value> = on
            .iter()
            .map(|(sid, _)| json!({"id": sid, "name": format!("Term {sid}"), "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "working"}}))
            .collect();
        sessions.push(json!({"id": "s9", "name": "Owner", "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "idle"}}));
        midna::sync(&self.app, &sessions, &[]).unwrap();
        for (sid, id) in on {
            self.report(sid, "tb.take", json!({"task": format!("T{id}")}));
        }
    }
    fn say(&self, prompt: &str) {
        self.report("s9", "hook.prompt", json!({"prompt": prompt}));
    }
    fn stop(&self, refs: &[String], cancel: bool) -> Result<Value, (u16, String)> {
        self.post("/tasks/stop", json!({"refs": refs, "cancel": cancel, "via_session": "s9"}))
    }
    /// The pending close jobs: (task, purpose, force).
    fn closes(&self) -> Vec<(i64, String, bool)> {
        self.app
            .db
            .q("SELECT * FROM jobs WHERE kind = 'close' AND state = 'pending' ORDER BY id", p![])
            .unwrap()
            .iter()
            .map(|j| (j.i("task_id").unwrap_or(0), j.st("purpose"), board::job_args(j).get("force") == Some(&json!(true))))
            .collect()
    }
}

#[test]
fn a_stop_nobody_asked_for_is_refused_and_closes_nothing() {
    let b = new_board();
    let t = b.task("Footer", None);
    b.terminals(&[("s1", t)]);

    let (status, why) = b.stop(&[format!("T{t}")], false).unwrap_err();
    assert_eq!(status, 403, "{why}");
    assert!(why.contains("haven't told you to stop"), "{why}");
    b.say(&format!("don't stop T{t}"));
    assert_eq!(b.stop(&[format!("T{t}")], false).unwrap_err().0, 403);
    assert!(b.closes().is_empty());
}

#[test]
fn a_stop_on_the_owners_word_closes_the_busy_terminal() {
    let b = new_board();
    let t = b.task("Footer", None);
    b.terminals(&[("s1", t)]);
    b.say(&format!("stop T{t}"));

    let v = b.stop(&[format!("T{t}")], false).unwrap();
    assert_eq!(v["tasks"][0]["closing"], true, "{v}");
    assert_eq!(b.closes(), [(t, api::STOP_CLOSE.to_string(), true)], "a busy terminal's command is killed too");
    let task = board::get_task(&b.app, t).unwrap();
    assert_ne!(task.s("status"), Some("done"), "a plain stop doesn't give it up");

    // Run again while it's closing: no second close.
    b.stop(&[format!("T{t}")], false).unwrap();
    assert_eq!(b.closes().len(), 1);
}

#[test]
fn cancel_gives_the_task_up_and_closes_its_terminal() {
    let b = new_board();
    let t = b.task("Footer", None);
    b.terminals(&[("s1", t)]);
    b.say(&format!("cancel T{t}"));

    b.stop(&[format!("T{t}")], true).unwrap();
    let task = board::get_task(&b.app, t).unwrap();
    assert_eq!(task.s("status"), Some("done"));
    assert!(task.b("failed"));
    assert_eq!(b.closes().len(), 1);
}

#[test]
fn a_task_with_no_terminal_needs_cancel_and_one_refusal_stops_none() {
    let b = new_board();
    let (on, off) = (b.task("Footer", None), b.task("Header", None));
    b.terminals(&[("s1", on)]);
    b.say(&format!("stop T{on} and T{off}"));

    let (status, why) = b.stop(&[format!("T{on}"), format!("T{off}")], false).unwrap_err();
    assert_eq!(status, 409, "{why}");
    assert!(why.contains("--cancel"), "{why}");
    assert!(b.closes().is_empty(), "all or none");

    b.say(&format!("cancel T{off}"));
    b.stop(&[format!("T{off}")], true).unwrap();
    assert!(board::get_task(&b.app, off).unwrap().b("failed"));
}

#[test]
fn a_goal_stop_closes_each_live_task_and_pauses_the_goal() {
    let b = new_board();
    let g = b.post("/goals", json!({"name": "Polish", "project": "webapp", "run_in_order": false})).unwrap()["id"].as_i64().unwrap();
    let (one, two, idle) = (b.task("One", Some(g)), b.task("Two", Some(g)), b.task("Three", Some(g)));
    b.terminals(&[("s1", one), ("s2", two)]);

    assert_eq!(b.stop(&[format!("G{g}")], false).unwrap_err().0, 403);
    b.say(&format!("stop G{g}"));
    assert_eq!(b.stop(&[format!("G{g}")], true).unwrap_err().0, 400, "a goal isn't cancelled");

    let v = b.stop(&[format!("G{g}")], false).unwrap();
    assert_eq!(v["paused"], json!([format!("G{g}")]));
    let stopped: Vec<i64> = b.closes().iter().map(|c| c.0).collect();
    assert_eq!(stopped, [one, two]);
    assert!(!stopped.contains(&idle));
    assert!(board::get_goal(&b.app, g).unwrap().b("paused"));
}

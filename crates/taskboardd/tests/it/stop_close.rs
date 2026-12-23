//! A stop of a working agent: Midna asks the owner before it kills one, and the stop waits for the answer
//! instead of hanging up. The phone's rows say it's asking, or that the stop didn't happen and why.

use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{Row, RowExt};
use taskboardd::{board, jobs, midna, p, phone_rows, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

/// A Midna that answers `session.close`, `needs_you.get` and `session.list` from files the test writes,
/// and logs each call. A forced close asks the owner; an unforced one is refused while `busy` is there.
const MIDNA: &str = r#"#!/bin/sh
d=$(dirname "$0")
printf '%s %s %s\n' "$2" "$3" "$4" >> "$d/calls"
case "$2 $3" in
  session.close*'"force":true'*) if [ -f "$d/deny_rule" ]; then echo 'midna: `close --force s1` denied by rule r_1' >&2; exit 1; fi; echo n_1; exit 4 ;;
  session.close*) if [ -f "$d/busy" ]; then echo 'midna: session s1 is working; pass force to close it anyway' >&2; exit 1; fi
    if [ -f "$d/ask_idle" ]; then echo n_2; exit 4; fi; echo '{"ok":true}' ;;
  needs_you.get*) if [ -f "$d/answer" ]; then cat "$d/answer"; else echo 'midna: no needs-you item n_1 (unknown, or closed before midnad last restarted)' >&2; exit 1; fi ;;
  session.list*) cat "$d/sessions" ;;
  project.list*|events.list*) echo '[]' ;;
  *) echo '{}' ;;
esac
"#;

impl Board {
    fn new() -> Board {
        let dir = tempfile::tempdir().unwrap();
        let exe = dir.path().join("fake-midna");
        std::fs::write(&exe, MIDNA).unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let repo = dir.path().join("webapp");
        std::fs::create_dir_all(&repo).unwrap();
        let mut cfg = Config::for_tests(dir.path());
        cfg.midna = exe;
        let app = App::for_tests(cfg);
        app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
        let b = Board { app, dir };
        b.file("busy", "");
        b.file("answer", r#"{"id":"n_1","state":"open"}"#);
        b
    }
    fn file(&self, name: &str, text: &str) {
        std::fs::write(self.dir.path().join(name), text).unwrap();
    }
    fn no_file(&self, name: &str) {
        std::fs::remove_file(self.dir.path().join(name)).unwrap();
    }
    /// What Midna lists: terminal s1 in `state`, or none.
    fn midna_lists(&self, state: Option<&str>) {
        let repo = self.dir.path().join("webapp");
        let s: Vec<Value> = state
            .map(|st| json!({"id": "s1", "name": "Term s1", "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": st}}))
            .into_iter()
            .collect();
        self.file("sessions", &json!(s).to_string());
    }
    fn sync(&self) {
        midna::sync_once(&self.app).unwrap();
    }
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| e.message).unwrap()
    }
    fn report(&self, sid: &str, event: &str, extra: Value) {
        let mut b = json!({"event": event, "session": sid, "claude_session": format!("c-{sid}"), "cwd": ""});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, crate::est::fill(b), false).unwrap();
    }
    /// A task of a goal, worked on in terminal s1, that the owner said to stop: (task, goal).
    fn stopped(&self) -> (i64, i64) {
        let g = self.post("/goals", json!({"name": "Footer", "project": "webapp", "outcome": "The footer is there"}))["id"].as_i64().unwrap();
        let t = self.post("/tasks", json!({"title": "Footer", "detail": "Do it.", "project": "webapp", "pickup": "manual", "goal_id": g}))["id"].as_i64().unwrap();
        self.midna_lists(Some("working"));
        self.sync();
        self.report("s1", "tb.take", json!({"task": format!("T{t}")}));
        self.stop(t);
        (t, g)
    }
    /// Stop pressed for the task, and its close job handed to Midna.
    fn stop(&self, t: i64) {
        self.report("s9", "hook.prompt", json!({"prompt": format!("stop T{t}")}));
        self.post("/tasks/stop", json!({"refs": [format!("T{t}")], "via_session": "s9"}));
        if let Some(j) = jobs::take(&self.app).unwrap() {
            midna::run_job(&self.app, &j);
        }
    }
    fn job(&self) -> Row {
        self.app.db.q1("SELECT * FROM jobs WHERE kind = 'close' ORDER BY id DESC LIMIT 1", p![]).unwrap().unwrap()
    }
    fn closes(&self) -> Vec<String> {
        let calls = std::fs::read_to_string(self.dir.path().join("calls")).unwrap();
        calls.lines().filter(|l| l.starts_with("session.close")).map(str::to_string).collect()
    }
    fn task(&self, t: i64) -> Row {
        board::get_task(&self.app, t).unwrap()
    }
    fn task_stop(&self, t: i64) -> Value {
        phone_rows::task_row(&self.app, &self.task(t)).unwrap()["stop"].clone()
    }
    fn goal_stop(&self, g: i64) -> Value {
        phone_rows::goal_row(&self.app, &board::get_goal(&self.app, g).unwrap()).unwrap()["stop"].clone()
    }
}

#[test]
fn a_working_agents_stop_waits_for_the_owner_and_the_phone_says_so() {
    let b = Board::new();
    let (t, g) = b.stopped();

    assert!(b.closes().iter().all(|c| c.ends_with("--no-wait")), "waiting on the call hangs up after 30 seconds: {:?}", b.closes());
    assert_eq!(b.job().s("state"), Some("running"));
    let stop = b.task_stop(t);
    assert_eq!(stop["asking"], true, "{stop}");
    assert_eq!(stop["words"], "Midna is asking on your Mac whether to close its terminal. It keeps working until you approve there.");
    assert_eq!(b.goal_stop(g)["words"], "Midna is asking on your Mac whether to close 1 terminal. Its agent keeps working until you approve there.");

    // Hours on, nobody has answered: it still waits, and Stop again asks no second time.
    b.app.db.x("UPDATE jobs SET updated_at = '2026-01-01T00:00:00Z' WHERE kind = 'close'", p![]).unwrap();
    jobs::expire(&b.app).unwrap();
    b.sync();
    b.stop(t);
    assert_eq!(b.job().s("state"), Some("running"));
    assert_eq!(b.closes().len(), 2, "one unforced, one forced: {:?}", b.closes());
}

#[test]
fn an_approved_stop_closes_the_terminal_and_the_task_waits_to_be_started() {
    let b = Board::new();
    let (t, g) = b.stopped();
    b.file("answer", r#"{"id":"n_1","state":"resolved","resolution":{"kind":"approve","scope":{"kind":"once"}}}"#);
    b.sync();
    assert_eq!(b.job().s("state"), Some("running"), "Midna is still closing it");

    b.file("answer", r#"{"id":"n_1","state":"resolved","resolution":{"kind":"approve"},"result":{"ok":true}}"#);
    b.sync();
    assert_eq!(b.job().s("state"), Some("done"));
    let task = b.task(t);
    assert_eq!((task.s("status"), task.s("pickup"), task.s("session_id")), (Some("queued"), Some("manual"), None));
    assert!(task.s("stopped_at").is_some());
    assert_eq!((b.task_stop(t), b.goal_stop(g)), (Value::Null, Value::Null));
}

#[test]
fn a_terminal_that_goes_while_midna_asks_is_a_stop_that_happened() {
    let b = Board::new();
    let (t, _) = b.stopped();
    b.midna_lists(None);
    b.sync();
    assert_eq!(b.job().s("state"), Some("done"));
    let task = b.task(t);
    assert_eq!((task.s("status"), task.b("lost")), (Some("queued"), false), "stopped, not lost");
    assert!(task.s("stopped_at").is_some());
}

#[test]
fn an_ask_midna_took_back_because_the_terminal_closed_is_a_stop_that_happened() {
    let b = Board::new();
    b.stopped();
    // It went after Midna listed its terminals, and before the board looked at the ask.
    b.file("answer", r#"{"id":"n_1","state":"withdrawn","resolution":{"kind":"withdrawn"},"error":{"code":1,"message":"`close --force s1`: approval withdrawn: terminal s1 closed"}}"#);
    b.sync();
    assert_eq!(b.job().s("state"), Some("done"));
}

#[test]
fn a_denied_stop_says_so_and_can_be_asked_again() {
    let b = Board::new();
    let (t, g) = b.stopped();
    b.file("answer", r#"{"id":"n_1","state":"resolved","resolution":{"kind":"deny"},"error":{"code":1,"message":"`close --force s1`: denied by the human"}}"#);
    b.sync();
    assert_eq!(b.job().s("state"), Some("failed"));
    assert_eq!(b.task_stop(t), json!({"asking": false, "words": "Not stopped. You said no in Midna."}));
    assert_eq!(b.goal_stop(g), json!({"asking": false, "words": "1 task not stopped. You said no in Midna."}));

    // A no stands: the agent going idle doesn't close it.
    b.no_file("busy");
    b.midna_lists(Some("idle"));
    b.sync();
    assert_eq!(b.closes().len(), 2, "{:?}", b.closes());

    b.file("busy", "");
    b.midna_lists(Some("working"));
    b.sync();
    b.file("answer", r#"{"id":"n_1","state":"open"}"#);
    b.stop(t);
    assert_eq!(b.task_stop(t)["asking"], true, "Stop again asks again");
}

#[test]
fn a_stop_nobody_can_answer_says_why() {
    let b = Board::new();
    let (t, _) = b.stopped();
    b.no_file("answer");
    b.sync();
    assert_eq!(b.task_stop(t)["words"], "Not stopped. Midna restarted before you answered it.");

    b.file("deny_rule", "");
    b.stop(t);
    assert_eq!(b.task_stop(t)["words"], "Not stopped. A rule in Midna keeps its terminal open.");

    b.app.db.x("UPDATE jobs SET updated_at = '2026-01-01T00:00:00Z' WHERE kind = 'close'", p![]).unwrap();
    assert_eq!(b.task_stop(t), Value::Null, "an old one isn't news");
}

#[test]
fn an_agent_that_finishes_its_turn_while_midna_asks_is_closed_without_force() {
    let b = Board::new();
    let (t, _) = b.stopped();
    b.no_file("busy");
    b.midna_lists(Some("idle"));
    b.sync();
    assert_eq!(b.job().s("state"), Some("done"));
    assert!(b.closes().last().unwrap().contains(r#""force":false"#), "{:?}", b.closes());
    assert_eq!(b.task(t).s("status"), Some("queued"));
}

#[test]
fn a_midna_that_asks_about_idle_terminals_too_is_asked_once() {
    let b = Board::new();
    b.stopped();
    b.no_file("busy");
    b.file("ask_idle", "");
    b.midna_lists(Some("idle"));
    b.sync();
    b.sync();
    assert_eq!(b.closes().len(), 3, "{:?}", b.closes());
    assert_eq!(b.job().s("state"), Some("running"));
}

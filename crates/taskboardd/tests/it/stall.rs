//! Idle task terminals that stopped short (`[stall]`, `stall.rs`): read once per idle turn, nudged to
//! submit or carry on, a buried question sent to the screener, a real wait left alone, and an alert
//! when the next idle turn reads the same after a nudge.

use std::path::PathBuf;
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{iso, now_ts, Row, RowExt};
use taskboardd::{board, dispatch, midna, p, reports, stall};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

/// A board whose `claude -p` answers the stall read with `verdict`, and the question screener (when
/// `screen` is on) with `screened`. Each call's prompt is appended to `calls.txt`.
fn board_with(verdict: Value, screen: Option<Value>) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    std::fs::create_dir_all(dir.path().join("webapp")).unwrap();
    let script = dir.path().join("claude");
    let calls = dir.path().join("calls.txt");
    let stall_out = json!({"structured_output": verdict}).to_string();
    let screen_out = json!({"structured_output": screen.clone().unwrap_or(json!({}))}).to_string();
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nprintf '%s\\n---\\n' \"$2\" >> '{}'\ncase \"$2\" in\n  *'has sat idle at its prompt'*) echo '{stall_out}' ;;\n  *) echo '{screen_out}' ;;\nesac\n",
            calls.display()
        ),
    )
    .unwrap();
    std::fs::set_permissions(&script, std::os::unix::fs::PermissionsExt::from_mode(0o755)).unwrap();
    cfg.claude = script.to_string_lossy().to_string();
    cfg.questions.screen = screen.is_some();
    let app = App::for_tests(cfg);
    let b = Board { app, dir };
    b.app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": b.repo().to_string_lossy()}]).to_string())).unwrap();
    b
}

fn board(verdict: Value) -> Board {
    board_with(verdict, None)
}

fn says(verdict: &str, why: &str, next: &str, question: &str) -> Value {
    json!({"verdict": verdict, "why": why, "next_step": next, "question": question})
}

fn ago(secs: f64) -> String {
    iso(now_ts() - secs)
}

impl Board {
    fn repo(&self) -> PathBuf {
        self.dir.path().join("webapp")
    }
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap()
    }
    fn report(&self, event: &str, extra: Value) {
        let mut b = json!({"event": event, "session": "s1", "claude_session": "c-s1", "cwd": self.repo().to_string_lossy()});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).unwrap();
    }
    fn add_session(&self, status: &str) {
        let s = json!({"id": "s1", "name": "Term", "agent": "claude", "cwd": self.repo().to_string_lossy(), "status": {"state": status}});
        midna::sync(&self.app, &[s], &[]).unwrap();
    }
    fn task(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    /// A working task in goal `goal` on `s1`, a terminal the board opened for it.
    fn new_task(&self, goal: Option<i64>) -> i64 {
        let mut body = json!({"title": "Ship the parser", "detail": "Split the parser and test it.", "project": "webapp"});
        if let Some(g) = goal {
            body["goal_id"] = json!(g);
        }
        let id = self.post("/tasks", body)["id"].as_i64().unwrap();
        self.add_session("working");
        self.report("tb.take", json!({"task": format!("T{id}")}));
        let opened = board::create_job(&self.app, "agent", json!({}), Some(id), "start", Some(json!({"session": "s1"}))).unwrap();
        self.app.db.x("UPDATE jobs SET state = 'done' WHERE id = ?", p![opened]).unwrap();
        id
    }
    /// The conversation `c-s1` holds a turn that started `mins_ago` with `prompt` and ended on `reply`.
    fn turn(&self, prompt: &str, reply: &str, mins_ago: f64) {
        let dir = self.app.cfg.claude_projects.join("-webapp");
        std::fs::create_dir_all(&dir).unwrap();
        let p = json!({"type": "user", "timestamp": ago(mins_ago * 60.0), "message": {"role": "user", "content": prompt}});
        let r = json!({"type": "assistant", "timestamp": ago(mins_ago * 60.0 - 30.0), "message": {"content": [{"type": "text", "text": reply}]}});
        let path = dir.join("c-s1.jsonl");
        let mut was = std::fs::read_to_string(&path).unwrap_or_default();
        was += &format!("{p}\n{r}\n");
        std::fs::write(path, was).unwrap();
    }
    /// `s1` went idle `mins` minutes ago.
    fn idle_for(&self, mins: f64) {
        self.add_session("idle");
        self.app.db.x("UPDATE sessions SET status = 'idle', status_at = ? WHERE id = 's1'", p![ago(mins * 60.0)]).unwrap();
    }
    fn sweep(&self) {
        stall::tick(&self.app).unwrap();
    }
    fn deliveries(&self) -> Vec<Row> {
        self.app.db.q("SELECT * FROM jobs WHERE kind = 'deliver' ORDER BY id", p![]).unwrap()
    }
    fn handled(&self) -> Vec<Value> {
        self.app.db.q("SELECT * FROM events WHERE kind = 'handled' ORDER BY id", p![]).unwrap().iter().map(|e| serde_json::from_str(e.st("data").as_str()).unwrap()).collect()
    }
    fn calls(&self) -> usize {
        std::fs::read_to_string(self.dir.path().join("calls.txt")).unwrap_or_default().matches("has sat idle at its prompt").count()
    }
    fn alert(&self, id: i64) -> Option<Value> {
        dispatch::alerts(&self.app).into_iter().find(|a| a["key"] == format!("stall:{id}"))
    }
    /// The board's last nudge was taken in, and the turn it started ended `mins` ago on `reply`.
    fn next_turn(&self, reply: &str, mins: f64) {
        self.app.db.x("UPDATE jobs SET state = 'done' WHERE kind = 'deliver'", p![]).unwrap();
        self.add_session("working");
        self.turn("[task-board:T1] Board check: carry on", reply, mins + 1.0);
        self.idle_for(mins);
    }
}

fn text(j: &Row) -> String {
    board::job_args(j).st("text")
}

#[test]
fn a_terminal_that_stopped_short_is_nudged_once_to_carry_on_and_it_shows_in_handled_for_you() {
    let b = board(says("stopped_short", "It listed the tests to add and stopped.", "add the parser tests", ""));
    let id = b.new_task(None);
    b.turn("Split the parser.", "I split the parser into two files.\n\nNext I'll add the tests.", 15.0);
    b.idle_for(9.0);
    b.sweep();
    assert_eq!(b.calls(), 0, "not idle after_mins yet");
    b.idle_for(11.0);
    b.sweep();
    let d = b.deliveries();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].s("purpose"), Some(stall::CARRY_ON));
    let t = text(&d[0]);
    assert!(t.starts_with(&format!("[task-board:T{id}] ")), "{t}");
    assert!(t.contains("Carry on now with the next step: add the parser tests."), "{t}");
    let h = b.handled();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0]["by"], "stall");
    assert_eq!(h[0]["verdict"], "stopped_short");
    assert_eq!(h[0]["why"], "It listed the tests to add and stopped.");
    // The same idle turn is read once, and an open nudge holds further reads.
    b.app.db.x("UPDATE jobs SET state = 'done' WHERE kind = 'deliver'", p![]).unwrap();
    b.sweep();
    assert_eq!(b.calls(), 1);
    assert_eq!(b.deliveries().len(), 1);
}

#[test]
fn finished_work_that_was_never_handed_in_is_told_to_submit() {
    let b = board(says("finished", "Tests pass and the branch is pushed.", "", ""));
    let id = b.new_task(None);
    b.turn("Split the parser.", "All done: tests pass and the branch is pushed.", 15.0);
    b.idle_for(12.0);
    b.sweep();
    let d = b.deliveries();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].s("purpose"), Some(stall::SUBMIT));
    assert!(text(&d[0]).contains(&format!("T{id} was never handed in")), "{}", text(&d[0]));
    assert!(text(&d[0]).contains("submit \"<summary>\" --pr-body <file>"));
    assert_eq!(b.handled()[0]["verdict"], "finished");
}

#[test]
fn the_next_idle_turn_reading_the_same_after_a_nudge_raises_an_alert_instead() {
    let b = board(says("stopped_short", "Stopped after the plan again.", "write the code", ""));
    let id = b.new_task(None);
    b.turn("Split the parser.", "Here is the plan.", 20.0);
    b.idle_for(12.0);
    b.sweep();
    assert_eq!(b.deliveries().len(), 1);
    b.next_turn("Here is the plan, again.", 12.0);
    b.sweep();
    assert_eq!(b.deliveries().len(), 1, "no second nudge");
    assert_eq!(b.handled().len(), 1);
    let a = b.alert(id).expect("an alert");
    assert_eq!(a["title"], "Stopped short again");
    // It works again: the alert comes down.
    b.add_session("working");
    b.sweep();
    assert!(b.alert(id).is_none());
}

#[test]
fn a_real_wait_is_left_alone_and_read_once() {
    let b = board(says("waiting", "It waits on CI.", "", ""));
    b.new_task(None);
    b.turn("Push it.", "Pushed; CI is running.", 15.0);
    b.idle_for(12.0);
    b.sweep();
    b.sweep();
    assert_eq!(b.calls(), 1);
    assert!(b.deliveries().is_empty());
    assert!(b.handled().is_empty());
}

#[test]
fn a_buried_question_goes_to_the_screener_and_an_answer_from_the_rules_is_handled() {
    let screened = json!({"verdict": "answered", "answer": "Keep it.", "source": "CLAUDE.md"});
    let b = board_with(says("asked", "It asks about the old endpoint above its summary.", "", "Should I keep the old endpoint?"), Some(screened));
    let id = b.new_task(None);
    b.turn("Split the parser.", "Should I keep the old endpoint?\n\nI split the parser.", 15.0);
    b.idle_for(12.0);
    b.sweep();
    let d = b.deliveries();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].s("purpose"), Some("answer"));
    assert!(text(&d[0]).contains("Keep it."));
    let h = b.handled();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0]["verdict"], "asked");
    assert_eq!(b.task(id).s("status"), Some("working"));
}

#[test]
fn a_buried_question_the_rules_dont_answer_goes_to_the_owner() {
    let b = board(says("asked", "It asks about the old endpoint.", "", "Should I keep the old endpoint?"));
    let id = b.new_task(None);
    b.turn("Split the parser.", "Should I keep the old endpoint?\n\nI split the parser.", 15.0);
    b.idle_for(12.0);
    b.sweep();
    let t = b.task(id);
    assert_eq!(t.s("status"), Some("needs"));
    assert_eq!(t.s("question"), Some("Should I keep the old endpoint?"));
    assert!(b.deliveries().is_empty());
    assert!(b.handled().is_empty(), "it's on Needs you, not handled");
}

#[test]
fn a_reply_ending_on_a_question_a_parked_task_or_a_paused_goal_is_not_read() {
    let b = board(says("stopped_short", "Stopped.", "carry on", ""));
    let g = b.post("/goals", json!({"name": "Parser", "project": "webapp"}))["id"].as_i64().unwrap();
    b.new_task(Some(g));
    b.turn("Split the parser.", "I split it.\n\nShould the cap be 3 or 5?", 15.0);
    b.idle_for(12.0);
    b.sweep();
    assert_eq!(b.calls(), 0, "its question was screened when it stopped");
    b.turn("Go on.", "I split it.", 14.0);
    board::update_goal(&b.app, g, vec![("paused", json!(1))]).unwrap();
    b.sweep();
    assert_eq!(b.calls(), 0, "a paused goal");
    board::update_goal(&b.app, g, vec![("paused", json!(0))]).unwrap();
    b.sweep();
    assert_eq!(b.calls(), 1);
    assert_eq!(b.deliveries().len(), 1);
}

#[test]
fn a_board_started_turn_that_stops_with_nothing_to_wait_for_is_told_to_carry_on_in_handled_for_you() {
    let b = board(says("stopped_short", "Stopped.", "carry on", ""));
    let id = b.new_task(None);
    b.report("hook.prompt", json!({"prompt": format!("[task-board:T{id}] You are picking up “Ship the parser”.")}));
    b.report("hook.stop", json!({"last_message": "I split the parser."}));
    let d = b.deliveries();
    assert_eq!(d.len(), 1);
    assert_eq!(d[0].s("purpose"), Some("carry_on"));
    let h = b.handled();
    assert_eq!(h.len(), 1);
    assert_eq!(h[0]["by"], "stall");
    assert_eq!(h[0]["item"], "turn_end");
    assert_eq!(h[0]["verdict"], "stopped_short");
}

#[test]
fn the_turn_an_idle_nudge_started_gets_no_second_nudge_when_it_ends() {
    let b = board(says("finished", "Tests pass and the branch is pushed.", "", ""));
    let id = b.new_task(None);
    b.turn("Split the parser.", "All done: tests pass and the branch is pushed.", 15.0);
    b.idle_for(12.0);
    b.sweep();
    let d = b.deliveries();
    assert_eq!(d.len(), 1);
    let nudge = text(&d[0]);
    assert!(stall::is_nudge(&nudge), "{nudge}");
    assert!(!stall::is_nudge(&format!("[task-board:T{id}] You are picking up “Ship the parser”.")));
    b.app.db.x("UPDATE jobs SET state = 'done' WHERE kind = 'deliver'", p![]).unwrap();
    b.add_session("working");
    b.report("hook.prompt", json!({"prompt": nudge}));
    b.report("hook.stop", json!({"last_message": "It's handed in once CI is green."}));
    let open = b.app.db.count("SELECT COUNT(*) FROM jobs WHERE kind = 'deliver' AND state IN ('pending','running')", p![]).unwrap();
    assert_eq!(open, 0, "no carry-on right after the idle nudge");
    assert_eq!(b.handled().len(), 1, "only the idle nudge is in Handled for you");
}

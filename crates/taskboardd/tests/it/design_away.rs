//! Terminals and an owner who isn't there. After work hours any task's idle terminal closes, but only
//! once the owner has been away a while: around, they may still be using it (#1449). A design task's
//! also closes inside the hours when the owner has been away past `[limits] idle_close_mins`. A design
//! waiting on approval keeps waiting; one still being worked on starts again only once the owner is
//! back in Midna or Taskboard.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{iso, now_ts, Row, RowExt};
use taskboardd::{board, clock, midna, p, runner};

struct Board {
    app: Arc<App>,
    _dir: tempfile::TempDir,
}

fn new_board() -> Board {
    clock::own_logs();
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    Board { app, _dir: dir }
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    /// Work hours that are closed now, or None when they happen to be open (the test then has nothing to show).
    fn hours_closed(&self) -> Option<()> {
        let h = self.post("/hours", json!({"on": true, "start": "00:00", "end": "00:01", "days": "mon"}));
        (!h["open"].as_bool().unwrap()).then_some(())
    }
    fn task(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    /// A task of `kind` on terminal `s1`, which the board opened for it and which sits at its prompt
    /// (`status`) since `idle_secs` ago.
    fn on_terminal(&self, kind: &str, status: &str, idle_secs: f64) -> i64 {
        let id = self.post("/tasks", json!({"title": "Design the inbox", "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
        self.app
            .db
            .x("UPDATE tasks SET kind = ?, status = 'working', session_id = 's1', started_at = '2026-01-01T00:00:00Z' WHERE id = ?", p![kind, id])
            .unwrap();
        let repo = self._dir.path().join("webapp");
        let s = json!({"id": "s1", "name": "Term s1", "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "idle"}});
        midna::sync(&self.app, &[s], &[]).unwrap();
        // Its status first: a change of status moves `status_at` to now.
        self.app.db.x("UPDATE sessions SET status = ? WHERE id = 's1'", p![status]).unwrap();
        self.app.db.x("UPDATE sessions SET status_at = ? WHERE id = 's1'", p![iso(now_ts() - idle_secs)]).unwrap();
        let opened = board::create_job(&self.app, "agent", json!({}), Some(id), "start", Some(json!({"session": "s1"}))).unwrap();
        self.app.db.x("UPDATE jobs SET state = 'done' WHERE id = ?", p![opened]).unwrap();
        id
    }
    fn waits_for_approval(&self, id: i64) {
        self.app
            .db
            .x(
                "UPDATE tasks SET status = 'needs', needs_reason = 'approval', question = 'Approve the design?', design_approval = ? WHERE id = ?",
                p![json!({"state": "waiting", "round": 1}).to_string(), id],
            )
            .unwrap();
    }
    fn closes(&self, purpose: &str) -> Vec<Row> {
        self.app.db.q("SELECT * FROM jobs WHERE kind = 'close' AND purpose = ? ORDER BY id", p![purpose]).unwrap()
    }
    /// The close went through and the terminal is gone.
    fn closed(&self) {
        self.app.db.x("UPDATE jobs SET state = 'done', updated_at = ? WHERE kind = 'close'", p![taskboardd::util::now_iso()]).unwrap();
        board::session_gone(&self.app, "s1", "other").unwrap();
    }
}

/// The owner gave their last input `mins` ago.
fn away(mins: f64) {
    clock::set_away_now(Some(now_ts() - mins * 60.0));
}

#[test]
fn an_idle_terminal_stays_open_after_hours_until_the_owner_is_away() {
    let b = new_board();
    let Some(()) = b.hours_closed() else { return };
    b.post("/limits", json!({"idle_close_mins": 30}));
    b.on_terminal("code", "idle", 120.0);
    clock::note_input_read(true);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert!(b.closes(board::HOURS_CLOSE).is_empty(), "the owner is around: they may be doing what it asked for");

    away(20.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert!(b.closes(board::HOURS_CLOSE).is_empty(), "away under the idle limit");

    away(31.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert_eq!(b.closes(board::HOURS_CLOSE).len(), 1, "away past the idle limit: it closes, though it only sat idle two minutes");
}

#[test]
fn a_terminal_with_a_question_stays_open_after_hours_until_the_owner_is_away() {
    let b = new_board();
    let Some(()) = b.hours_closed() else { return };
    b.post("/limits", json!({"idle_close_mins": 30}));
    let id = b.on_terminal("code", "idle", 3600.0);
    b.app.db.x("UPDATE tasks SET status = 'needs', needs_reason = 'question', question = '10 or 30 retries?' WHERE id = ?", p![id]).unwrap();
    clock::note_input_read(true);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert!(b.closes(board::HOURS_CLOSE).is_empty(), "the owner is around to answer");

    away(31.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert_eq!(b.closes(board::HOURS_CLOSE).len(), 1);
}

#[test]
fn the_after_hours_close_still_runs_with_the_idle_close_off() {
    let b = new_board();
    let Some(()) = b.hours_closed() else { return };
    b.post("/limits", json!({"idle_close_mins": 0}));
    b.on_terminal("code", "idle", 3600.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert!(b.closes(board::HOURS_CLOSE).is_empty(), "the owner is around");

    away(16.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert_eq!(b.closes(board::HOURS_CLOSE).len(), 1, "0 turns the idle close off, not this one: it closes once they count as away");
}

#[test]
fn where_nothing_can_tell_the_owner_is_away_the_terminals_idle_time_counts() {
    let b = new_board();
    let Some(()) = b.hours_closed() else { return };
    b.post("/limits", json!({"idle_close_mins": 30}));
    b.on_terminal("code", "idle", 31.0 * 60.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert!(b.closes(board::HOURS_CLOSE).is_empty(), "the board just started and hasn't looked yet");

    clock::note_input_read(false);
    b.app.db.x("UPDATE sessions SET status_at = ? WHERE id = 's1'", p![iso(now_ts() - 20.0 * 60.0)]).unwrap();
    runner::close_idle_after_hours(&b.app).unwrap();
    assert!(b.closes(board::HOURS_CLOSE).is_empty(), "idle under the limit");

    b.app.db.x("UPDATE sessions SET status_at = ? WHERE id = 's1'", p![iso(now_ts() - 31.0 * 60.0)]).unwrap();
    runner::close_idle_after_hours(&b.app).unwrap();
    assert_eq!(b.closes(board::HOURS_CLOSE).len(), 1);
}

#[test]
fn a_design_closed_after_hours_starts_again_once_the_owner_is_back() {
    let b = new_board();
    let Some(()) = b.hours_closed() else { return };
    let id = b.on_terminal("design", "idle", 3600.0);
    away(60.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert_eq!(b.closes(board::HOURS_CLOSE).len(), 1, "a design's terminal closes after hours");
    b.closed();
    let t = b.task(id);
    assert_eq!((t.s("status"), t.s("session_id")), (Some("queued"), None));
    assert_eq!(t.st("latest"), "Closed idle after work hours. It starts again from its handoff once you're back in Midna or Taskboard.");

    b.post("/hours", json!({"on": false}));
    assert!(runner::start_queued(&b.app).unwrap().is_empty(), "the hours are open, but the owner isn't back");
    clock::note_seen(now_ts() + 1.0);
    assert_eq!(runner::start_queued(&b.app).unwrap(), vec![id], "the owner is in Midna or Taskboard: it starts again");
}

#[test]
fn a_design_waiting_on_approval_keeps_waiting_when_closed_after_hours() {
    let b = new_board();
    let Some(()) = b.hours_closed() else { return };
    let id = b.on_terminal("design", "needs", 3600.0);
    b.waits_for_approval(id);
    away(60.0);
    runner::close_idle_after_hours(&b.app).unwrap();
    assert_eq!(b.closes(board::HOURS_CLOSE).len(), 1, "its terminal waits on the owner, marked needs: it still closes");
    b.closed();
    let t = b.task(id);
    assert_eq!((t.s("status"), t.s("needs_reason"), t.s("session_id")), (Some("needs"), Some("approval"), None), "still waits for the approval");
    assert_eq!(t.st("latest"), "Closed idle after work hours. It waits for your approval; asking for changes opens it again.");
}

#[test]
fn a_design_terminal_closes_while_the_owner_is_away_and_starts_again_once_back() {
    let b = new_board();
    b.post("/limits", json!({"idle_close_mins": 30}));
    let id = b.on_terminal("design", "idle", 31.0 * 60.0);
    runner::close_design_while_away(&b.app).unwrap();
    assert!(b.closes(board::AWAY_CLOSE).is_empty(), "the owner is around: it stays for their review");

    clock::set_away_now(Some(now_ts() - 20.0 * 60.0));
    runner::close_design_while_away(&b.app).unwrap();
    assert!(b.closes(board::AWAY_CLOSE).is_empty(), "away under the idle limit");

    clock::set_away_now(Some(now_ts() - 31.0 * 60.0));
    runner::close_design_while_away(&b.app).unwrap();
    assert_eq!(b.closes(board::AWAY_CLOSE).len(), 1, "away past the idle limit: it closes");
    b.closed();
    let t = b.task(id);
    assert_eq!(t.s("status"), Some("queued"));
    assert_eq!(t.st("latest"), "Closed idle while you were away. It starts again from its handoff once you're back in Midna or Taskboard.");
    assert!(runner::start_queued(&b.app).unwrap().is_empty(), "the owner is still away");

    clock::set_away_now(None);
    clock::note_seen(now_ts() + 1.0);
    assert_eq!(runner::start_queued(&b.app).unwrap(), vec![id]);
}

#[test]
fn only_design_terminals_close_for_the_owner_being_away() {
    let b = new_board();
    b.post("/limits", json!({"idle_close_mins": 30}));
    b.on_terminal("code", "idle", 31.0 * 60.0);
    clock::set_away_now(Some(now_ts() - 31.0 * 60.0));
    runner::close_design_while_away(&b.app).unwrap();
    assert!(b.closes(board::AWAY_CLOSE).is_empty(), "other tasks have the idle close for that");
}

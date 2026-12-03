//! A task's start job always reaches Midna or ends with a reason on the task: a start the task left
//! behind is dropped rather than handed to Midna or left to block the next start, and a start that
//! sits ready to open without Midna taking it fails and tries again.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{Row, RowExt};
use taskboardd::{board, jobs, p, pressure, runner};

struct Board {
    app: Arc<App>,
    _dir: tempfile::TempDir,
}

fn board_with(unhanded_start: f64) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    cfg.intervals.unhanded_start = unhanded_start;
    cfg.terminals.hold_load_per_core = 1.5;
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let b = Board { app, _dir: dir };
    b.mac(1.0);
    b
}

fn board() -> Board {
    board_with(120.0)
}

impl Board {
    fn mac(&self, load1: f64) {
        pressure::fix_for_tests(&self.app, Some(pressure::Reading { load1, cpus: 12, memory: "normal".into(), from: "mac", ..Default::default() }));
    }
    /// A standalone task (no goal, no lane) the owner pressed Start on, as the app does.
    fn started(&self) -> (i64, i64) {
        let body = json!({"title": "Add logout", "detail": "Do it.", "project": "webapp"});
        let id = api::dispatch(&self.app, "POST", "/tasks", &Query::new(), &body).unwrap()["id"].as_i64().unwrap();
        let from_app: Query = [(api::FROM.to_string(), "app".to_string())].into_iter().collect();
        api::dispatch(&self.app, "POST", &format!("/tasks/T{id}/start"), &from_app, &json!({"mode": "new"}))
            .unwrap_or_else(|e| panic!("Start T{id}: {} {}", e.status, e.message));
        (id, self.task(id).i("start_job").expect("a start job"))
    }
    fn task(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    fn job_state(&self, jid: i64) -> String {
        self.app.db.q1("SELECT state FROM jobs WHERE id = ?", p![jid]).unwrap().unwrap().st("state")
    }
    fn taken_in(&self, id: i64, sid: &str) {
        board::upsert_session(&self.app, sid, vec![("status", json!("working")), ("agent", json!("claude"))]).unwrap();
        self.app.db.tx(|| board::claim(&self.app, &self.task(id), sid, None, None, "Taken", false)).unwrap().unwrap();
    }
    fn expire(&self) {
        self.app.db.tx(|| jobs::expire(&self.app)).unwrap();
    }
    fn log(&self, id: i64) -> Vec<String> {
        self.app.db.q("SELECT text FROM events WHERE task_id = ? ORDER BY id", p![id]).unwrap().iter().map(|r| r.st("text")).collect()
    }
}

#[test]
fn a_start_left_behind_by_a_take_is_dropped_not_opened() {
    let b = board();
    let (id, stale) = b.started();
    b.taken_in(id, "s5");

    assert!(!runner::starting(&b.app, id).unwrap(), "a start the task no longer points at isn't starting it");
    assert!(jobs::take(&b.app).unwrap().is_none(), "Midna isn't given a start that would open a second terminal on the task");
    assert_eq!(b.job_state(stale), "expired");
}

#[test]
fn a_start_left_behind_never_blocks_the_task_starting_again() {
    let b = board();
    let (id, stale) = b.started();
    b.taken_in(id, "s5");

    // What tb move does: the task leaves its terminal and starts again in a new one.
    board::update_task(&b.app, id, vec![("session_id", Value::Null), ("status", json!("queued")), ("start_job", Value::Null)]).unwrap();
    let fresh = b.app.db.tx(|| runner::start_task(&b.app, &b.task(id), "new", None, None, None, None)).expect("no 'already starting' for a stale start");

    let j = jobs::take(&b.app).unwrap().expect("the new start goes to Midna");
    assert_eq!(j.id(), fresh);
    assert_eq!(b.job_state(stale), "expired");
}

#[test]
fn a_start_midna_never_takes_fails_with_its_reason_and_tries_again() {
    let b = board_with(0.0);
    let (id, jid) = b.started();

    b.expire();

    let t = b.task(id);
    assert_eq!(b.job_state(jid), "expired");
    assert_eq!(t.s("status"), Some("queued"));
    assert_eq!(t.i("start_job"), None, "the lost start no longer holds the task");
    assert_eq!(t.st("latest"), "Couldn't start: Midna didn't take its start");
    assert!(t.s("retry_at").is_some(), "it starts again by itself");
    assert!(b.log(id).iter().any(|l| l.starts_with("Couldn't start: Midna didn't take its start")), "{:?}", b.log(id));
    assert!(!runner::starting(&b.app, id).unwrap());
}

#[test]
fn a_start_ready_for_less_than_the_wait_is_left_to_midna() {
    let b = board();
    let (id, jid) = b.started();
    b.expire();
    assert_eq!(b.job_state(jid), "pending");
    assert_eq!(b.task(id).i("start_job"), Some(jid));
}

#[test]
fn a_start_held_on_the_mac_s_load_or_with_midna_down_is_not_lost() {
    let b = board_with(0.0);
    let (id, jid) = b.started();

    b.mac(30.0);
    b.expire();
    assert_eq!(b.job_state(jid), "pending", "it waits on the load, which the task card shows");

    b.mac(1.0);
    b.app.shared.lock().midna_down = true;
    b.expire();
    assert_eq!(b.job_state(jid), "pending", "it waits for Midna to come back");
    assert_eq!(b.task(id).i("start_job"), Some(jid));
}

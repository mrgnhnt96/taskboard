//! The owner's comments on a design reach the agents: the board asks a waiting design's terminal to read
//! them, and `tb design comment` relays each one to the design's notes and the build tasks that follow it.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{self, Row, RowExt};
use taskboardd::{board, design_comments, hours, midna, p, reports};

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
    app.db
        .set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string()))
        .unwrap();
    hours::set(&app, &json!({"on": false})).unwrap();
    Board { app, dir }
}

impl Board {
    fn get(&self, path: &str) -> Value {
        api::dispatch(&self.app, "GET", path, &Query::new(), &json!({})).unwrap_or_else(|e| panic!("GET {path}: {}", e.message))
    }
    fn post(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| (e.status, e.message))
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
    /// A design task in a goal of its own, with a build task waiting on it: a design no build follows can't be handed in.
    fn design(&self, title: &str) -> i64 {
        let g = self.goal();
        let d = self.task(title, json!({"kind": "design", "goal_id": g}));
        self.task("Build it", json!({"goal_id": g}));
        d
    }
    fn goal(&self) -> i64 {
        self.post("/goals", json!({"name": "Onboarding", "project": "webapp"})).unwrap()["id"].as_i64().unwrap()
    }
    fn terminals(&self, ids: &[&str]) {
        let repo = self.dir.path().join("webapp");
        let list: Vec<Value> =
            ids.iter().map(|id| json!({"id": id, "name": format!("Term {id}"), "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "working"}})).collect();
        midna::sync(&self.app, &list, &[]).unwrap();
    }
    /// Design task `d`, taken in s1 with its design (at `url`) attached and handed in.
    fn hand_in(&self, d: i64, url: &str) {
        self.terminals(&["s1"]);
        self.report("tb.take", json!({"task": format!("T{d}")})).unwrap();
        self.report("tb.attach", json!({"url": url, "title": "Onboarding canvas", "kind": "design"})).unwrap();
        self.report("tb.done", json!({"summary": "Three concepts"})).unwrap();
        assert_eq!(self.row(d).st("needs_reason"), "approval");
    }
    /// Moves the start of design `d`'s wait, and every ask to read its comments, `mins` into the past.
    fn age(&self, d: i64, mins: i64) {
        let past = util::iso(util::now_ts() - mins as f64 * 60.0);
        let mut a: Value = serde_json::from_str(&self.row(d).st("design_approval")).unwrap();
        a["since"] = json!(past);
        self.app.db.x("UPDATE tasks SET design_approval = ? WHERE id = ?", p![a.to_string(), d]).unwrap();
        self.app.db.x("UPDATE jobs SET created_at = ? WHERE task_id = ? AND purpose = ?", p![past, d, design_comments::NUDGE]).unwrap();
    }
    fn jobs(&self, id: i64, purpose: &str) -> Vec<Row> {
        self.app.db.q("SELECT state, args FROM jobs WHERE task_id = ? AND purpose = ? ORDER BY id", p![id, purpose]).unwrap()
    }
    fn row(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    fn comment(&self, d: i64, body: Value) -> Result<Value, (u16, String)> {
        self.post(&format!("tasks/T{d}/design/comment"), body)
    }
}

#[test]
fn a_waiting_design_is_asked_to_read_its_comments_every_half_hour() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    b.hand_in(d, "https://claude.ai/artifact/Q717mEz7A2Lq");

    design_comments::tick(&b.app).unwrap();
    assert!(b.jobs(d, design_comments::NUDGE).is_empty(), "not straight after the hand-in");

    b.age(d, 31);
    design_comments::tick(&b.app).unwrap();
    let asks = b.jobs(d, design_comments::NUDGE);
    assert_eq!(asks.len(), 1);
    let text = asks[0].st("args");
    assert!(text.contains("read_comments") && text.contains("https://claude.ai/artifact/Q717mEz7A2Lq") && text.contains("design comment --id"), "{text}");
    design_comments::tick(&b.app).unwrap();
    assert_eq!(b.jobs(d, design_comments::NUDGE).len(), 1, "one ask at a time");

    b.app.db.x("UPDATE jobs SET state = 'done' WHERE task_id = ? AND purpose = ?", p![d, design_comments::NUDGE]).unwrap();
    design_comments::tick(&b.app).unwrap();
    assert_eq!(b.jobs(d, design_comments::NUDGE).len(), 1, "the next waits half an hour after the last");
    b.age(d, 31);
    design_comments::tick(&b.app).unwrap();
    assert_eq!(b.jobs(d, design_comments::NUDGE).len(), 2);
}

#[test]
fn no_ask_for_a_design_whose_comments_the_terminal_cant_read() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    b.hand_in(d, "https://www.figma.com/file/abc");
    b.age(d, 60);
    design_comments::tick(&b.app).unwrap();
    assert!(b.jobs(d, design_comments::NUDGE).is_empty(), "only a claude.ai artifact has comments it can read");

    let shut = b.design("Sketch the footer");
    b.hand_in(shut, "https://claude.ai/artifact/Zz");
    b.age(shut, 60);
    let day = hours::weekday_key(chrono::Datelike::weekday(&chrono::Local::now()).succ().succ());
    hours::set(&b.app, &json!({"on": true, "start": "06:00", "end": "07:00", "days": [day]})).unwrap();
    assert!(!hours::is_open(&b.app));
    design_comments::tick(&b.app).unwrap();
    assert!(b.jobs(shut, design_comments::NUDGE).is_empty(), "not outside the hours");
}

#[test]
fn a_relayed_comment_reaches_the_design_and_its_build_tasks_once() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    let queued = b.task("Build the onboarding", json!({"goal_id": g}));
    let running = b.task("Build the welcome screen", json!({"goal_id": g}));
    let free = b.task("Fix the footer", json!({"goal_id": g, "waits_for": "none"}));
    b.hand_in(d, "https://claude.ai/artifact/Q717mEz7A2Lq");
    b.terminals(&["s1", "s2"]);
    b.app.db.x("UPDATE tasks SET status = 'working', session_id = 's2' WHERE id = ?", p![running]).unwrap();

    let v = b.comment(d, json!({"text": "The header feels heavy", "comment_id": "c1", "anchor": "Hero"})).unwrap();
    assert_eq!((v["relayed"].clone(), v["builds"].clone(), v["sent"].clone()), (json!(true), json!(2), json!(1)), "{v}");
    for id in [d, queued, running] {
        let h = b.get(&format!("tasks/T{id}/handoff")).to_string();
        assert!(h.contains("The header feels heavy") && h.contains("Hero"), "T{id}'s handoff has it: {h}");
    }
    assert!(!b.get(&format!("tasks/T{free}/handoff")).to_string().contains("header feels heavy"), "design-independent work doesn't follow it");
    let sent = b.jobs(running, design_comments::RELAY);
    assert!(sent.len() == 1 && sent[0].st("args").contains("The header feels heavy"), "the running build gets it in its terminal");
    assert!(b.jobs(queued, design_comments::RELAY).is_empty(), "a queued one reads it in its handoff");
    assert_eq!(b.row(d).st("needs_reason"), "approval", "a comment isn't a change request");

    let again = b.comment(d, json!({"text": "The header feels heavy", "comment_id": "c1"})).unwrap();
    assert_eq!(again["relayed"], json!(false), "{again}");
    assert_eq!(b.jobs(running, design_comments::RELAY).len(), 1, "read twice, relayed once");
}

#[test]
fn a_comment_is_relayed_only_to_a_design_task_with_its_words() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    let plain = b.task("Build it", json!({}));
    assert_eq!(b.comment(plain, json!({"text": "Hi", "comment_id": "c1"})).unwrap_err().0, 400);
    assert_eq!(b.comment(d, json!({"text": "  ", "comment_id": "c1"})).unwrap_err().0, 400);
}

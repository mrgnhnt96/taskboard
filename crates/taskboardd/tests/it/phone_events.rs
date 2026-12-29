//! The phones' event stream over a board on disk: what a write sends, and that no phone holds one up.

use std::pin::Pin;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::BodyDataStream;
use futures_util::StreamExt;
use serde_json::{json, Value};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::{board, fields, p, phone_events};

struct Board {
    app: Arc<App>,
    _dir: tempfile::TempDir,
}

impl Drop for Board {
    fn drop(&mut self) {
        self.app.stop();
    }
}

fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let app = App::new(Config::for_tests(dir.path()), false).unwrap();
    let a = app.clone();
    std::thread::spawn(move || phone_events::run(a));
    Board { app, _dir: dir }
}

impl Board {
    fn add(&self, sql: &str, args: Vec<Value>) -> i64 {
        self.app.db.x(sql, args).unwrap();
        let table = sql.split_whitespace().nth(2).unwrap().split('(').next().unwrap();
        self.app.db.val(&format!("SELECT MAX(rowid) FROM {table}"), p![]).unwrap().as_i64().unwrap()
    }
    fn goal(&self, name: &str) -> i64 {
        self.add("INSERT INTO goals(name, project, updated_at) VALUES(?, 'webapp', '2026-12-22T10:00:00Z')", p![name])
    }
    fn task(&self, title: &str, goal: Option<i64>) -> i64 {
        self.add("INSERT INTO tasks(title, project, status, goal_id) VALUES(?, 'webapp', 'planned', ?)", p![title, goal])
    }
    fn set(&self, id: i64, status: &str, latest: &str) {
        board::update_task(&self.app, id, fields!["status" => status, "latest" => latest]).unwrap();
    }
    async fn open(&self, phone: &str, last: Option<&str>) -> Phone {
        self.open_every(phone, last, Duration::from_secs(20)).await
    }
    async fn open_every(&self, phone: &str, last: Option<&str>, quiet: Duration) -> Phone {
        let r = phone_events::respond_every(self.app.clone(), phone.into(), last.map(String::from), quiet).await.unwrap();
        assert_eq!(r.headers()["content-type"], "text/event-stream");
        Phone { body: Box::pin(r.into_body().into_data_stream()), last: String::new() }
    }
}

struct Phone {
    body: Pin<Box<BodyDataStream>>,
    last: String,
}

impl Phone {
    /// The next event, read as docs/PHONE-API.md writes it. None when the stream ended.
    async fn next(&mut self) -> Option<(String, Value)> {
        let bytes = tokio::time::timeout(Duration::from_secs(20), self.body.next()).await.expect("an event in time")?.unwrap();
        let text = String::from_utf8(bytes.to_vec()).unwrap();
        assert!(text.ends_with("\n\n"), "{text:?}");
        if text.starts_with(':') {
            return Some((text.trim_end().into(), Value::Null));
        }
        let field = |k: &str| text.lines().find_map(|l| l.strip_prefix(k)?.strip_prefix(": "));
        if let Some(id) = field("id") {
            self.last = id.into();
        }
        Some((field("event").unwrap().into(), serde_json::from_str(field("data").unwrap()).unwrap()))
    }
    /// Reads on to the first event of this kind that `is` says yes to.
    async fn until(&mut self, event: &str, is: impl Fn(&Value) -> bool) -> Value {
        loop {
            let (e, data) = self.next().await.expect("the stream goes on");
            if e == event && is(&data) {
                return data;
            }
        }
    }
}

fn keys(v: &Value) -> std::collections::BTreeSet<&String> {
    v.as_object().unwrap().keys().collect()
}

/// The first example of `event` in the contract's fixture, as its data.
fn example(event: &str) -> Value {
    let all: Value = serde_json::from_str(include_str!("../../../../docs/phone-api/stream.json")).unwrap();
    let lists = all.as_array().cloned().unwrap_or_else(|| all.as_object().unwrap().values().find_map(|v| v.as_array().cloned()).unwrap());
    let found = lists.iter().flat_map(|s| s["events"].as_array().unwrap()).find(|e| e["event"] == event).unwrap();
    found["data"].clone()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_write_reaches_the_phone_in_the_shape_of_the_contract() {
    let b = new_board();
    let g = b.goal("Dark mode");
    let t = b.task("Pick colours", Some(g));
    let mut phone = b.open("a", None).await;
    let (first, hello) = phone.next().await.unwrap();
    assert_eq!(first, "hello");
    assert_eq!(keys(&hello["mac"]), keys(&example("hello")["mac"]));
    // The history's first event, so what's counted from here on comes after the change below.
    phone.until("mac", |_| true).await;

    b.set(t, "working", "Reading the theme");
    let task = phone.until("task", |_| true).await;
    assert_eq!((&task["task"]["ref"], &task["task"]["status"], &task["task"]["latest"]), (&json!(format!("T{t}")), &json!("working"), &json!("Reading the theme")));
    assert_eq!(task["task"]["goal"], json!({"ref": format!("G{g}"), "name": "Dark mode"}));
    assert_eq!(keys(&task["task"]), keys(&example("task")["task"]));
    let goal = phone.until("goal", |_| true).await;
    assert_eq!((&goal["goal"]["state"], &goal["goal"]["active"], &goal["goal"]["now"][0]["ref"]), (&json!("running"), &json!(1), &json!(format!("T{t}"))));
    assert_eq!(keys(&goal["goal"]), keys(&example("goal")["goal"]));
    assert_eq!(phone.until("mac", |m| m["mac"]["running"]["tasks"] == 1).await["mac"]["running"]["goals"], 1);

    let i = b.add("INSERT INTO issues(title, project, kind, state) VALUES('Logo is blurry', 'webapp', 'bug', 'open')", p![]);
    assert_eq!(keys(&phone.until("issue", |_| true).await["issue"]), keys(&example("issue")["issue"]));
    b.app.db.x("UPDATE issues SET state = 'drop' WHERE id = ?", p![i]).unwrap();
    assert_eq!(phone.until("issue_gone", |_| true).await, json!({"ref": format!("B{i}")}));
    let i = b.add("INSERT INTO ideas(title, project, state) VALUES('Widgets', 'webapp', 'new')", p![]);
    assert_eq!(keys(&phone.until("idea", |_| true).await["idea"]), keys(&example("idea")["idea"]));
    b.app.db.x("DELETE FROM ideas WHERE id = ?", p![i]).unwrap();
    assert_eq!(phone.until("idea_gone", |_| true).await, json!({"ref": format!("I{i}")}));
    let r = b.add("INSERT INTO releases(project, name) VALUES('webapp', 'v1')", p![]);
    assert_eq!(phone.until("releases", |_| true).await, json!({"project": "webapp"}));
    b.app.db.x("DELETE FROM releases WHERE id = ?", p![r]).unwrap();
    assert_eq!(phone.until("releases", |_| true).await, json!({"project": "webapp"}));
    taskboardd::handled::record(&b.app, t, "recheck", "Answered itself", json!({})).unwrap();
    assert_eq!(phone.until("handled", |_| true).await, json!({"project": "webapp"}));
}

#[tokio::test(flavor = "multi_thread")]
async fn what_waits_for_the_owner_comes_and_goes() {
    let b = new_board();
    let t = b.task("Send the card", None);
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    board::update_task(&b.app, t, fields!["status" => "done", "failed" => 1, "finished_at" => "2026-12-22T10:00:00Z"]).unwrap();
    let item = phone.until("needs", |_| true).await["item"].clone();
    assert_eq!((&item["kind"], &item["ref"]), (&json!("failed"), &json!(format!("T{t}"))));
    board::update_task(&b.app, t, fields!["status" => "queued", "failed" => 0]).unwrap();
    assert_eq!(phone.until("needs_gone", |_| true).await, json!({"key": item["key"], "how": "It doesn't need you now.", "at": null}));

    let p = b.add("INSERT INTO goal_plans(project, words, state, created_at, updated_at) VALUES('webapp', 'Email people', 'planning', '2026-12-22T10:00:00Z', '2026-12-22T10:00:00Z')", p![]);
    assert_eq!(keys(&phone.until("goal_plan", |_| true).await["plan"]), keys(&example("goal_plan")["plan"]));
    b.app.db.x("UPDATE goal_plans SET state = 'dropped' WHERE id = ?", p![p]).unwrap();
    assert_eq!(phone.until("goal_plan_gone", |_| true).await, json!({"id": p}));

    let t = b.task("Send the letter", None);
    b.add("INSERT INTO goal_plans(project, words, state, task_id, created_at, updated_at) VALUES('webapp', 'Write people', 'planned', ?, '2026-12-22T10:00:00Z', '2026-12-22T10:00:00Z')", p![t]);
    phone.until("goal_plan", |e| e["plan"]["row"]["status"] == "planned").await;
    board::update_task(&b.app, t, fields!["status" => "queued"]).unwrap();
    phone.until("goal_plan", |e| e["plan"]["row"]["status"] == "queued").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_plan_check_is_told_when_it_starts_and_when_it_ends() {
    let b = new_board();
    let g = b.goal("Dark mode");
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    b.app.db.x("UPDATE goals SET tldr = 'Follows the phone' WHERE id = ?", p![g]).unwrap();
    let before = phone.until("goal", |_| true).await;
    let soon = Duration::from_secs(10);
    let r = b.add("INSERT INTO plan_reviews(goal_id, started_at) VALUES(?, '2026-12-22T10:00:00Z')", p![g]);
    let started = tokio::time::timeout(soon, phone.until("goal", |_| true)).await.expect("it's told that the check started");
    assert_eq!(started, before, "its row is as it was");
    b.app.db.x("UPDATE plan_reviews SET finished_at = '2026-12-22T10:01:00Z', findings = '[]' WHERE id = ?", p![r]).unwrap();
    let ended = tokio::time::timeout(soon, phone.until("goal", |_| true)).await.expect("it's told that the check ended");
    assert_eq!(ended, before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_wave_that_changes_on_its_own_tells_the_goals_page() {
    let b = new_board();
    let g = b.goal("Dark mode");
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    let soon = Duration::from_secs(10);
    let w = b.add("INSERT INTO goal_waves(goal_id, wave, name) VALUES(?, 2, 'Colours')", p![g]);
    tokio::time::timeout(soon, phone.until("goal", |_| true)).await.expect("it's told of the wave");
    b.app.db.x("UPDATE goal_waves SET name = 'Palette' WHERE rowid = ?", p![w]).unwrap();
    tokio::time::timeout(soon, phone.until("goal", |_| true)).await.expect("it's told of the new name");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_task_that_changes_group_without_a_write_of_its_own_is_told() {
    let b = new_board();
    let g = b.goal("Dark mode");
    let (broke, asks) = (b.task("Pick colours", Some(g)), b.task("Pick a page", Some(g)));
    board::update_task(&b.app, broke, fields!["wave" => 1, "status" => "done", "failed" => 1, "finished_at" => "2026-12-22T10:00:00Z"]).unwrap();
    board::update_task(&b.app, asks, fields!["wave" => 1, "status" => "needs", "needs_reason" => "question"]).unwrap();
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    let soon = Duration::from_secs(10);
    b.add("INSERT INTO goal_waves(goal_id, wave, released_at) VALUES(?, 1, '2026-12-22T11:00:00Z')", p![g]);
    let task = tokio::time::timeout(soon, phone.until("task", |_| true)).await.expect("its goal went on without it");
    assert_eq!((&task["task"]["ref"], &task["task"]["group"]), (&json!(format!("T{broke}")), &json!("done")));

    taskboardd::held::hold_words(&b.app, asks, "Morgan's answer: Cart", "Cart", "“Cart”", &[], "2999-01-04T09:00").unwrap();
    let goal = tokio::time::timeout(soon, phone.until("goal", |d| d["goal"]["counts"]["waiting"] == 1)).await.expect("its answer waits for morning");
    assert_eq!(goal["goal"]["counts"], json!({"needs": 0, "stuck": 0, "working": 0, "waiting": 1, "done": 1}));
}

#[tokio::test(flavor = "multi_thread")]
async fn an_answer_held_for_work_hours_is_told() {
    let b = new_board();
    let t = b.task("Pick a page", None);
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    taskboardd::held::hold_words(&b.app, t, "Morgan's answer: Cart", "Cart", "“Cart”", &[], "2999-01-04T09:00").unwrap();
    let soon = Duration::from_secs(10);
    assert_eq!(tokio::time::timeout(soon, phone.until("held", |_| true)).await.expect("held"), json!({}));
    b.app.db.tx(|| taskboardd::held::cancel(&b.app, t, "it was taken back")).unwrap();
    assert_eq!(tokio::time::timeout(soon, phone.until("held", |_| true)).await.expect("gone"), json!({}));
}

#[tokio::test(flavor = "multi_thread")]
async fn deleted_archived_and_moved_things_are_told() {
    let b = new_board();
    let (from, to) = (b.goal("From"), b.goal("To"));
    let t = b.task("Moves", Some(from));
    let h = b.add("INSERT INTO tasks(title, project, status, kind, goal_id) VALUES('Sign it', 'webapp', 'planned', 'human', ?)", p![from]);
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    b.app.db.x("UPDATE tasks SET goal_id = ? WHERE id = ?", p![to, t]).unwrap();
    phone.until("goal", |d| d["goal"]["ref"] == format!("G{from}") && d["goal"]["total"] == 1).await;
    phone.until("goal", |d| d["goal"]["ref"] == format!("G{to}") && d["goal"]["total"] == 1).await;
    b.app.db.x("DELETE FROM tasks WHERE id = ?", p![h]).unwrap();
    assert_eq!(phone.until("task_gone", |_| true).await, json!({"ref": format!("H{h}")}));
    phone.until("goal", |d| d["goal"]["ref"] == format!("G{from}") && d["goal"]["total"] == 0).await;
    b.app.db.x("UPDATE goals SET archived = 1 WHERE id = ?", p![from]).unwrap();
    assert_eq!(phone.until("goal_gone", |_| true).await, json!({"ref": format!("G{from}")}));
}

#[tokio::test(flavor = "multi_thread")]
async fn changes_close_together_come_once_and_unchanged_rows_not_at_all() {
    let b = new_board();
    let t = b.task("Busy", None);
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    b.app.db.tx(|| {
        (0..20).for_each(|n| b.set(t, "planned", &format!("Step {n}")));
        Ok(())
    }).unwrap();
    assert_eq!(phone.until("task", |_| true).await["task"]["latest"], "Step 19");
    // A write to a column no phone shows, then one it does: only the second is told.
    b.app.db.x("UPDATE tasks SET summary = 'x' WHERE id = ?", p![t]).unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    b.app.db.x("UPDATE tasks SET latest = 'Next' WHERE id = ?", p![t]).unwrap();
    let (event, data) = phone.next().await.unwrap();
    assert_eq!((event.as_str(), &data["task"]["latest"]), ("task", &json!("Next")));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_dropped_phone_catches_up_and_an_untracked_gap_resets_it() {
    let b = new_board();
    let t = b.task("Goes on", None);
    let mut phone = b.open("a", None).await;
    phone.until("mac", |_| true).await;
    let last = phone.last.clone();
    drop(phone);
    b.set(t, "planned", "While away");
    let mut phone = b.open("a", Some(&last)).await;
    assert_eq!(phone.next().await.unwrap().0, "hello");
    assert_eq!(phone.until("task", |_| true).await["task"]["latest"], "While away");
    // One write too big for the write log: what it changed isn't known, so every phone starts over.
    b.app.db.tx(|| {
        (0..300).for_each(|n| _ = b.task(&format!("Bulk {n}"), None));
        Ok(())
    }).unwrap();
    while phone.next().await.is_some() {}
    let last = phone.last.clone();
    let mut phone = b.open("a", Some(&last)).await;
    assert_eq!(phone.next().await.unwrap().0, "hello");
    assert_eq!(phone.next().await.unwrap(), ("reset".into(), json!({})));
    b.set(t, "planned", "And on");
    phone.until("task", |d| d["task"]["latest"] == "And on").await;
}

#[tokio::test(flavor = "multi_thread")]
async fn many_phones_all_hear_it_and_stuck_ones_hold_up_no_write() {
    let b = new_board();
    let tasks: Vec<i64> = (0..60).map(|n| b.task(&format!("Task {n}"), None)).collect();
    let mut stuck = vec![];
    for n in 0..20 {
        stuck.push(b.open(&format!("stuck{n}"), None).await);
    }
    let mut readers = vec![];
    for n in 0..40 {
        let mut phone = b.open(&format!("phone{n}"), None).await;
        let last = *tasks.last().unwrap();
        readers.push(tokio::spawn(async move {
            let mut ids = vec![];
            loop {
                let (_, data) = phone.next().await.expect("a phone that reads is never let go");
                ids.push(phone.last.clone());
                if data["task"]["ref"] == format!("T{last}") && data["task"]["latest"] == "Round 7" {
                    return ids;
                }
            }
        }));
    }
    let app = b.app.clone();
    let slowest = tokio::task::spawn_blocking(move || {
        let mut slowest = Duration::ZERO;
        for round in 0..8 {
            for t in &tasks {
                let asked = Instant::now();
                board::update_task(&app, *t, fields!["latest" => format!("Round {round}")]).unwrap();
                slowest = slowest.max(asked.elapsed());
            }
            std::thread::sleep(Duration::from_millis(400));
        }
        slowest
    })
    .await
    .unwrap();
    assert!(slowest < Duration::from_secs(2), "a write took {slowest:?}");
    let mut heard = vec![];
    for r in readers {
        heard.push(r.await.unwrap());
    }
    let common = heard.iter().map(|h| h.len()).min().unwrap();
    assert!(common > 256, "{common} events");
    assert!(heard.iter().all(|h| h[h.len() - 200..] == heard[0][heard[0].len() - 200..]), "each phone gets the same events in the same order");
    // The stuck ones were let go: what was queued, then the end.
    for mut phone in stuck {
        while phone.next().await.is_some() {}
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_quiet_stream_is_kept_alive_and_ends_with_the_board() {
    let b = new_board();
    let mut phone = b.open_every("a", None, Duration::from_millis(50)).await;
    phone.until(": keepalive", |_| true).await;
    phone.until(": keepalive", |_| true).await;
    b.app.phones.remove("a");
    phone.until("removed", |d| *d == json!({})).await;
    assert_eq!(phone.next().await, None);
    let mut phone = b.open("a", None).await;
    b.app.stop();
    while phone.next().await.is_some() {}
}

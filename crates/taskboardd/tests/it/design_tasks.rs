//! Design tasks (`tb task new --kind design`): a task whose work is a design. It ends with its
//! design attached instead of a PR, and in a goal its build tasks wait for it.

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
    /// The owner says `prompt` in terminal s1.
    fn said(&self, prompt: &str) {
        self.report("hook.prompt", json!({"prompt": prompt})).unwrap();
    }
    /// A call from the agent in terminal s1 (as tb makes it), checked against the owner's prompts there.
    fn tb_post(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        let mut body = body;
        body["by_session"] = json!("s1");
        self.post(path, body)
    }
    /// Design task `d`, taken in s1 with its design attached and handed in.
    fn hand_in(&self, d: i64) -> Value {
        self.take(d);
        self.report("tb.attach", json!({"url": "https://claude.ai/design/abc", "title": "Onboarding canvas", "kind": "design"})).unwrap();
        self.report("tb.done", json!({"summary": "Three concepts"})).unwrap()
    }
    fn approval(&self, id: i64) -> Value {
        self.get(&format!("tasks/T{id}"))["design_approval"].clone()
    }
    fn jobs(&self, id: i64, purpose: &str) -> Vec<String> {
        let rows: Vec<Row> = self.app.db.q("SELECT args FROM jobs WHERE task_id = ? AND purpose = ? ORDER BY id", p![id, purpose]).unwrap();
        rows.iter().map(|r| r.st("args")).collect()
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
    fn take(&self, id: i64) {
        let repo = self.dir.path().join("webapp");
        midna::sync(&self.app, &[json!({"id": "s1", "name": "Term", "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "working"}})], &[])
            .unwrap();
        self.report("tb.take", json!({"task": format!("T{id}")})).unwrap();
    }
    fn row(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    fn kind(&self, id: i64) -> Value {
        self.get(&format!("tasks/T{id}"))["kind"].clone()
    }
    fn waits(&self, id: i64) -> Vec<i64> {
        self.row(id).s("waits_for").map(|s| serde_json::from_str(s).unwrap()).unwrap_or_default()
    }
}

#[test]
fn kind_is_set_on_create_and_with_set_and_shows_in_the_list() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    let n = b.task("Build the onboarding", json!({}));
    assert_eq!((b.kind(d), b.kind(n)), (json!("design"), json!("agent")));
    assert_eq!(b.row(d).i("ships_pr"), Some(0), "a design ends without a PR");

    let list = b.get("tasks");
    let kinds: Vec<(i64, Value)> = list["tasks"].as_array().unwrap().iter().map(|t| (t["id"].as_i64().unwrap(), t["kind"].clone())).collect();
    assert!(kinds.contains(&(d, json!("design"))) && kinds.contains(&(n, json!("agent"))), "{kinds:?}");

    let g = b.goal();
    b.post(&format!("tasks/{n}"), json!({"kind": "design", "goal_id": g})).unwrap();
    assert_eq!((b.kind(n), b.row(n).i("ships_pr")), (json!("design"), Some(0)));
    // Taking the design kind away skips its approval, so it's the owner's call (here, from the app).
    b.app_post(&format!("tasks/{n}"), json!({"kind": "none"})).unwrap();
    assert_eq!((b.kind(n), b.row(n).i("ships_pr")), (json!("agent"), None), "back to none, it ends as its project does");

    let (code, why) = b.post(&format!("tasks/{n}"), json!({"kind": "human"})).unwrap_err();
    assert_eq!(code, 400, "{why}");
    let (code, why) = b.post("/tasks", json!({"title": "X", "project": "webapp", "kind": "mockup"})).unwrap_err();
    assert_eq!(code, 400, "{why}");
}

#[test]
fn a_design_tasks_handoff_says_its_build_is_a_separate_task() {
    let b = new_board();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": b.goal(), "detail": "Build only after approval."}));
    let h = taskboardd::handoff::build(&b.app, d).unwrap();
    assert!(h.contains("It never builds the feature, before or after approval: the build is a separate task"), "{h}");
    assert!(h.contains("that's the build task's work, not this terminal's") && h.contains("under design/ or designs/"), "{h}");
    let n = b.task("Build the onboarding", json!({"ships_pr": false}));
    assert!(!taskboardd::handoff::build(&b.app, n).unwrap().contains("It's a design task"), "only a design task's handoff says so");
}

#[test]
fn a_design_task_submits_with_its_design_attached_and_no_pr() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    b.take(d);
    let (code, why) = b.report("tb.done", json!({"summary": "Three concepts"})).unwrap_err();
    assert_eq!(code, 409, "{why}");
    assert!(why.contains("tb attach <link> --kind design"), "says how to attach it: {why}");
    assert_eq!(b.row(d).st("status"), "working");

    // A doc isn't the design.
    b.report("tb.attach", json!({"url": "https://example.com/notes", "title": "Notes", "kind": "doc"})).unwrap();
    assert_eq!(b.report("tb.done", json!({"summary": "Three concepts"})).unwrap_err().0, 409);

    b.report("tb.attach", json!({"url": "https://claude.ai/design/abc", "title": "Onboarding canvas", "kind": "design"})).unwrap();
    b.report("tb.done", json!({"summary": "Three concepts"})).unwrap();
    assert_eq!(b.row(d).st("status"), "needs", "it waits for the owner's approval");
    b.app_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap();
    assert_eq!(b.row(d).st("status"), "done");
    let texts: Vec<Row> = b.app.db.q("SELECT text FROM events WHERE task_id = ? ORDER BY id", p![d]).unwrap();
    assert!(texts.iter().any(|e| e.s("text") == Some("Design: Onboarding canvas https://claude.ai/design/abc")), "the design shows on the task");
}

#[test]
fn a_design_no_build_task_waits_for_is_never_handed_in() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    b.task("Fix the footer", json!({"goal_id": g, "waits_for": "none"}));
    b.take(d);
    b.report("tb.attach", json!({"url": "https://claude.ai/design/abc", "title": "Onboarding canvas", "kind": "design"})).unwrap();
    let (code, why) = b.report("tb.done", json!({"summary": "Three concepts"})).unwrap_err();
    assert_eq!(code, 409, "{why}");
    assert!(why.contains(&format!("No build task waits for T{d}")) && why.contains(&format!("--goal G{g}")), "says how to add the build: {why}");
    assert_eq!((b.row(d).st("status"), b.approval(d)), ("working".to_string(), Value::Null), "nothing waits for approval");

    // Skipping approval doesn't skip the build.
    b.app.db.x("UPDATE tasks SET design_skip = 1 WHERE id = ?", p![d]).unwrap();
    assert_eq!(b.report("tb.done", json!({"summary": "Three concepts"})).unwrap_err().0, 409);
    b.app.db.x("UPDATE tasks SET design_skip = 0 WHERE id = ?", p![d]).unwrap();

    // A task that waits for it through another task is a build that follows it.
    let first = b.task("Build the onboarding API", json!({"goal_id": g, "waits_for": "none"}));
    let then = b.task("Build the onboarding screens", json!({"goal_id": g, "waits_for": [first]}));
    assert_eq!(b.report("tb.done", json!({"summary": "Three concepts"})).unwrap_err().0, 409, "neither waits for the design yet");
    b.post(&format!("tasks/T{first}"), json!({"waits_for": [d]})).unwrap();
    assert_eq!(b.waits(then), [first]);
    b.report("tb.done", json!({"summary": "Three concepts"})).unwrap();
    assert_eq!(b.row(d).st("status"), "needs", "it waits for the owner's approval");

    // Its build stopped waiting before the approval: the approval stands, the hand-in goes back to the terminal.
    b.app.db.x("UPDATE tasks SET waits_for = NULL WHERE id = ?", p![first]).unwrap();
    b.app_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap();
    assert_eq!((b.row(d).st("status"), b.approval(d)["state"].clone()), ("working".to_string(), json!("approved")));
    let sent = b.jobs(d, "design_changes");
    assert!(sent.iter().any(|j| j.contains("No build task waits for")), "{sent:?}");
}

#[test]
fn build_tasks_in_a_goal_wait_for_its_design_unless_told_otherwise() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    assert!(b.waits(d).is_empty(), "the design itself waits for nothing");

    let build = b.task("Build the onboarding", json!({"goal_id": g}));
    assert_eq!(b.waits(build), [d]);
    let free = b.task("Fix the footer", json!({"goal_id": g, "waits_for": "none"}));
    assert!(b.waits(free).is_empty(), "waits_for none opts out");

    // Moved into the goal, a task waits for the design too.
    let moved = b.task("Copy for the onboarding", json!({}));
    b.post(&format!("tasks/{moved}"), json!({"goal_id": g})).unwrap();
    assert_eq!(b.waits(moved), [d]);

    // Once the design is done, new build tasks don't wait for it.
    b.app.db.x("UPDATE tasks SET status = 'done' WHERE id = ?", p![d]).unwrap();
    let later = b.task("Polish the onboarding", json!({"goal_id": g}));
    assert!(b.waits(later).is_empty());
}

#[test]
fn a_handed_in_design_waits_for_approval_and_its_build_tasks_wait_with_it() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    let build = b.task("Build the onboarding", json!({"goal_id": g}));
    let free = b.task("Fix the footer", json!({"goal_id": g, "waits_for": "none"}));
    assert_eq!(b.approval(d), Value::Null, "nothing to show before it's handed in");
    assert_eq!(b.approval(build), Value::Null, "a build task has no approval");

    let v = b.hand_in(d);
    assert_eq!(v["design_approval"], json!(true), "{v}");
    assert!(v["message"].as_str().unwrap().contains("approval"), "{v}");
    let t = b.row(d);
    assert_eq!((t.st("status"), t.st("needs_reason")), ("needs".to_string(), "approval".to_string()), "a Needs you item, not done");
    assert_eq!(t.s("session_id"), Some("s1"), "it keeps its terminal");
    let a = b.approval(d);
    assert_eq!((a["state"].clone(), a["round"].clone()), (json!("waiting"), json!(1)), "{a}");
    assert_eq!(b.waits(build), [d], "the build waits for the approval, not the hand-in");
    assert_ne!(b.row(build).st("status"), "working");
    assert!(b.waits(free).is_empty(), "design-independent work isn't held");
    assert_eq!(b.report("tb.done", json!({"summary": "Again"})).unwrap_err().0, 409, "handed in once is enough");

    b.app_post(&format!("tasks/T{d}/design/approve"), json!({"note": "Keep the blue header"})).unwrap();
    assert_eq!(b.row(d).st("status"), "done");
    assert_eq!(b.approval(d)["state"], json!("approved"));
    let notes = b.get(&format!("tasks/T{build}/handoff"));
    assert!(notes.to_string().contains("Keep the blue header"), "the note reaches the build's handoff: {notes}");
}

#[test]
fn changes_go_back_to_the_design_terminal_which_hands_in_again() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    b.hand_in(d);
    let (code, why) = b.app_post(&format!("tasks/T{d}/design/changes"), json!({})).unwrap_err();
    assert_eq!(code, 400, "a change request says what to change: {why}");

    b.app_post(&format!("tasks/T{d}/design/changes"), json!({"note": "Bigger buttons"})).unwrap();
    let t = b.row(d);
    assert_eq!((t.st("status"), t.s("session_id")), ("working".to_string(), Some("s1")), "the same task, in the same terminal");
    assert_eq!(b.approval(d)["state"], json!("changes"));
    let sent = b.jobs(d, "design_changes");
    assert!(sent.len() == 1 && sent[0].contains("Bigger buttons"), "{sent:?}");
    assert_eq!(b.app_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap_err().0, 409, "nothing waits for approval now");

    b.report("tb.done", json!({"summary": "Bigger buttons"})).unwrap();
    let a = b.approval(d);
    assert_eq!((a["state"].clone(), a["round"].clone()), (json!("waiting"), json!(2)), "{a}");
    assert_eq!(b.row(d).st("status"), "needs");
}

#[test]
fn approval_from_a_terminal_takes_the_owners_word() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    b.hand_in(d);
    let (code, why) = b.post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap_err();
    assert_eq!(code, 403, "no terminal and not the app: {why}");
    b.said("looks fine, what's next?");
    let (code, why) = b.tb_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap_err();
    assert_eq!(code, 403, "{why}");
    assert!(why.contains("approve T"), "says what the owner would say: {why}");
    assert_eq!(b.row(d).st("status"), "needs", "nothing changed");

    b.said(&format!("approve T{d}"));
    b.tb_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap();
    assert_eq!(b.row(d).st("status"), "done");
}

#[test]
fn withdrawing_a_designs_approval_never_records_it() {
    let b = new_board();
    let d = b.design("Sketch the onboarding");
    b.hand_in(d);
    b.said("what's next?");
    let (code, why) = b.report("tb.withdraw", json!({"why": "Morgan approved it here"})).unwrap_err();
    assert_eq!(code, 409, "{why}");
    assert!(why.contains(&format!("tb design approve T{d}")), "points to tb design approve: {why}");
    assert_eq!((b.row(d).st("status"), b.approval(d)["state"].clone()), ("needs".to_string(), json!("waiting")), "nothing changed");

    // The owner's latest prompt approves it (with a slip of the keys): the withdraw records it as tb design approve does.
    b.said("a\\approved");
    let v = b.report("tb.withdraw", json!({"why": "Morgan approved it here"})).unwrap();
    assert_eq!(v["design_approved"], json!(true), "{v}");
    assert!(v["message"].as_str().unwrap().contains("tb design approve"), "{v}");
    assert_eq!((b.row(d).st("status"), b.approval(d)["state"].clone()), ("done".to_string(), json!("approved")));

    // Asked for approval with tb question before handing it in: no withdraw stands in for the approval.
    let e = b.design("Sketch the settings");
    b.take(e);
    b.report("tb.question", json!({"text": "Round 3 is up. Approve it to build, or leave more notes?"})).unwrap();
    assert_eq!(b.row(e).st("needs_reason"), "question");
    let (code, why) = b.report("tb.withdraw", json!({"why": "Answered in the terminal"})).unwrap_err();
    assert_eq!(code, 409, "{why}");
    assert!(why.contains("tb submit") && why.contains(&format!("tb design approve T{e}")), "{why}");
    assert_eq!(b.row(e).st("status"), "needs", "nothing changed");

    // Any other question on a design task withdraws as before.
    b.said("Morgan here: go with the cards");
    let f = b.design("Sketch the footer");
    b.take(f);
    b.report("tb.question", json!({"text": "Cards or a list?"})).unwrap();
    b.report("tb.withdraw", json!({"why": "Cards, said in the terminal"})).unwrap();
    assert_eq!(b.row(f).st("status"), "working");
}

#[test]
fn skipping_approval_takes_the_owners_word_and_then_a_hand_in_finishes() {
    let b = new_board();
    let (code, why) = b.tb_post("tasks", json!({"title": "Sketch", "project": "webapp", "kind": "design", "skip_approval": true})).unwrap_err();
    assert_eq!(code, 403, "{why}");
    let d = b.design("Sketch the onboarding");
    let (code, why) = b.tb_post(&format!("tasks/T{d}"), json!({"skip_approval": true})).unwrap_err();
    assert_eq!(code, 403, "{why}");
    assert_eq!(b.row(d).i0("design_skip"), 0);
    let plain = b.task("Fix the footer", json!({}));
    assert_eq!(b.app_post(&format!("tasks/T{plain}"), json!({"skip_approval": true})).unwrap_err().0, 400, "only a design skips approval");

    b.said(&format!("skip the approval for T{d}"));
    b.tb_post(&format!("tasks/T{d}"), json!({"skip_approval": true})).unwrap();
    assert_eq!(b.row(d).i0("design_skip"), 1);
    b.hand_in(d);
    assert_eq!(b.row(d).st("status"), "done", "a skipped approval finishes on hand-in");

    // A goal's skip covers its designs, on the owner's word for that goal.
    let g = b.goal();
    let (code, why) = b.tb_post(&format!("goals/G{g}"), json!({"skip_approval": true})).unwrap_err();
    assert_eq!(code, 403, "a task's skip isn't the goal's: {why}");
    b.said(&format!("skip design approval for G{g}"));
    b.tb_post(&format!("goals/G{g}"), json!({"skip_approval": true})).unwrap();
    let d2 = b.task("Sketch the settings", json!({"kind": "design", "goal_id": g}));
    b.task("Build the settings", json!({"goal_id": g}));
    b.hand_in(d2);
    assert_eq!(b.row(d2).st("status"), "done");
}

#[test]
fn changing_an_unapproved_designs_kind_takes_the_owners_word() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    let build = b.task("Build the onboarding", json!({"goal_id": g}));
    for kind in ["none", "research"] {
        let (code, why) = b.tb_post(&format!("tasks/T{d}"), json!({"kind": kind})).unwrap_err();
        assert_eq!(code, 403, "{kind}: {why}");
        assert!(why.contains(&format!("skip the design approval for T{d}")), "says what the owner would say: {why}");
    }
    assert_eq!(b.post(&format!("tasks/T{d}"), json!({"kind": null})).unwrap_err().0, 403, "no terminal and not the app");
    assert_eq!(b.kind(d), json!("design"), "nothing changed");
    b.tb_post(&format!("tasks/T{d}"), json!({"kind": "design", "title": "Sketch it"})).unwrap();

    // Handed in, it waits for the owner: even their word doesn't take the kind away then.
    b.hand_in(d);
    b.said(&format!("skip the approval for T{d}"));
    let (code, why) = b.tb_post(&format!("tasks/T{d}"), json!({"kind": "none"})).unwrap_err();
    assert_eq!(code, 409, "{why}");
    assert!(why.contains("approve it or ask for changes first"), "{why}");
    assert_eq!(b.app_post(&format!("tasks/T{d}"), json!({"kind": "none"})).unwrap_err().0, 409, "nor from the app");
    assert_eq!((b.kind(d), b.row(d).st("status")), (json!("design"), "needs".to_string()));

    // Sent back for changes, the owner's word lets it go; its build still waits for it to finish.
    b.app_post(&format!("tasks/T{d}/design/changes"), json!({"note": "Not a design after all"})).unwrap();
    b.tb_post(&format!("tasks/T{d}"), json!({"kind": "none"})).unwrap();
    assert_eq!(b.kind(d), json!("agent"));
    assert_eq!(b.waits(build), [d]);

    // An approved design, or one that skips approval, changes kind freely.
    let done = b.design("Sketch the settings");
    b.app.db.x("UPDATE tasks SET status = 'done' WHERE id = ?", p![done]).unwrap();
    b.post(&format!("tasks/T{done}"), json!({"kind": "research"})).unwrap();
    let skip = b.design("Sketch the footer");
    b.app.db.x("UPDATE tasks SET design_skip = 1 WHERE id = ?", p![skip]).unwrap();
    b.post(&format!("tasks/T{skip}"), json!({"kind": "none"})).unwrap();
    assert_eq!((b.kind(done), b.kind(skip)), (json!("research"), json!("agent")));
}

#[test]
fn a_design_task_is_never_made_without_a_goal() {
    let b = new_board();
    let goalless = |r: Result<Value, (u16, String)>| {
        let (code, why) = r.unwrap_err();
        assert_eq!(code, 400, "{why}");
        assert!(why.contains("needs a goal") && why.contains("tb goal new"), "says to make the goal first: {why}");
    };
    // From the app or an older tb: no goal, no design task.
    goalless(b.post("/tasks", json!({"title": "Sketch the onboarding", "project": "webapp", "kind": "design"})));
    // tb task new, on its own and --here.
    goalless(b.report("tb.new_task", json!({"title": "Sketch the onboarding", "project": "webapp", "kind": "design", "est": "1h"})));
    goalless(b.report("tb.new_task", json!({"title": "Sketch the onboarding", "kind": "design", "here": true, "est": "1h"})));
    let none: Vec<Row> = b.app.db.q("SELECT id FROM tasks WHERE kind = 'design'", p![]).unwrap();
    assert!(none.is_empty(), "nothing was made");

    // In a goal it's made, and its build task waits for it there.
    let g = b.goal();
    let v = b.report("tb.new_task", json!({"title": "Sketch the onboarding", "kind": "design", "goal": format!("G{g}"), "est": "1h"})).unwrap();
    let d: i64 = v["created"][0].as_str().unwrap().trim_start_matches('T').parse().unwrap();
    assert_eq!((b.kind(d), b.row(d).i("goal_id")), (json!("design"), Some(g)));
    let build = b.task("Build the onboarding", json!({"goal_id": g}));
    assert_eq!(b.waits(build), [d]);

    // tb task set: a goalless task isn't made a design, and a design isn't moved out of its goal.
    let plain = b.task("Fix the footer", json!({}));
    goalless(b.app_post(&format!("tasks/T{plain}"), json!({"kind": "design"})));
    assert_eq!(b.kind(plain), json!("agent"));
    goalless(b.app_post(&format!("tasks/T{d}"), json!({"goal_id": null})));
    assert_eq!(b.row(d).i("goal_id"), Some(g));
    // Moved into a goal as it's made a design, it's let through.
    b.app_post(&format!("tasks/T{plain}"), json!({"kind": "design", "goal_id": g})).unwrap();
    assert_eq!(b.kind(plain), json!("design"));
    // A finished design keeps its history: moving it isn't refused.
    b.app.db.x("UPDATE tasks SET status = 'done' WHERE id = ?", p![d]).unwrap();
    b.app_post(&format!("tasks/T{d}"), json!({"goal_id": null})).unwrap();
}

impl Board {
    /// Design task `d`, taken in s1 with version `v` of its design attached and handed in.
    fn hand_in_version(&self, d: i64, v: &str) {
        self.take(d);
        self.report("tb.attach", json!({"url": "https://claude.ai/design/abc", "title": "Onboarding canvas", "kind": "design", "version": v})).unwrap();
        self.report("tb.done", json!({"summary": "Concepts"})).unwrap();
    }
    fn built(&self, id: i64) -> Value {
        self.get(&format!("tasks/T{id}"))["design_built"].clone()
    }
    fn outdated_alert(&self, id: i64) -> Option<Value> {
        taskboardd::dispatch::alerts(&self.app).into_iter().find(|a| a["key"] == format!("design-outdated:T{id}"))
    }
}

#[test]
fn a_version_goes_only_with_a_design() {
    let b = new_board();
    let n = b.task("Build the onboarding", json!({}));
    b.take(n);
    let (code, why) = b.report("tb.attach", json!({"url": "https://example.com/notes", "title": "Notes", "kind": "doc", "version": "v1"})).unwrap_err();
    assert_eq!(code, 400, "{why}");
    let v = b.report("tb.attach", json!({"url": "https://example.com/canvas", "title": "Canvas", "kind": "design", "version": " v1 "})).unwrap();
    assert_eq!(v["attachment"]["version"], json!("v1"), "{v}");
    // The same link again with a new version: the attachment names the new one.
    b.report("tb.attach", json!({"url": "https://example.com/canvas", "kind": "design", "version": "v2"})).unwrap();
    let atts = b.get(&format!("tasks/T{n}"))["attachments"].clone();
    assert!(atts.to_string().contains("\"version\":\"v2\""), "{atts}");
}

#[test]
fn approval_pins_the_version_builds_record_it_and_a_later_one_flags_them() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    let build = b.task("Build the onboarding", json!({"goal_id": g}));
    let later = b.task("Build the welcome screen", json!({"goal_id": g}));
    let free = b.task("Fix the footer", json!({"goal_id": g, "waits_for": "none"}));

    b.hand_in_version(d, "v1");
    b.app_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap();
    assert_eq!(b.approval(d)["state"], json!("approved"));
    assert_eq!(b.row(d).s("design_approval").map(|s| serde_json::from_str::<Value>(s).unwrap()["version"].clone()), Some(json!("v1")), "approval pins it");

    // A build that starts records the pinned version; design-independent work records none.
    b.take(build);
    let built = b.built(build);
    assert_eq!(built["from"], json!([{"design": format!("T{d}"), "version": "v1"}]), "{built}");
    assert!(built["outdated"].is_null(), "{built}");
    b.app.db.x("UPDATE tasks SET status = 'done', finished_at = '2026-12-01T10:00:00Z' WHERE id = ?", p![build]).unwrap();
    b.take(free);
    assert_eq!(b.built(free), Value::Null);
    b.app.db.x("UPDATE tasks SET status = 'done', finished_at = '2026-12-01T10:00:00Z' WHERE id = ?", p![free]).unwrap();

    // The owner sends the approved design back: it opens again and the build not yet started waits again.
    b.app_post(&format!("tasks/T{d}/design/changes"), json!({"note": "Make it darker"})).unwrap();
    let t = b.row(d);
    assert_ne!(t.st("status"), "done", "an approved design goes back for changes");
    assert_eq!(b.approval(d)["state"], json!("changes"));
    assert!(t.s("finished_at").is_none());

    b.hand_in_version(d, "v2");
    assert_eq!(b.approval(d)["state"], json!("waiting"), "the new version waits for approval");
    assert!(b.outdated_alert(build).is_none(), "nothing's flagged until the new version is approved");
    b.app_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap();

    let flag = b.built(build)["outdated"].clone();
    assert_eq!((flag["design"].clone(), flag["built"].clone(), flag["now"].clone()), (json!(format!("T{d}")), json!("v1"), json!("v2")), "{flag}");
    let alert = b.outdated_alert(build).expect("a Needs you item for the build");
    let labels: Vec<&str> = alert["actions"].as_array().unwrap().iter().map(|a| a["label"].as_str().unwrap()).collect();
    assert_eq!(labels, ["Redo", "Adjust", "Keep"], "{alert}");
    assert_eq!(alert["actions"][2]["command"], json!(format!("tb design keep T{build}")));

    // A build that starts after records the new version and isn't flagged.
    b.take(later);
    assert_eq!(b.built(later)["from"][0]["version"], json!("v2"));
    assert!(b.built(later)["outdated"].is_null());
    assert!(b.outdated_alert(free).is_none());

    // Keep takes the owner's word, then clears the flag and its item.
    let (code, why) = b.tb_post(&format!("tasks/T{build}/design/keep"), json!({})).unwrap_err();
    assert_eq!(code, 403, "{why}");
    b.said(&format!("keep T{build}"));
    b.tb_post(&format!("tasks/T{build}/design/keep"), json!({})).unwrap();
    assert!(b.built(build)["outdated"].is_null());
    assert!(b.outdated_alert(build).is_none());
    assert_eq!(b.tb_post(&format!("tasks/T{build}/design/keep"), json!({})).unwrap_err().0, 409, "nothing left to settle");
}

#[test]
fn redo_and_adjust_make_a_task_against_the_approved_version() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    let one = b.task("Build the onboarding", json!({"goal_id": g}));
    let two = b.task("Build the welcome screen", json!({"goal_id": g}));
    b.hand_in_version(d, "v1");
    b.app_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap();
    for id in [one, two] {
        b.take(id);
        b.app.db.x("UPDATE tasks SET status = 'done', finished_at = '2026-12-01T10:00:00Z' WHERE id = ?", p![id]).unwrap();
    }
    b.app_post(&format!("tasks/T{d}/design/changes"), json!({"note": "Darker"})).unwrap();
    b.hand_in_version(d, "v2");
    b.app_post(&format!("tasks/T{d}/design/approve"), json!({})).unwrap();

    let v = b.app_post(&format!("tasks/T{one}/design/redo"), json!({})).unwrap();
    let made = v["design_made"].as_str().unwrap().trim_start_matches('T').parse::<i64>().unwrap();
    let m = b.row(made);
    assert!(m.st("title").starts_with("Redo "), "{}", m.st("title"));
    assert!(m.st("detail").contains("v1") && m.st("detail").contains("v2"), "{}", m.st("detail"));
    assert_eq!(m.i("goal_id"), Some(g));
    assert_eq!(b.waits(made), [d]);
    assert!(b.built(one)["outdated"].is_null());

    let v = b.app_post(&format!("tasks/T{two}/design/adjust"), json!({})).unwrap();
    let made = v["design_made"].as_str().unwrap().trim_start_matches('T').parse::<i64>().unwrap();
    assert!(b.row(made).st("title").starts_with("Adjust "));
    assert!(b.outdated_alert(two).is_none());
}

#[test]
fn the_plan_check_warns_when_every_build_task_waits_for_the_design() {
    let b = new_board();
    let g = b.goal();
    let d = b.task("Sketch the onboarding", json!({"kind": "design", "goal_id": g}));
    let warnings = |v: &Value| v["warnings"].as_array().cloned().unwrap_or_default();
    let check = || taskboardd::goal_check::plan_warnings(&b.app, &board::get_goal(&b.app, g).unwrap()).unwrap();
    assert!(check().is_empty(), "a design on its own has no build to hold");

    let build = b.task("Build the onboarding", json!({"goal_id": g}));
    let then = b.task("Polish the onboarding", json!({"goal_id": g, "waits_for": [build]}));
    let found = check();
    assert!(found.len() == 1 && found[0].contains(&format!("T{d}")) && found[0].contains("--waits-for none"), "{found:?}");
    let v = b.post(&format!("tasks/{then}"), json!({"waits_for": [build]})).unwrap();
    assert_eq!(warnings(&v).len(), 1, "tb task set says so: {v}");

    let free = b.task("Add the onboarding table", json!({"goal_id": g, "waits_for": "none"}));
    assert!(check().is_empty(), "one build runs while the design waits");

    b.post(&format!("tasks/{free}"), json!({"waits_for": [d]})).unwrap();
    assert_eq!(check().len(), 1);
    b.app_post(&format!("tasks/T{d}"), json!({"skip_approval": true})).unwrap();
    assert!(check().is_empty(), "no approval to wait through");
}

//! `tb task set T<n> --pr-link <link> --replace`: a task's PR moves to a new link after its repo moved
//! host, keeping the task's state and stack links, and the board follows the new PR (#1199).

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{Row, RowExt};
use taskboardd::{board, midna, prflow, reports, reviewers, runner, waitsfor};

const OLD1: &str = "https://bitbucket.org/acme/webapp/pull-requests/9";
const OLD2: &str = "https://bitbucket.org/acme/webapp/pull-requests/10";
const NEW1: &str = "https://github.com/acme/webapp/pull/1";
const NEW2: &str = "https://github.com/acme/webapp/pull/2";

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
    Board { app, dir }
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    fn report(&self, event: &str, session: &str, extra: Value) -> Value {
        let mut b = json!({"event": event, "session": session, "claude_session": format!("c-{session}"), "cwd": "", "git": {"branch": "feature/x"}});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).unwrap_or_else(|e| panic!("{event}: {}", e.message))
    }
    fn task(&self, title: &str) -> i64 {
        self.post("/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp", "pickup": "new"}))["id"].as_i64().unwrap()
    }
    fn on(&self, sid: &str, id: i64) {
        let repo = self.dir.path().join("webapp");
        midna::sync(
            &self.app,
            &[json!({"id": sid, "name": format!("Term {sid}"), "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "working"}})],
            &[],
        )
        .unwrap();
        self.report("tb.take", sid, json!({"task": format!("T{id}")}));
    }
    fn done_with(&self, sid: &str, id: i64, pr: &str) {
        self.on(sid, id);
        self.report("tb.done", sid, json!({"summary": "Done.", "pr": pr}));
    }
    fn row(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
}

fn patch(b: &Board, id: i64, body: Value) -> Result<Value, (u16, String)> {
    api::dispatch(&b.app, "POST", &format!("/tasks/T{id}"), &Query::new(), &body).map_err(|e| (e.status, e.message))
}

fn replace(b: &Board, id: i64, link: &str) -> Result<Value, (u16, String)> {
    patch(b, id, json!({"pr_link": link, "pr_link_replace": true}))
}

/// T1 is done with Bitbucket PR #9, and T2, stacked on it, with Bitbucket PR #10.
fn stacked_on_bitbucket(b: &Board) -> (i64, i64) {
    let one = b.task("Add the endpoint");
    let two = b.task("Use the endpoint");
    b.done_with("s1", one, OLD1);
    board::update_task(&b.app, two, vec![("pr_after", json!(one))]).unwrap();
    b.done_with("s2", two, OLD2);
    assert_eq!((b.row(one).s("pr_host"), b.row(two).s("pr_host")), (Some("bitbucket"), Some("bitbucket")));
    (one, two)
}

#[test]
fn a_moved_pr_relinks_keeping_the_task_and_its_stack() {
    let b = new_board();
    let (one, two) = stacked_on_bitbucket(&b);
    prflow::merge_flow(&b.app, one, vec![("rec", json!({"state": "OPEN", "branch": "feat/endpoint"})), ("merge_tries", json!(3)), ("session", json!("s1"))])
        .unwrap();
    let ask = reviewers::record_ask(&b.app, &b.row(one), "ana", "Ana", "owns the area", "board", None).unwrap();

    replace(&b, one, NEW1).unwrap();
    replace(&b, two, NEW2).unwrap();

    let t = b.row(one);
    assert_eq!((t.s("pr_host"), t.s("pr_repo"), t.i("pr_num"), t.s("pr_url")), (Some("github"), Some("acme/webapp"), Some(1), Some(NEW1)));
    assert_eq!((t.s("pr_state"), t.s("status")), (Some("OPEN"), Some("done")), "the task keeps its state");
    let f: Value = serde_json::from_str(t.s("pr_flow").unwrap_or("{}")).unwrap();
    assert_eq!(f.get("session"), Some(&json!("s1")), "its PR visits still go back to its terminal");
    assert!(f.get("rec").is_none() && f.get("merge_tries").is_none(), "nothing of the old PR's record stays: {f}");
    assert_eq!(
        b.app.db.q1("SELECT state FROM review_asks WHERE id = ?", taskboardd::p![ask]).unwrap().unwrap().s("state"),
        Some("closed"),
        "the ask on the old PR is over"
    );
    let log: Vec<String> = b.app.db.q("SELECT text FROM events WHERE task_id = ?", taskboardd::p![one]).unwrap().iter().map(|e| e.st("text")).collect();
    assert!(log.iter().any(|l| l == "Moved its PR from #9 (acme/webapp) to PR #1 (acme/webapp)"), "{log:?}");

    let t2 = b.row(two);
    assert_eq!((t2.i("pr_num"), t2.s("pr_url")), (Some(2), Some(NEW2)));
    assert_eq!(t2.i("pr_after"), Some(one), "it stays stacked on T{one}");
}

#[test]
fn waiters_follow_the_new_pr() {
    let b = new_board();
    let (one, _) = stacked_on_bitbucket(&b);
    let three = b.task("Ship the page");
    b.on("s3", three);
    b.report("tb.wait_for", "s3", json!({"tasks": [format!("T{one}")], "merged": true}));
    replace(&b, one, NEW1).unwrap();
    assert!(runner::start_queued(&b.app).unwrap().is_empty(), "the new PR hasn't merged");

    board::update_task(&b.app, one, vec![("pr_state", json!("MERGED")), ("pr_phase", json!("merged"))]).unwrap();
    assert!(waitsfor::merged(&b.app, Some(&b.row(one))).unwrap());
    assert_eq!(runner::start_queued(&b.app).unwrap(), vec![three]);
}

#[test]
fn members_sharing_the_pr_move_with_it() {
    let b = new_board();
    let (one, _) = stacked_on_bitbucket(&b);
    let three = b.task("Finish the endpoint");
    // Done with no PR linked, its work went through T1's PR.
    board::update_task(&b.app, three, vec![("status", json!("done"))]).unwrap();
    patch(&b, three, json!({"pr_link": OLD1})).unwrap();
    assert_eq!(b.row(three).i("same_pr"), Some(one));

    let (status, text) = replace(&b, three, NEW1).unwrap_err();
    assert_eq!(status, 409, "{text}");
    assert!(text.contains(&format!("shares T{one}'s PR")) && text.contains(&format!("tb task set T{one} --pr-link {NEW1} --replace")), "{text}");

    replace(&b, one, NEW1).unwrap();
    let m = b.row(three);
    assert_eq!((m.s("pr_host"), m.s("pr_url"), m.i("pr_num"), m.i("same_pr")), (Some("github"), Some(NEW1), None, Some(one)));
}

#[test]
fn a_relink_is_refused_where_it_cant_apply() {
    let b = new_board();
    let (one, two) = stacked_on_bitbucket(&b);

    let (status, text) = patch(&b, one, json!({"pr_link": NEW1})).unwrap_err();
    assert_eq!(status, 409, "{text}");
    assert!(text.contains(&format!("tb task set T{one} --pr-link {NEW1} --replace")), "without --replace it says how: {text}");

    let (status, text) = replace(&b, one, OLD2).unwrap_err();
    assert_eq!(status, 409, "{text}");
    assert!(text.contains(&format!("is T{two}'s already")), "{text}");

    board::update_task(&b.app, two, vec![("pr_state", json!("MERGED")), ("pr_phase", json!("merged"))]).unwrap();
    let (status, text) = replace(&b, two, NEW2).unwrap_err();
    assert_eq!(status, 409, "{text}");
    assert!(text.contains("merged"), "{text}");
    assert_eq!(b.row(two).s("pr_url"), Some(OLD2));

    // The same link again changes nothing.
    replace(&b, one, NEW1).unwrap();
    replace(&b, one, NEW1).unwrap();
    assert_eq!(b.row(one).i("pr_num"), Some(1));
}

#[test]
fn a_declined_pr_moves_too() {
    let b = new_board();
    let (one, _) = stacked_on_bitbucket(&b);
    board::update_task(&b.app, one, vec![("pr_state", json!("DECLINED")), ("pr_phase", json!("declined"))]).unwrap();
    replace(&b, one, NEW1).unwrap();
    let t = b.row(one);
    assert_eq!((t.i("pr_num"), t.s("pr_state")), (Some(1), Some("OPEN")));
    assert!(!waitsfor::pr_declined(&t));
}

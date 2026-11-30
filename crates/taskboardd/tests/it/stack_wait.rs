//! Merge waits inside a head-merge stack (#1196): a wait on a task whose PR merged into the branch the
//! waiter works on is met then, and a merge wait that still cycles with the stack goes on Needs you.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{Row, RowExt};
use taskboardd::{board, dispatch, midna, prflow, reports, runner, stack_wait, waitsfor};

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
    fn row(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    fn card(&self, id: i64) -> Value {
        api::dispatch(&self.app, "GET", &format!("tasks/T{id}"), &Query::new(), &json!({})).unwrap()
    }
    fn set(&self, id: i64, f: Vec<(&str, Value)>) {
        board::update_task(&self.app, id, f).unwrap();
    }
    fn waiting(&self, id: i64) -> String {
        self.card(id)["waiting"].as_str().unwrap_or("").to_string()
    }
    fn cycle_alerts(&self) -> Vec<Value> {
        dispatch::alerts(&self.app).into_iter().filter(|a| a["key"].as_str().is_some_and(stack_wait::is_key)).collect()
    }
}

/// P is done with PR #9 open on feat/p, the head of a head-merge stack.
fn parent(b: &Board) -> i64 {
    let p = b.task("Build the page");
    b.on("sp", p);
    b.report("tb.done", "sp", json!({"summary": "Done.", "pr": "https://github.com/acme/webapp/pull/9"}));
    prflow::merge_flow(&b.app, p, vec![("rec", json!({"state": "OPEN", "branch": "feat/p", "base": "main"}))]).unwrap();
    assert_eq!(b.row(p).i("pr_num"), Some(9));
    p
}

/// A task stacked on `p` with the given merge mode, done with PR `num` in the given state.
fn stacked_done(b: &Board, p: i64, mode: Option<&str>, num: i64, merged: bool) -> i64 {
    let id = b.task("Polish the page");
    let (state, phase) = if merged { ("MERGED", "merged") } else { ("OPEN", "review") };
    b.set(
        id,
        vec![("pr_after", json!(p)), ("stack_merge", json!(mode)), ("status", json!("done")), ("pr_num", json!(num)),
             ("pr_url", json!(format!("https://github.com/acme/webapp/pull/{num}"))), ("pr_state", json!(state)), ("pr_phase", json!(phase))],
    );
    id
}

/// A task stacked on `p` with the given merge mode, working on terminal `sid`.
fn stacked_working(b: &Board, p: i64, mode: Option<&str>, sid: &str) -> i64 {
    let id = b.task("Use the page");
    b.set(id, vec![("pr_after", json!(p)), ("stack_merge", json!(mode))]);
    b.on(sid, id);
    id
}

#[test]
fn a_merge_wait_on_work_head_merged_into_my_stack_parent_is_met() {
    let b = new_board();
    let p = parent(&b);
    let bb = stacked_done(&b, p, Some("head"), 10, true);
    let c = stacked_working(&b, p, Some("head"), "sc");

    let out = b.report("tb.wait_for", "sc", json!({"tasks": [format!("T{bb}")], "merged": true, "why": "Needs B's code"}));
    assert_eq!(out["parked"], false, "B's code is on P's branch, the one C merges into: {out}");
    let t = b.row(c);
    assert_eq!(t.s("status"), Some("working"));
    assert!(waitsfor::ready_for(&b.app, &t, bb, Some(&b.row(bb))).unwrap());
    assert!(waitsfor::blocker(&b.app, &t).unwrap().is_none());
    assert!(!waitsfor::merged(&b.app, Some(&b.row(bb))).unwrap(), "B still isn't on the main branch");
}

#[test]
fn a_queued_task_with_that_wait_starts() {
    let b = new_board();
    let p = parent(&b);
    let bb = stacked_done(&b, p, Some("head"), 10, false);
    let c = stacked_working(&b, p, Some("head"), "sc");
    let out = b.report("tb.wait_for", "sc", json!({"tasks": [format!("T{bb}")], "merged": true}));
    assert_eq!(out["parked"], true, "B's PR is still open: {out}");
    assert!(runner::start_queued(&b.app).unwrap().is_empty());

    b.set(bb, vec![("pr_state", json!("MERGED")), ("pr_phase", json!("merged"))]);
    assert_eq!(b.card(c)["blocked"], false, "{}", b.card(c));
    assert_eq!(runner::start_queued(&b.app).unwrap(), vec![c], "met once B merges into P's branch, not once P merges");
}

#[test]
fn a_task_based_on_that_branch_is_met_too() {
    let b = new_board();
    let p = parent(&b);
    let bb = stacked_done(&b, p, Some("head"), 10, true);
    let c = stacked_working(&b, p, None, "sc");
    let out = b.report("tb.wait_for", "sc", json!({"tasks": [format!("T{bb}")], "merged": true}));
    assert_eq!(out["parked"], false, "{out}");
    assert!(waitsfor::blocker(&b.app, &b.row(c)).unwrap().is_none());
}

#[test]
fn a_task_off_the_stack_still_waits_for_the_main_branch() {
    let b = new_board();
    let p = parent(&b);
    let bb = stacked_done(&b, p, Some("head"), 10, true);
    let other = b.task("Elsewhere");
    b.on("so", other);
    let out = b.report("tb.wait_for", "so", json!({"tasks": [format!("T{bb}")], "merged": true}));
    assert_eq!(out["parked"], true, "{out}");
    let w = b.waiting(other);
    assert!(w.contains(&format!("merged into T{p}'s branch")) && w.contains(&format!("once T{p}'s PR #9 merges")), "{w}");
    assert!(b.cycle_alerts().is_empty());
}

#[test]
fn a_merge_wait_on_my_own_head_merge_parent_is_named_as_a_cycle() {
    let b = new_board();
    let p = parent(&b);
    let c = stacked_working(&b, p, Some("head"), "sc");
    let out = b.report("tb.wait_for", "sc", json!({"tasks": [format!("T{p}")], "merged": true}));
    assert_eq!(out["parked"], true, "{out}");

    let (pr, cr) = (format!("T{p}"), format!("T{c}"));
    let cycle = format!("{cr} waits for {pr}'s PR to merge, and {pr}'s PR waits for {cr} to head-merge into it");
    let w = b.waiting(c);
    assert!(w.starts_with("Stuck in a cycle: ") && w.contains(&cycle), "{w}");
    assert!(w.contains(&format!("wait-for --drop {pr} --task {cr}")), "{w}");

    assert_eq!(stack_wait::sweep(&b.app).unwrap(), 1);
    let up = b.cycle_alerts();
    assert_eq!(up.len(), 1, "{up:?}");
    assert_eq!(up[0]["task_id"].as_i64(), Some(c));
    assert!(up[0]["text"].as_str().unwrap().contains(&cycle), "{up:?}");
    dispatch::prune_alerts(&b.app).unwrap();
    assert_eq!(b.cycle_alerts().len(), 1, "it stays up while the cycle stands");
    assert_eq!(stack_wait::sweep(&b.app).unwrap(), 0, "raised once");

    b.report("tb.wait_for", "sc", json!({"drop": format!("T{p}"), "task": cr}));
    stack_wait::sweep(&b.app).unwrap();
    assert!(b.cycle_alerts().is_empty(), "it comes down once the wait is dropped");
}

#[test]
fn a_merge_wait_on_work_that_reaches_main_through_my_parent_is_named_as_a_cycle() {
    let b = new_board();
    let p = parent(&b);
    let d = stacked_done(&b, p, None, 11, false);
    let c = stacked_working(&b, p, Some("head"), "sc");
    b.report("tb.wait_for", "sc", json!({"tasks": [format!("T{d}")], "merged": true}));

    let (pr, cr, dr) = (format!("T{p}"), format!("T{c}"), format!("T{d}"));
    let w = b.waiting(c);
    let cycle = format!("{cr} waits for {dr} to reach the main branch through {pr}, and {pr}'s PR waits for {cr} to head-merge into it");
    assert!(w.contains(&cycle), "{w}");
    assert_eq!(stack_wait::sweep(&b.app).unwrap(), 1);
}

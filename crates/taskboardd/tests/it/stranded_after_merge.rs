//! Work for a task's PR after that PR closed (#1345): the hook's `GET /closed-pr` refuses a commit or
//! push onto the merged PR's branch, `tb submit` again is refused while commits past the merge sit on
//! it, and commits that reached it anyway raise an alert.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::prhost::{self, FakeHost, Record};
use taskboardd::util::{ApiError, RowExt};
use taskboardd::{board, dispatch, midna, prflow, reports};

const PR: &str = "https://github.com/acme/webapp/pull/9";

fn git(dir: &Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git").arg("-C").arg(dir).args(args).output().expect("git runs");
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn commit(dir: &Path, file: &str) -> String {
    std::fs::write(dir.join(file), format!("// {file}\n")).unwrap();
    git(dir, &["add", "."]);
    git(dir, &["commit", "-q", "-m", file]);
    git(dir, &["rev-parse", "HEAD"])
}

struct Board {
    app: Arc<App>,
    host: Arc<FakeHost>,
    _dir: tempfile::TempDir,
    repo: PathBuf,
    id: i64,
    head: String,
}

impl Board {
    fn report(&self, event: &str, extra: Value) -> Result<Value, ApiError> {
        let mut b = json!({"event": event, "session": "s1", "claude_session": "c-s1", "cwd": self.repo.to_string_lossy()});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false)
    }
    /// The host's PR now `state`, at the PR's head, read by the board.
    fn pr(&self, state: &str) {
        *self.host.rec.lock() = Record { state: state.into(), head: self.head.clone(), branch: "feat".into(), base: "main".into(), ..Default::default() };
        prflow::refresh(&self.app).unwrap();
    }
    fn closed_pr(&self, session: &str, branch: &str, what: &str) -> Value {
        let mut q = Query::new();
        q.insert("session".into(), session.into());
        q.insert("branch".into(), branch.into());
        q.insert("dir".into(), self.repo.to_string_lossy().into());
        q.insert("what".into(), what.into());
        api::dispatch(&self.app, "GET", "/closed-pr", &q, &Value::Null).unwrap()
    }
    fn submit(&self) -> Result<Value, ApiError> {
        self.report("tb.done", json!({"summary": "Done", "pr": PR}))
    }
    fn stranded_alerts(&self) -> Vec<String> {
        dispatch::alerts(&self.app)
            .iter()
            .filter_map(|a| a["text"].as_str().filter(|t| t.contains("no PR carries them")).map(str::to_string))
            .collect()
    }
}

/// `feat` with `a.rs` on top of `main`, pushed; the task, taken in that checkout, handed in with its PR
/// open at that head.
fn handed_in() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let origin = dir.path().join("origin.git");
    git(dir.path(), &["init", "-q", "--bare", "-b", "main", &origin.to_string_lossy()]);
    let repo = dir.path().join("webapp");
    git(dir.path(), &["clone", "-q", &origin.to_string_lossy(), &repo.to_string_lossy()]);
    git(&repo, &["config", "user.email", "t@example.com"]);
    git(&repo, &["config", "user.name", "T"]);
    commit(&repo, "base.rs");
    git(&repo, &["push", "-q", "-u", "origin", "main"]);
    git(&repo, &["switch", "-q", "-c", "feat"]);
    let head = commit(&repo, "a.rs");
    git(&repo, &["push", "-q", "-u", "origin", "feat"]);

    let mut cfg = Config::for_tests(dir.path());
    cfg.pr.watch = true;
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let host = FakeHost::new("github", Record { state: "OPEN".into(), head: head.clone(), branch: "feat".into(), base: "main".into(), ..Default::default() });
    prhost::install(&app, host.clone());
    midna::sync(&app, &[json!({"id": "s1", "name": "Term s1", "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "idle"}})], &[]).unwrap();
    let id = api::dispatch(&app, "POST", "/tasks", &Query::new(), &json!({"title": "Add login", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    let b = Board { app, host, _dir: dir, repo, id, head };
    b.report("tb.take", json!({"task": format!("T{id}")})).unwrap();
    b.submit().unwrap();
    assert_eq!(board::get_task(&b.app, id).unwrap().s("status"), Some("done"));
    b
}

#[test]
fn a_commit_or_push_onto_a_merged_prs_branch_is_refused() {
    let b = handed_in();
    assert!(b.closed_pr("s1", "feat", "commit")["closed"].is_null(), "open PR: go ahead");
    b.pr("MERGED");

    let v = b.closed_pr("s1", "feat", "push");
    assert_eq!(v["closed"]["merged"], true, "{v}");
    assert_eq!(v["closed"]["pr"], 9);
    let why = v["refusal"].as_str().unwrap();
    assert!(why.contains("PR #9 merged already") && why.contains("push to feat"), "{why}");
    assert!(why.contains("git switch -c <new-branch> origin/main"), "says where the work goes: {why}");
    assert!(why.contains(&format!("Follow-up to T{}", b.id)), "offers a linked follow-up task: {why}");

    assert!(b.closed_pr("s1", "next", "commit")["closed"].is_null(), "another branch is fine");
    assert!(b.closed_pr("s2", "feat", "commit")["closed"].is_null(), "another terminal's PR isn't judged");
}

#[test]
fn a_pr_closed_without_merging_asks_before_reusing_its_branch() {
    let b = handed_in();
    b.pr("CLOSED");

    let v = b.closed_pr("s1", "feat", "commit");
    assert_eq!(v["closed"]["merged"], false, "{v}");
    let why = v["refusal"].as_str().unwrap();
    assert!(why.contains("closed without merging") && why.contains("Ask Sam"), "{why}");
}

#[test]
fn submitting_again_after_the_merge_with_later_commits_is_refused() {
    let b = handed_in();
    b.pr("MERGED");
    let late = commit(&b.repo, "late.rs");

    let e = b.submit().expect_err("the late commit has no PR");
    assert_eq!(e.status, 409);
    assert!(e.message.contains(&late[..7]) && e.message.contains("new branch"), "{}", e.message);
}

#[test]
fn submitting_again_after_the_merge_with_nothing_new_goes_through() {
    let b = handed_in();
    b.pr("MERGED");

    b.submit().unwrap();
}

#[test]
fn a_push_to_the_merged_prs_branch_is_flagged_as_stranded_once() {
    let b = handed_in();
    b.pr("MERGED");
    let late = commit(&b.repo, "late.rs");
    git(&b.repo, &["push", "-q", "origin", "feat"]);

    b.report("hook.commit", json!({"command": "git push origin feat", "output": ""})).unwrap();
    let alerts = b.stranded_alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(alerts[0].contains(&late[..7]) && alerts[0].contains("PR #9 merged"), "{}", alerts[0]);

    b.report("hook.commit", json!({"command": "git push origin feat", "output": ""})).unwrap();
    assert_eq!(b.stranded_alerts().len(), 1, "the same tip isn't flagged twice");
}

#[test]
fn commits_pushed_before_the_board_read_the_merge_are_flagged_when_it_does() {
    let b = handed_in();
    let late = commit(&b.repo, "late.rs");
    git(&b.repo, &["push", "-q", "origin", "feat"]);
    assert!(b.stranded_alerts().is_empty());

    b.pr("MERGED");
    let alerts = b.stranded_alerts();
    assert_eq!(alerts.len(), 1, "{alerts:?}");
    assert!(alerts[0].contains(&late[..7]), "{}", alerts[0]);
}

#[test]
fn a_merge_with_nothing_past_its_head_flags_nothing() {
    let b = handed_in();
    b.pr("MERGED");
    assert!(b.stranded_alerts().is_empty());
}

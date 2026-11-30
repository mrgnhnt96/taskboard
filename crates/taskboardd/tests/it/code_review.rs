//! The code review stage: with a reviewer set, `tb submit` waits while the board runs it on the task's
//! worktree (docs/REVIEW-PROTOCOL.md), records the round, has a triage agent sort any findings, hands the
//! task's own agent the ones to fix for another round, then carries the submit on to its PR.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{Row, RowExt};
use taskboardd::{board, code_review, dispatch, midna, p, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
    repo: PathBuf,
}

const BODY: &str = "## Summary\nAdds passkey sign-in.\n\n## Changes\n- New sign-in screen\n\n## Testing\n- Unit tests\n";

/// A reviewer that saves what it was given under `seen/` in the test folder, then writes `result` (or
/// `result-<round>.json` in the test folder, when there is one).
const PASS: &str = r#"{"protocol":1,"reviewer":"fake","verdict":"pass","headline":"Looks fine","findings":[],"cost":{"usd":0.25}}"#;
const FAIL: &str = r#"{"protocol":1,"reviewer":"fake","verdict":"fail","headline":"One thing","findings":[{"id":"F1","title":"Off by one","severity":"major","file":"a.txt","line":1,"detail":"why","url":null}]}"#;

fn reviewer(dir: &Path, result: &str) -> String {
    let seen = dir.join("seen");
    std::fs::create_dir_all(&seen).unwrap();
    std::fs::write(dir.join("result.json"), result).unwrap();
    let script = dir.join("reviewer.sh");
    std::fs::write(
        &script,
        format!(
            "#!/bin/sh\nset -e\nS='{seen}'\nenv | grep '^TASKBOARD_' | sort > \"$S/env-$TASKBOARD_ROUND\"\ncp \"$TASKBOARD_INTENT\" \"$S/intent-$TASKBOARD_ROUND\"\n\
             [ -n \"$TASKBOARD_PREVIOUS\" ] && cp \"$TASKBOARD_PREVIOUS\" \"$S/previous-$TASKBOARD_ROUND\"\n\
             echo \"round $TASKBOARD_ROUND\" >> \"$TASKBOARD_STATE_DIR/kept\"\ncp \"$TASKBOARD_STATE_DIR/kept\" \"$S/kept-$TASKBOARD_ROUND\"\n\
             echo reading the diff >&2\nR='{dir}/result.json'\n[ -f '{dir}/result-'$TASKBOARD_ROUND.json ] && R='{dir}/result-'$TASKBOARD_ROUND.json\n\
             cp \"$R\" \"$TASKBOARD_RESULT\"\n",
            seen = seen.display(),
            dir = dir.display()
        ),
    )
    .unwrap();
    format!("sh '{}'", script.display())
}

/// A board whose reviewer is `command`, given the test folder.
fn new_board(command: impl FnOnce(&Path) -> Option<String>) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    cfg.pr.gh = fake_gh(dir.path()).to_string_lossy().to_string();
    cfg.pr_body.require_ticket = Some(false);
    cfg.code_review.command = command(dir.path());
    let repo = git_repo(dir.path());
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    Board { app, dir, repo }
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| (e.status, e.message))
    }
    fn get(&self, path: &str) -> Value {
        api::dispatch(&self.app, "GET", path, &Query::new(), &json!({})).unwrap()
    }
    fn report(&self, event: &str, extra: Value) -> Result<Value, (u16, String)> {
        let mut b = json!({"event": event, "session": "s1", "claude_session": "c-s1", "cwd": self.repo.to_string_lossy(), "git": {}});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).map_err(|e| (e.status, e.message))
    }
    /// A task taken in terminal s1, on a branch with one commit.
    fn task(&self) -> i64 {
        let id = self.post("/tasks", json!({"title": "Add passkeys", "detail": "Sign in with a passkey.", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
        midna::sync(&self.app, &[json!({"id": "s1", "name": "Term", "agent": "claude", "cwd": self.repo.to_string_lossy(), "status": {"state": "working"}})], &[]).unwrap();
        self.report("tb.take", json!({"task": format!("T{id}")})).unwrap();
        git(&self.repo, &["switch", "-q", "-c", "feat/passkeys"]);
        self.commit("a.txt", "a\n");
        id
    }
    fn commit(&self, file: &str, text: &str) {
        std::fs::write(self.repo.join(file), text).unwrap();
        git(&self.repo, &["add", file]);
        git(&self.repo, &["commit", "-q", "-m", file]);
    }
    fn push(&self) {
        git(&self.repo, &["push", "-q", "-u", "origin", "feat/passkeys"]);
    }
    /// Moves origin's main on by a commit made in another clone, as other work landing would.
    fn move_base(&self, file: &str) {
        let other = self.dir.path().join(format!("other-{file}"));
        let origin = self.dir.path().join("origin.git");
        git(self.dir.path(), &["clone", "-q", "-b", "main", &origin.to_string_lossy(), &other.to_string_lossy()]);
        git(&other, &["config", "user.email", "test@example.com"]);
        git(&other, &["config", "user.name", "Test"]);
        std::fs::write(other.join(file), "landed\n").unwrap();
        git(&other, &["add", file]);
        git(&other, &["commit", "-q", "-m", file]);
        git(&other, &["push", "-q", "origin", "main"]);
    }
    /// Rebases the branch onto origin's main and force-pushes it, as the agent does when turned back.
    fn rebase_and_push(&self) {
        git(&self.repo, &["fetch", "-q", "origin"]);
        git(&self.repo, &["rebase", "-q", "origin/main"]);
        git(&self.repo, &["push", "-q", "--force-with-lease", "origin", "feat/passkeys"]);
    }
    fn done(&self) -> Result<Value, (u16, String)> {
        self.report("tb.done", json!({"summary": "Passkeys", "pr_body": BODY}))
    }
    fn row(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
    fn seen(&self, name: &str) -> String {
        std::fs::read_to_string(self.dir.path().join("seen").join(name)).unwrap_or_default()
    }
    fn alerts(&self) -> Vec<String> {
        dispatch::alerts(&self.app).iter().filter_map(|a| a["text"].as_str().map(str::to_string)).collect()
    }
    /// Marks a finding of the task's round in triage, as the triage agent's terminal.
    fn triage(&self, id: i64, finding: &str, outcome: &str, reason: &str) -> Result<Value, (u16, String)> {
        self.post(&format!("/tasks/T{id}/code-review/triage"), json!({"finding": finding, "outcome": outcome, "reason": reason, "session": "s-triage"}))
    }
    /// Files a finding to the backlog in triage, with what it blocks.
    fn triage_blocks(&self, id: i64, finding: &str, reason: &str, blocks: Value) -> Result<Value, (u16, String)> {
        let mut body = json!({"finding": finding, "outcome": "backlog", "reason": reason, "session": "s-triage"});
        for (k, v) in blocks.as_object().unwrap() {
            body[k] = v.clone();
        }
        self.post(&format!("/tasks/T{id}/code-review/triage"), body)
    }
    fn stage(&self, id: i64) -> Value {
        self.get(&format!("tasks/T{id}"))["code_review"].clone()
    }
    fn pr_opened(&self) -> bool {
        std::fs::read_to_string(self.dir.path().join("gh.log")).is_ok_and(|l| l.contains("pr create"))
    }
    fn pr_body(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("pr-body")).unwrap_or_default()
    }
    /// Marks a finding fixed, as the task's own agent.
    fn fixed(&self, id: i64, finding: &str, note: &str) -> Result<Value, (u16, String)> {
        self.post(&format!("/tasks/T{id}/code-review/triage"), json!({"finding": finding, "outcome": "fixed", "reason": note, "session": "s1"}))
    }
    /// The open message to the task's agent with its fix list.
    fn fix_list(&self, id: i64) -> Option<String> {
        let j = self.app.db.q1("SELECT args FROM jobs WHERE task_id = ? AND purpose = 'code_review_fix' AND state = 'pending' ORDER BY id DESC", p![id]).unwrap()?;
        serde_json::from_str::<Value>(&j.st("args")).unwrap()["text"].as_str().map(str::to_string)
    }
}

fn git(path: &Path, args: &[&str]) -> String {
    let o = Command::new("git").arg("-C").arg(path).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

fn git_repo(dir: &Path) -> PathBuf {
    let origin = dir.join("origin.git");
    let repo = dir.join("webapp");
    git(dir, &["init", "-q", "--bare", "-b", "main", &origin.to_string_lossy()]);
    git(dir, &["clone", "-q", &origin.to_string_lossy(), &repo.to_string_lossy()]);
    git(&repo, &["config", "user.email", "test@example.com"]);
    git(&repo, &["config", "user.name", "Test"]);
    git(&repo, &["switch", "-q", "-c", "main"]);
    std::fs::write(repo.join("README"), "webapp\n").unwrap();
    git(&repo, &["add", "README"]);
    git(&repo, &["commit", "-q", "-m", "First"]);
    git(&repo, &["push", "-q", "origin", "main"]);
    git(&repo, &["remote", "set-head", "origin", "main"]);
    repo
}

fn fake_gh(dir: &Path) -> PathBuf {
    let gh = dir.join("gh");
    let log = dir.join("gh.log");
    let body = dir.join("pr-body");
    std::fs::write(&gh, format!("#!/bin/sh\necho \"$@\" >> '{}'\ncat > '{}'\necho https://github.com/acme/webapp/pull/77\n", log.display(), body.display())).unwrap();
    taskboardd::proc::make_runnable(&gh).unwrap();
    gh
}

#[test]
fn a_submit_waits_in_code_review_then_opens_its_pr() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let id = b.task();
    b.push();

    let v = b.done().unwrap();
    assert_eq!(v["code_review"], true, "{v}");
    assert!(v["message"].as_str().unwrap().contains("opens the PR"), "{v}");
    let t = b.row(id);
    assert_ne!(t.st("status"), "done");
    assert!(code_review::in_review(&t));
    assert!(!b.pr_opened());
    assert_eq!(b.get(&format!("tasks/T{id}"))["code_review"]["state"], "queued");
    let (code, why) = b.done().unwrap_err();
    assert_eq!(code, 409);
    assert!(why.contains("already in code review") && why.contains(&format!("tb task set T{id} --review off")), "{why}");

    code_review::sweep(&b.app).unwrap();
    let rounds = code_review::rounds(&b.app, id).unwrap();
    assert_eq!(rounds.len(), 1, "{rounds:?}");
    let r = &rounds[0];
    assert_eq!(r["ok"], true, "{r}");
    assert_eq!(r["round"], 1);
    assert_eq!(r["head"], git(&b.repo, &["rev-parse", "HEAD"]));
    assert_eq!(r["tree"], git(&b.repo, &["rev-parse", "HEAD^{tree}"]));
    assert_eq!(r["result"]["verdict"], "pass");
    assert_eq!(r["reviewer"], "fake");
    assert_eq!(r["cost"]["usd"], 0.25);
    assert!(r["output"].as_str().unwrap().contains("reading the diff"), "{r}");

    let env = b.seen("env-1");
    for want in [
        "TASKBOARD_REVIEW_PROTOCOL=1".to_string(),
        "TASKBOARD_ROUND=1".into(),
        format!("TASKBOARD_TASK=T{id}"),
        "TASKBOARD_BRANCH=feat/passkeys".into(),
        "TASKBOARD_BASE=origin/main".into(),
        format!("TASKBOARD_HEAD={}", r["head"].as_str().unwrap()),
    ] {
        assert!(env.lines().any(|l| l == want), "{want} in\n{env}");
    }
    assert!(env.contains("TASKBOARD_REPO=") && env.contains("TASKBOARD_STATE_DIR=") && env.contains("TASKBOARD_RESULT="), "{env}");
    assert!(!env.contains("TASKBOARD_PREVIOUS="), "{env}");
    let intent = b.seen("intent-1");
    assert!(intent.contains("Add passkeys") && intent.contains("Sign in with a passkey."), "{intent}");

    let t = b.row(id);
    assert_eq!(t.st("status"), "done");
    assert_eq!(t.i("pr_num"), Some(77));
    assert!(!code_review::in_review(&t));
    let card = b.get(&format!("tasks/T{id}"))["code_review"].clone();
    assert_eq!(card["state"], Value::Null, "{card}");
    assert_eq!(card["last"]["verdict"], "pass", "{card}");
    // The task is done, so its review folder goes.
    assert!(!code_review::task_dir(&b.app, id).exists());
}

#[test]
fn a_submit_turned_back_after_its_review_tells_the_agent_and_skips_review_when_unchanged() {
    let b = new_board(|d| Some(reviewer(d, FAIL)));
    let id = b.task();

    assert_eq!(b.done().unwrap()["code_review"], true);
    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.stage(id)["state"], "triaging");
    b.triage(id, "F1", "dismiss", "Not from this change").unwrap();
    code_review::sweep(&b.app).unwrap();
    let t = b.row(id);
    assert_ne!(t.st("status"), "done");
    assert!(!code_review::in_review(&t));
    assert!(b.alerts().iter().any(|a| a.contains(&format!("T{id} couldn't be handed in after its code review")) && a.contains("isn't pushed")), "{:?}", b.alerts());
    let job = b.app.db.q1("SELECT args FROM jobs WHERE task_id = ? AND purpose = 'code_review'", p![id]).unwrap().expect("a message for the agent");
    assert!(job.st("args").contains("isn't pushed"), "{}", job.st("args"));

    // Pushed as it was reviewed: straight on to the PR, no second round.
    b.push();
    let v = b.done().unwrap();
    assert_ne!(v["code_review"], true, "{v}");
    assert_eq!(code_review::rounds(&b.app, id).unwrap().len(), 1);
    assert_eq!(b.row(id).i("pr_num"), Some(77));
}

#[test]
fn changed_code_gets_another_round_with_the_last_one_and_the_kept_state() {
    let b = new_board(|d| Some(reviewer(d, FAIL)));
    let id = b.task();

    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    b.triage(id, "F1", "fix", "The change counts pages wrong").unwrap();
    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.stage(id)["state"], "fixing");
    b.fixed(id, "F1", "Counts from zero").unwrap();
    b.commit("b.txt", "b\n");
    b.push();
    assert_eq!(b.done().unwrap()["code_review"], true);
    code_review::sweep(&b.app).unwrap();
    b.triage(id, "F1", "dismiss", "Fixed in the last round").unwrap();
    code_review::sweep(&b.app).unwrap();

    let rounds = code_review::rounds(&b.app, id).unwrap();
    assert_eq!(rounds.iter().map(|r| r["round"].as_u64().unwrap()).collect::<Vec<_>>(), [1, 2]);
    assert!(b.seen("env-2").lines().any(|l| l == "TASKBOARD_ROUND=2"));
    let prev: Value = serde_json::from_str(&b.seen("previous-2")).unwrap();
    assert_eq!(prev["protocol"], 1);
    assert_eq!(prev["verdict"], "fail");
    assert_eq!(prev["findings"][0]["id"], "F1");
    assert_eq!(prev["findings"][0]["outcome"], "fix");
    assert_eq!(prev["findings"][0]["reason"], "The change counts pages wrong");
    assert_eq!(prev["findings"][0]["fixed"], "Counts from zero");
    assert_eq!(b.seen("kept-2"), "round 1\nround 2\n");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
}

#[test]
fn a_clean_rebase_onto_a_base_that_moved_during_review_keeps_the_review() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let id = b.task();
    b.push();
    b.move_base("other.txt");

    assert_eq!(b.done().unwrap()["code_review"], true);
    code_review::sweep(&b.app).unwrap();
    let rounds = code_review::rounds(&b.app, id).unwrap();
    assert!(rounds[0]["patch"].as_str().is_some_and(|p| p.len() == 40), "{}", rounds[0]);
    assert_eq!(b.row(id).i("pr_num"), None);
    assert!(b.alerts().iter().any(|a| a.contains("isn't rebased on origin/main")), "{:?}", b.alerts());

    // Rebased with the change as it was: the tree differs, but the review stands.
    b.rebase_and_push();
    assert_ne!(rounds[0]["tree"], git(&b.repo, &["rev-parse", "HEAD^{tree}"]));
    let v = b.done().unwrap();
    assert_ne!(v["code_review"], true, "{v}");
    assert_eq!(code_review::rounds(&b.app, id).unwrap().len(), 1);
    assert_eq!(b.row(id).i("pr_num"), Some(77));
}

#[test]
fn a_rebase_that_changes_the_diff_gets_another_round() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let id = b.task();
    b.push();
    b.move_base("other.txt");

    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.row(id).i("pr_num"), None);

    b.commit("a.txt", "a changed while rebasing\n");
    b.rebase_and_push();
    assert_eq!(b.done().unwrap()["code_review"], true);
    code_review::sweep(&b.app).unwrap();
    assert_eq!(code_review::rounds(&b.app, id).unwrap().len(), 2);
    assert_eq!(b.row(id).i("pr_num"), Some(77));
}

#[test]
fn a_reviewer_that_fails_twice_lets_the_task_carry_on_and_alerts_the_owner() {
    let b = new_board(|_| Some("echo boom >&2; exit 3".into()));
    let id = b.task();
    b.push();

    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    let rounds = code_review::rounds(&b.app, id).unwrap();
    assert_eq!(rounds.len(), 2, "{rounds:?}");
    for (i, r) in rounds.iter().enumerate() {
        assert_eq!(r["ok"], false);
        assert_eq!(r["try"], i as u64 + 1);
        assert!(r["error"].as_str().unwrap().contains('3'), "{r}");
        assert!(r["output"].as_str().unwrap().contains("boom"), "{r}");
    }
    assert!(b.alerts().iter().any(|a| a.contains(&format!("T{id}'s code review failed twice"))), "{:?}", b.alerts());
    assert_eq!(b.row(id).st("status"), "done");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
}

#[test]
fn a_reviewer_without_a_result_is_an_error() {
    let b = new_board(|_| Some("true".into()));
    let id = b.task();
    b.push();
    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    let rounds = code_review::rounds(&b.app, id).unwrap();
    assert_eq!(rounds.len(), 2);
    assert!(rounds[0]["error"].as_str().unwrap().contains("no result"), "{}", rounds[0]);
    assert_eq!(b.row(id).i("pr_num"), Some(77));
}

#[test]
fn without_a_reviewer_a_submit_opens_its_pr_at_once() {
    let b = new_board(|_| None);
    let id = b.task();
    b.push();
    let v = b.done().unwrap();
    assert_ne!(v["code_review"], true, "{v}");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(code_review::rounds(&b.app, id).unwrap().is_empty());
    assert_eq!(b.get(&format!("tasks/T{id}"))["code_review"], Value::Null);
}

#[test]
fn a_project_can_turn_its_reviewer_off_or_name_its_own() {
    let b = new_board(|_| Some("exit 1".into()));
    let project = |b: &Board| b.get("projects")["projects"].as_array().unwrap().iter().find(|p| p["name"] == "webapp").unwrap().clone();
    assert_eq!(project(&b)["code_review"], "exit 1");
    assert_eq!(project(&b)["code_review_set"], Value::Null);

    let (code, _) = b.post("/projects/webapp", json!({"code_review": "a\nb"})).unwrap_err();
    assert_eq!(code, 400);
    b.post("/projects/webapp", json!({"code_review": "my-reviewer --strict"})).unwrap();
    assert_eq!(project(&b)["code_review"], "my-reviewer --strict");
    b.post("/projects/webapp", json!({"code_review": "default"})).unwrap();
    assert_eq!(project(&b)["code_review"], "exit 1");
    b.post("/projects/webapp", json!({"code_review": "none"})).unwrap();
    assert_eq!(project(&b)["code_review"], Value::Null);
    assert_eq!(project(&b)["code_review_set"], "");

    let id = b.task();
    b.push();
    assert_ne!(b.done().unwrap()["code_review"], true);
    assert_eq!(b.row(id).i("pr_num"), Some(77));
}

/// The log lines of task `id`, newest first.
fn log_texts(b: &Board, id: i64) -> Vec<String> {
    b.app.db.q("SELECT text FROM events WHERE task_id = ? ORDER BY id DESC", p![id]).unwrap().iter().map(|r| r.st("text")).collect()
}

#[test]
fn the_owner_turns_a_tasks_code_review_off_and_its_submit_opens_the_pr_at_once() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let id = b.task();
    b.push();
    let off = json!({"review": "off", "by_session": "s1"});
    let (code, why) = b.post(&format!("/tasks/T{id}"), off.clone()).unwrap_err();
    assert_eq!(code, 403, "an agent's say-so isn't the owner's word: {why}");
    assert!(why.contains(&format!("skip the code review for T{id}")), "says what the owner would say: {why}");
    assert_eq!(b.get(&format!("tasks/T{id}"))["review_skip"], Value::Null);

    b.report("hook.prompt", json!({"prompt": format!("It only ports merged commits, so skip the code review for T{id}.")})).unwrap();
    b.post(&format!("/tasks/T{id}"), off).unwrap();
    let card = b.get(&format!("tasks/T{id}"))["review_skip"].clone();
    assert_eq!(card["goal"], Value::Null, "{card}");
    assert!(card["by"].as_str().unwrap().contains("via Term"), "{card}");

    let v = b.done().unwrap();
    assert_ne!(v["code_review"], true, "{v}");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(code_review::rounds(&b.app, id).unwrap().is_empty());
    let log = log_texts(&b, id);
    assert!(log.iter().any(|l| l.starts_with("Code review skipped") && l.contains("via Term turned it off for this task")), "{log:?}");

    // Turning it back on takes no one's word.
    b.post(&format!("/tasks/T{id}"), json!({"review": "on"})).unwrap();
    assert_eq!(b.get(&format!("tasks/T{id}"))["review_skip"], Value::Null);
    assert_eq!(b.post(&format!("/tasks/T{id}"), json!({"review": "maybe"})).unwrap_err().0, 400);
}

#[test]
fn turning_the_review_off_cancels_a_queued_round_and_opens_the_pr() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let id = b.task();
    b.push();
    b.done().unwrap();
    taskboardd::review_skip::set(&b.app, id, true, "Morgan").unwrap();
    let (code, why) = b.done().unwrap_err();
    assert_eq!(code, 409);
    assert!(why.contains("cancelling the round"), "{why}");

    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(!code_review::in_review(&b.row(id)));
    assert!(code_review::rounds(&b.app, id).unwrap().is_empty(), "the reviewer never ran");
    let log = log_texts(&b, id);
    assert!(log.iter().any(|l| l == "Code review round 1 cancelled: Morgan turned it off for this task"), "{log:?}");
}

#[test]
fn turning_a_goals_review_off_kills_a_running_reviewer_and_opens_the_pr() {
    let b = new_board(|_| Some("sleep 60".into()));
    let g = b.post("/goals", json!({"name": "Port the release fixes", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    let id = b.task();
    b.post(&format!("/tasks/T{id}"), json!({"goal_id": g})).unwrap();
    b.push();
    b.done().unwrap();
    let started = std::time::Instant::now();
    let app = b.app.clone();
    let runs = std::thread::spawn(move || code_review::sweep(&app).unwrap());
    while b.stage(id)["state"] != "running" {
        assert!(started.elapsed().as_secs() < 20, "the reviewer starts");
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    b.app.db.x("UPDATE goals SET review_skip = 'Morgan' WHERE id = ?", p![g]).unwrap();
    runs.join().unwrap();
    assert!(started.elapsed().as_secs() < 45, "didn't wait the reviewer out");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(code_review::rounds(&b.app, id).unwrap().is_empty(), "a cancelled round isn't a failed one");
    assert!(b.alerts().is_empty(), "{:?}", b.alerts());
}

#[test]
fn turning_the_review_off_ends_a_triage_and_the_pr_says_what_was_left() {
    let b = new_board(|d| Some(reviewer(d, FAIL)));
    let id = b.task();
    b.push();
    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.stage(id)["state"], "triaging");
    taskboardd::review_skip::set(&b.app, id, true, "Morgan").unwrap();
    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(b.pr_body().contains("1 left open"), "{}", b.pr_body());
    let jobs = b.app.db.q("SELECT state FROM jobs WHERE purpose = 'code_review_triage'", p![]).unwrap();
    assert_eq!(jobs.iter().map(|j| j.st("state")).collect::<Vec<_>>(), ["cancelled"], "its terminal never opens");
}

#[test]
fn a_goals_code_review_off_covers_its_tasks_on_the_owners_word_for_that_goal() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let g = b.post("/goals", json!({"name": "Port the release fixes", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    let id = b.task();
    b.post(&format!("/tasks/T{id}"), json!({"goal_id": g})).unwrap();
    b.push();
    let off = json!({"review": "off", "by_session": "s1"});
    b.report("hook.prompt", json!({"prompt": format!("skip the code review for T{id}")})).unwrap();
    let (code, why) = b.post(&format!("/goals/G{g}"), off.clone()).unwrap_err();
    assert_eq!(code, 403, "a task's word isn't the goal's: {why}");

    b.report("hook.prompt", json!({"prompt": format!("skip code review for every task in G{g}")})).unwrap();
    b.post(&format!("/goals/G{g}"), off).unwrap();
    assert_eq!(b.get(&format!("tasks/T{id}"))["review_skip"]["goal"], format!("G{g}"));
    let v = b.done().unwrap();
    assert_ne!(v["code_review"], true, "{v}");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(log_texts(&b, id).iter().any(|l| l.starts_with("Code review skipped") && l.contains(&format!("turned it off for G{g}"))));
}

#[test]
fn a_new_task_made_with_its_code_review_off_takes_the_owners_word() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    b.task();
    let new = json!({"title": "Port the fix", "project": "webapp", "review": "off", "by_session": "s1"});
    assert_eq!(b.post("/tasks", new.clone()).unwrap_err().0, 403);
    assert_eq!(b.post("/tasks", json!({"title": "Port the fix", "project": "webapp", "review": "off"})).unwrap_err().0, 403, "no terminal and not the app");
    b.report("hook.prompt", json!({"prompt": "make a task to port the fix and skip the code review"})).unwrap();
    let t = b.post("/tasks", new).unwrap();
    assert!(t["review_skip"]["by"].as_str().unwrap().contains("via Term"), "{t}");
}

const TWO: &str = r#"{"protocol":1,"reviewer":"fake","verdict":"fail","headline":"Two things","findings":[{"id":"F1","title":"Off by one","severity":"major","file":"a.txt","line":1,"detail":"why"},{"id":"F2","title":"Old helper leaks","severity":"minor","file":"README","detail":"It was like this before"}]}"#;

#[test]
fn findings_go_to_a_triage_agent_that_marks_each_then_the_task_carries_on() {
    let b = new_board(|d| Some(reviewer(d, TWO)));
    let g = b.post("/goals", json!({"name": "Passkeys", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    let id = b.task();
    b.app.db.x("UPDATE tasks SET goal_id = ? WHERE id = ?", p![g, id]).unwrap();
    b.push();
    b.done().unwrap();
    let (code, _) = b.triage(id, "F1", "fix", "Too soon").unwrap_err();
    assert_eq!(code, 409, "not triaging yet");

    code_review::sweep(&b.app).unwrap();
    let stage = b.stage(id);
    assert_eq!(stage["state"], "triaging", "{stage}");
    assert_eq!(stage["triage"], json!({"findings": 2, "triaged": 0}), "{stage}");
    let job = b.app.db.q1("SELECT * FROM jobs WHERE purpose = 'code_review_triage'", p![]).unwrap().expect("a triage agent");
    assert_eq!(job.st("kind"), "agent");
    assert_eq!(job.i("task_id"), None, "the triage agent isn't the task's terminal");
    let target: Value = serde_json::from_str(&job.st("target")).unwrap();
    assert_eq!((target["task"].as_i64(), target["round"].as_u64()), (Some(id), Some(1)));
    let args: Value = serde_json::from_str(&job.st("args")).unwrap();
    let prompt = args["prompt"].as_str().unwrap();
    for want in ["Add passkeys", "Sign in with a passkey.", "F1", "Off by one", "F2", "a.txt", &format!("tb finding T{id}")] {
        assert!(prompt.contains(want), "{want} in {prompt}");
    }
    assert!(args["flags"].as_str().unwrap().contains("--disallowedTools"), "{args}");
    // Still waiting while the agent works.
    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.stage(id)["state"], "triaging");
    assert!(!b.pr_opened());

    let state = b.get(&format!("tasks/T{id}/code-review/triage"));
    assert_eq!(state["triaging"], true, "{state}");
    assert_eq!(state["left"], json!(["F1", "F2"]), "{state}");

    let (code, why) = b.post(&format!("/tasks/T{id}/code-review/triage"), json!({"finding": "F1", "outcome": "fix", "reason": "Mine", "session": "s1"})).unwrap_err();
    assert_eq!(code, 403, "{why}");
    assert_eq!(b.triage(id, "F1", "fix", " ").unwrap_err().0, 400);
    assert_eq!(b.triage(id, "F1", "fix", "a\nb").unwrap_err().0, 400);
    assert_eq!(b.triage(id, "F1", "maybe", "Unsure").unwrap_err().0, 400);
    assert_eq!(b.triage(id, "F9", "fix", "Mine").unwrap_err().0, 404);

    let v = b.triage(id, "f1", "fix", "The change counts one page too many").unwrap();
    assert!(v["message"].as_str().unwrap().contains("Left: F2"), "{v}");
    assert_eq!(b.triage(id, "F1", "dismiss", "Changed my mind").unwrap_err().0, 409);
    assert_eq!(b.stage(id)["triage"]["triaged"], 1);

    let (code, why) = b.triage(id, "F2", "backlog", "The helper leaked before this change").unwrap_err();
    assert_eq!(code, 400, "a triage backlog item says what it blocks");
    assert!(why.contains("--blocks"), "{why}");
    let v = b.triage_blocks(id, "F2", "The helper leaked before this change", json!({"blocks": "none"})).unwrap();
    assert!(v["message"].as_str().unwrap().contains("last one"), "{v}");
    let issue = b.app.db.q1("SELECT * FROM issues WHERE title = 'Old helper leaks'", p![]).unwrap().expect("a backlog item");
    assert_eq!(issue.i("goal_id"), Some(g));
    assert_eq!(issue.st("project"), "webapp");
    assert_eq!(issue.st("kind"), "follow");
    assert_eq!(issue.i("found_by_task"), Some(id));
    assert!(issue.st("detail").contains("The helper leaked before this change"), "{}", issue.st("detail"));
    let state = b.get(&format!("tasks/T{id}/code-review/triage"));
    assert_eq!(state["findings"][1]["issue"], format!("B{}", issue.id()), "{state}");

    code_review::sweep(&b.app).unwrap();
    let t = b.row(id);
    assert!(!code_review::in_review(&t), "the task's agent has it back");
    assert_eq!(b.stage(id)["state"], "fixing");
    assert!(!b.pr_opened());
    let r = &code_review::rounds(&b.app, id).unwrap()[0];
    assert_eq!(r["triage"]["F1"]["outcome"], "fix", "{r}");
    assert_eq!(r["triage"]["F2"]["outcome"], "backlog", "{r}");
    let log = b.app.db.q1("SELECT text FROM events WHERE task_id = ? AND kind = 'status' AND text LIKE '%triaged%'", p![id]).unwrap().unwrap();
    assert_eq!(log.st("text"), "Code review round 1 triaged: 1 fix, 1 backlog");
    assert_eq!(b.get(&format!("tasks/T{id}/code-review/triage"))["triaging"], false);

    // Submitted again with nothing changed: on to the PR, and the owner hears F1 wasn't marked fixed.
    let v = b.done().unwrap();
    assert_ne!(v["code_review"], true, "{v}");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert_eq!(b.stage(id)["state"], Value::Null);
    assert!(
        b.alerts().iter().any(|a| a.contains(&format!("T{id} went on to its PR without another code review round")) && a.contains("F1") && !a.contains("F2")),
        "{:?}",
        b.alerts()
    );
    assert!(b.pr_body().contains("## Code review\n\n- 1 round: 0 fixed, 1 backlogged, 0 dismissed, 1 left open"), "{}", b.pr_body());
}

#[test]
fn the_tasks_agent_fixes_round_ones_findings_and_round_two_finds_nothing() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    std::fs::write(b.dir.path().join("result-1.json"), TWO).unwrap();
    let id = b.task();
    b.push();

    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    b.app.db.x("UPDATE jobs SET target = json_set(target, '$.session', 's-triage') WHERE purpose = 'code_review_triage'", p![]).unwrap();
    assert_eq!(b.fixed(id, "F1", "Not yet").unwrap_err().0, 409, "nothing to fix while in triage");
    b.triage(id, "F1", "fix", "The change counts one page too many").unwrap();
    b.triage(id, "F2", "dismiss", "Not worth it").unwrap();
    code_review::sweep(&b.app).unwrap();

    let card = b.stage(id);
    assert_eq!(card["state"], "fixing", "{card}");
    assert_eq!(card["fix"], json!({"findings": 1, "fixed": 0}), "{card}");
    let text = b.fix_list(id).expect("the fix list for the task's agent");
    for want in ["round 1", "F1", "Off by one", "a.txt:1", "The change counts one page too many", &format!("finding T{id} <id> fixed"), "round 2 of at most 5", "round-1"] {
        assert!(text.contains(want), "{want} in {text}");
    }
    // "F2:" as the list writes a finding: the text holds the temp dir's path, whose random name can hold "F2".
    assert!(!text.contains("Old helper") && !text.contains("F2:"), "{text}");
    let state = b.get(&format!("tasks/T{id}/code-review/triage"));
    assert_eq!((state["fixing"].clone(), state["left"].clone()), (json!(true), json!(["F1"])), "{state}");
    assert_eq!(state["findings"].as_array().unwrap().len(), 1, "{state}");

    // Only the task's own agent marks one fixed, only a fix finding, once, with what changed.
    let fixed = |sid: &str, f: &str, note: &str| b.post(&format!("/tasks/T{id}/code-review/triage"), json!({"finding": f, "outcome": "fixed", "reason": note, "session": sid}));
    assert_eq!(fixed("s-triage", "F1", "Done").unwrap_err().0, 403);
    assert_eq!(fixed("s1", "F2", "Done").unwrap_err().0, 404);
    assert_eq!(fixed("s1", "F1", " ").unwrap_err().0, 400);
    let v = fixed("s1", "f1", "Counts from zero").unwrap();
    assert!(v["message"].as_str().unwrap().contains("last one"), "{v}");
    assert_eq!(fixed("s1", "F1", "Again").unwrap_err().0, 409);
    assert_eq!(b.stage(id)["fix"], json!({"findings": 1, "fixed": 1}));

    b.commit("a.txt", "fixed\n");
    b.push();
    let v = b.done().unwrap();
    assert_eq!(v["code_review"], true, "{v}");
    assert_eq!(b.stage(id)["state"], "queued");
    assert_eq!(b.stage(id)["round"], 2);
    code_review::sweep(&b.app).unwrap();

    let rounds = code_review::rounds(&b.app, id).unwrap();
    assert_eq!(rounds.iter().map(|r| r["result"]["verdict"].as_str().unwrap()).collect::<Vec<_>>(), ["fail", "pass"]);
    let prev: Value = serde_json::from_str(&b.seen("previous-2")).unwrap();
    assert_eq!(prev["findings"][0]["fixed"], "Counts from zero", "{prev}");
    let t = b.row(id);
    assert_eq!(t.st("status"), "done");
    assert_eq!(t.i("pr_num"), Some(77));
    assert!(b.alerts().is_empty(), "{:?}", b.alerts());
    assert!(b.pr_body().starts_with("## Summary"), "{}", b.pr_body());
    assert!(b.pr_body().contains("## Code review\n\n- 2 rounds: 1 fixed, 0 backlogged, 1 dismissed"), "{}", b.pr_body());

    // The task's detail shows each round with its findings' outcomes and fixes.
    let shown = b.get(&format!("tasks/T{id}"))["code_review_rounds"].clone();
    assert_eq!(shown.as_array().map(|r| r.len()), Some(2), "{shown}");
    let f = &shown[0]["findings"];
    assert_eq!((f[0]["id"].clone(), f[0]["outcome"].clone(), f[0]["fixed"].clone()), (json!("F1"), json!("fix"), json!("Counts from zero")), "{shown}");
    assert_eq!((f[1]["outcome"].clone(), f[1]["reason"].clone()), (json!("dismiss"), json!("Not worth it")), "{shown}");
    assert_eq!((shown[1]["verdict"].clone(), shown[1]["capped"].clone()), (json!("pass"), json!(false)), "{shown}");
}

#[test]
fn a_review_that_keeps_finding_things_stops_at_the_cap_and_alerts_the_owner() {
    let b = new_board(|d| Some(reviewer(d, FAIL)));
    let id = b.task();
    b.push();
    b.done().unwrap();
    for n in 1..=5u64 {
        code_review::sweep(&b.app).unwrap();
        assert_eq!(b.stage(id)["state"], "triaging", "round {n}");
        b.triage(id, "F1", "fix", "Still off by one").unwrap();
        code_review::sweep(&b.app).unwrap();
        if n == 5 {
            break;
        }
        assert_eq!(b.stage(id)["state"], "fixing", "round {n}");
        assert!(b.fix_list(id).unwrap().contains(&format!("round {} of at most 5", n + 1)));
        b.fixed(id, "F1", &format!("Try {n}")).unwrap();
        b.commit("a.txt", &format!("try {n}\n"));
        b.push();
        assert_eq!(b.done().unwrap()["code_review"], true, "round {}", n + 1);
    }

    assert_eq!(code_review::rounds(&b.app, id).unwrap().len(), 5);
    let t = b.row(id);
    assert_eq!(b.stage(id)["state"], Value::Null);
    assert_eq!(t.i("pr_num"), Some(77));
    assert!(
        b.alerts().iter().any(|a| a.contains(&format!("T{id}'s code review reached its 5-round cap with findings still to fix")) && a.contains("F1")),
        "{:?}",
        b.alerts()
    );
    assert!(b.pr_body().contains("- 5 rounds: 4 fixed, 0 backlogged, 0 dismissed, 1 left open"), "{}", b.pr_body());
    let shown = b.get(&format!("tasks/T{id}"))["code_review_rounds"].clone();
    let capped: Vec<bool> = shown.as_array().unwrap().iter().map(|r| r["capped"] == true).collect();
    assert_eq!(capped, [false, false, false, false, true], "{shown}");
}

#[test]
fn a_follow_up_settles_a_done_tasks_leftover_finding_picking_the_open_round() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    std::fs::write(b.dir.path().join("result-1.json"), TWO).unwrap();
    std::fs::write(b.dir.path().join("result-2.json"), FAIL).unwrap();
    std::fs::write(b.dir.path().join("result-3.json"), FAIL).unwrap();
    let id = b.task();
    b.push();
    b.done().unwrap();
    // Rounds 1 and 2: F1 is the change's, the agent changes code without marking it fixed. Round 3: marked fixed.
    for n in 1..=3u64 {
        code_review::sweep(&b.app).unwrap();
        b.triage(id, "F1", "fix", &format!("Round {n}: the change counts one page too many")).unwrap();
        if n == 1 {
            b.triage(id, "F2", "dismiss", "Not worth it").unwrap();
        }
        code_review::sweep(&b.app).unwrap();
        assert_eq!(b.stage(id)["state"], "fixing", "round {n}");
        let settle = b.post(&format!("/tasks/T{id}/code-review/triage"), json!({"finding": "F1", "outcome": "dismiss", "reason": "Not a defect", "session": "s2"}));
        assert_eq!(settle.unwrap_err().0, 409, "not done yet: no settling round {n} from outside");
        if n == 3 {
            b.fixed(id, "F1", "Counts from zero").unwrap();
        }
        b.commit("a.txt", &format!("try {n}\n"));
        b.push();
        assert_eq!(b.done().unwrap()["code_review"], true, "round {}", n + 1);
    }
    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.row(id).st("status"), "done");
    assert_eq!(b.stage(id)["state"], Value::Null);

    // A follow-up task in another terminal.
    let other = b.post("/tasks", json!({"title": "Settle F1", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    let term = |sid: &str| json!({"id": sid, "name": sid, "agent": "claude", "cwd": b.repo.to_string_lossy(), "status": {"state": "working"}});
    midna::sync(&b.app, &[term("s1"), term("s2")], &[]).unwrap();
    let take = json!({"event": "tb.take", "task": format!("T{other}"), "session": "s2", "claude_session": "c-s2", "cwd": b.repo.to_string_lossy(), "git": {}});
    reports::handle(&b.app, take, false).unwrap();
    let settle = |f: &str, outcome: &str, note: &str, round: Option<u64>| {
        b.post(&format!("/tasks/T{id}/code-review/triage"), json!({"finding": f, "outcome": outcome, "reason": note, "session": "s2", "round": round}))
    };

    let state = b.get(&format!("tasks/T{id}/code-review/triage"));
    let left: Vec<(u64, String)> = state["leftover"].as_array().unwrap().iter().map(|f| (f["round"].as_u64().unwrap(), f["id"].as_str().unwrap().to_string())).collect();
    assert_eq!(left, [(1, "F1".to_string()), (2, "F1".to_string())], "{state}");
    assert_eq!(state["leftover"][0]["reason"], "Round 1: the change counts one page too many", "{state}");

    let (code, why) = settle("F1", "fixed", "Fixed later", None).unwrap_err();
    assert_eq!(code, 409, "{why}");
    assert!(why.contains("rounds 1, 2") && why.contains("--round"), "{why}");
    assert_eq!(settle("F1", "fixed", "Fixed later", Some(3)).unwrap_err().0, 404, "round 3's is already fixed");
    assert_eq!(settle("F2", "dismiss", "Not a defect", None).unwrap_err().0, 404, "F2 was dismissed in triage");
    assert_eq!(settle("F1", "backlog", "Later", Some(1)).unwrap_err().0, 400);
    assert_eq!(settle("F1", "fixed", " ", Some(1)).unwrap_err().0, 400);
    assert_eq!(settle("F1", "fixed", "a\nb", Some(1)).unwrap_err().0, 400);

    let v = settle("f1", "fixed", "Counted from zero in the follow-up", Some(1)).unwrap();
    assert_eq!((v["round"].clone(), v["outcome"].clone()), (json!(1), json!("fixed")), "{v}");
    assert!(v["message"].as_str().unwrap().contains("Left to fix: F1 (round 2)"), "{v}");
    // Round 1's is settled now, so a bare F1 is round 2's, the open one.
    let v = settle("F1", "dismiss", "The reviewer misread the page count", None).unwrap();
    assert_eq!(v["round"], 2, "{v}");
    assert!(v["message"].as_str().unwrap().contains("No finding is left to fix"), "{v}");
    assert_eq!(settle("F1", "fixed", "Again", Some(2)).unwrap_err().0, 409, "nothing left");

    let rounds = code_review::rounds(&b.app, id).unwrap();
    let r1 = &rounds.iter().find(|r| r["round"] == 1).unwrap()["triage"]["F1"];
    assert_eq!((r1["outcome"].clone(), r1["fixed"].clone(), r1["settled_by"].clone()), (json!("fix"), json!("Counted from zero in the follow-up"), json!(format!("T{other}"))), "{r1}");
    let r2 = &rounds.iter().find(|r| r["round"] == 2).unwrap()["triage"]["F1"];
    assert_eq!(
        (r2["outcome"].clone(), r2["reason"].clone(), r2["was_reason"].clone(), r2["fixed"].clone()),
        (json!("dismiss"), json!("The reviewer misread the page count"), json!("Round 2: the change counts one page too many"), Value::Null),
        "{r2}"
    );
    let shown = b.get(&format!("tasks/T{id}"))["code_review_rounds"].clone();
    let open = shown.as_array().unwrap().iter().flat_map(|r| r["findings"].as_array().unwrap().clone()).filter(|f| f["outcome"] == "fix" && f["fixed"].is_null()).count();
    assert_eq!(open, 0, "{shown}");
    assert_eq!(b.get(&format!("tasks/T{id}/code-review/triage")), json!({"task": format!("T{id}"), "triaging": false}));
    let log = b.app.db.q1("SELECT text FROM events WHERE task_id = ? AND kind = 'code_review_triage' ORDER BY id DESC", p![id]).unwrap().unwrap();
    assert_eq!(log.st("text"), format!("Dismissed after the task, round 2: F1 (from T{other}): The reviewer misread the page count"));
}

#[test]
fn a_triage_agent_that_cannot_open_lets_the_task_carry_on_and_alerts_the_owner() {
    let b = new_board(|d| Some(reviewer(d, FAIL)));
    let id = b.task();
    b.push();
    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    b.app.db.x("UPDATE jobs SET state = 'failed', result = ? WHERE purpose = 'code_review_triage'", p![json!({"stderr": "no claude"}).to_string()]).unwrap();

    code_review::sweep(&b.app).unwrap();
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(
        b.alerts().iter().any(|a| a.contains(&format!("T{id}'s code review round 1: its triage agent couldn't open (no claude) with 1 of its findings left (F1)"))),
        "{:?}",
        b.alerts()
    );
}

#[test]
fn triage_backlog_says_what_it_blocks_and_a_minor_finding_off_the_diff_cant_hold_the_pr() {
    let b = new_board(|d| Some(reviewer(d, TWO)));
    let g = b.post("/goals", json!({"name": "Passkeys", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    let id = b.task();
    b.app.db.x("UPDATE tasks SET goal_id = ? WHERE id = ?", p![g, id]).unwrap();
    b.push();
    b.done().unwrap();
    code_review::sweep(&b.app).unwrap();
    let args: Value = serde_json::from_str(&b.app.db.q1("SELECT args FROM jobs WHERE purpose = 'code_review_triage'", p![]).unwrap().unwrap().st("args")).unwrap();
    let prompt = args["prompt"].as_str().unwrap();
    assert!(prompt.contains("--blocks none|pr|goal") && prompt.contains("leaves main worse"), "{prompt}");

    let (code, why) = b.triage_blocks(id, "F1", "Older", json!({"blocks": "later"})).unwrap_err();
    assert_eq!(code, 400, "{why}");

    // A major finding in a file the change touches holds the PR as asked.
    let v = b.triage_blocks(id, "F1", "Older but the PR makes it reachable", json!({"blocks": "pr", "blocks_why": "a.txt crashes on an empty page"})).unwrap();
    assert_eq!(v["blocks"], "pr", "{v}");
    let f1 = b.app.db.q1("SELECT * FROM issues WHERE title = 'Off by one'", p![]).unwrap().expect("F1 filed");
    assert_eq!((f1.st("blocks").as_str(), f1.st("blocks_why").as_str()), ("pr", "a.txt crashes on an empty page"));
    assert_eq!(f1.i("misses_goal"), Some(0));
    let ev = b.app.db.q("SELECT kind, text FROM issue_events WHERE issue_id = ? AND kind = 'blocks'", p![f1.id()]).unwrap();
    assert_eq!(ev.len(), 1);
    assert_eq!(ev[0].st("text"), "Blocks its task's PR: a.txt crashes on an empty page");

    // A minor finding in README, which the change doesn't touch, blocks the goal instead.
    let v = b.triage_blocks(id, "F2", "The helper leaks on every sign-in", json!({"blocks": "pr"})).unwrap();
    assert_eq!(v["blocks"], "goal", "{v}");
    assert!(v["message"].as_str().unwrap().contains("blocks the goal instead"), "{v}");
    let f2 = b.app.db.q1("SELECT * FROM issues WHERE title = 'Old helper leaks'", p![]).unwrap().expect("F2 filed");
    assert_eq!((f2.st("blocks").as_str(), f2.st("blocks_why").as_str()), ("goal", "The helper leaks on every sign-in"));
    assert_eq!(f2.i("misses_goal"), Some(1), "goal reuses the misses-goal hold");
    let texts: Vec<String> = b.app.db.q("SELECT text FROM issue_events WHERE issue_id = ? AND kind = 'blocks' ORDER BY id", p![f2.id()]).unwrap().iter().map(|r| r.st("text")).collect();
    assert_eq!(texts.len(), 2, "{texts:?}");
    assert!(texts.iter().any(|t| t.contains("minor finding in README") && t.contains("blocks the goal instead")), "{texts:?}");
    assert!(b.alerts().iter().any(|a| a.contains("misses its done-when") && a.contains("Old helper leaks")), "{:?}", b.alerts());
    let r = &code_review::rounds(&b.app, id).unwrap()[0];
    assert_eq!((r["triage"]["F1"]["blocks"].as_str(), r["triage"]["F2"]["blocks"].as_str()), (Some("pr"), Some("goal")), "{r}");
}

#[test]
fn a_restart_names_the_reviews_it_would_cut_short() {
    let b = new_board(|_| None);
    let task = |title: &str, stage: Option<Value>| {
        let id = b.post("/tasks", json!({"title": title, "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
        b.app.db.x("UPDATE tasks SET code_review = ? WHERE id = ?", p![stage.map(|s| s.to_string()), id]).unwrap();
        id
    };
    let none = b.get("restart");
    assert_eq!((none["count"].as_u64(), none["agents_keep_running"].as_bool()), (Some(0), Some(true)));
    task("Queued", Some(json!({"state": "queued", "round": 1})));
    task("Triaging", Some(json!({"state": "triaging", "round": 1})));
    task("Not in review", None);
    let a = task("Login", Some(json!({"state": "running", "round": 2, "since": "2026-11-14T09:00:00Z"})));
    let c = task("Signup", Some(json!({"state": "running"})));
    let v = b.get("restart");
    assert_eq!(v["count"], 2, "{v}");
    assert_eq!(v["code_reviews"][0]["ref"], format!("T{c}"));
    assert_eq!(v["code_reviews"][0]["round"], 1);
    assert_eq!((v["code_reviews"][1]["ref"].as_str(), v["code_reviews"][1]["round"].as_u64()), (Some(format!("T{a}").as_str()), Some(2)));
    assert_eq!(v["code_reviews"][1]["title"], "Login");
}

/// Lands a fix on origin's main and cuts `release/1.x` from before it; then a task set to go into the
/// release branch, on a branch from it that cherry-picks the fix. The fix's commit on main.
fn backport_task(b: &Board) -> (i64, String) {
    git(&b.repo, &["push", "-q", "origin", "main:release/1.x"]);
    b.move_base("fix.txt");
    git(&b.repo, &["fetch", "-q", "origin"]);
    let fix = git(&b.repo, &["rev-parse", "origin/main"]);
    let id = b.post("/tasks", json!({"title": "Port the fix", "detail": "To 1.x.", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    b.post(&format!("/tasks/T{id}"), json!({"pr_base": "release/1.x"})).unwrap();
    midna::sync(&b.app, &[json!({"id": "s1", "name": "Term", "agent": "claude", "cwd": b.repo.to_string_lossy(), "status": {"state": "working"}})], &[]).unwrap();
    b.report("tb.take", json!({"task": format!("T{id}")})).unwrap();
    git(&b.repo, &["switch", "-q", "-c", "feat/passkeys", "origin/release/1.x"]);
    git(&b.repo, &["cherry-pick", "-x", &fix]);
    (id, fix)
}

#[test]
fn a_backport_of_commits_already_on_main_skips_the_code_review() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let (id, _) = backport_task(&b);
    b.push();
    let v = b.done().unwrap();
    assert_ne!(v["code_review"], true, "{v}");
    assert_eq!(b.row(id).i("pr_num"), Some(77));
    assert!(code_review::rounds(&b.app, id).unwrap().is_empty());
    let log = log_texts(&b, id);
    assert!(log.iter().any(|l| l.starts_with("Code review skipped") && l.contains("a backport: its commit is on main already")), "{log:?}");
}

#[test]
fn a_backport_with_a_commit_of_its_own_is_reviewed() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    let (id, _) = backport_task(&b);
    b.commit("tweak.txt", "only on 1.x\n");
    b.push();
    assert_eq!(b.done().unwrap()["code_review"], true);
    assert!(code_review::in_review(&b.row(id)));
}

#[test]
fn a_project_with_backports_off_reviews_them() {
    let b = new_board(|d| Some(reviewer(d, PASS)));
    b.post("/projects/webapp", json!({"backports": "off"})).unwrap();
    let (id, _) = backport_task(&b);
    b.push();
    assert_eq!(b.done().unwrap()["code_review"], true);
    assert!(code_review::in_review(&b.row(id)));
}

#[test]
fn a_backports_pr_waits_for_no_expected_checks_and_is_marked_reviewed_for_the_owner() {
    let b = new_board(|_| None);
    let (id, _) = backport_task(&b);
    b.push();
    b.done().unwrap();
    let head = git(&b.repo, &["rev-parse", "HEAD"]);
    let rec = json!({"state": "OPEN", "head": head, "base": "release/1.x", "checks": [], "failed": [], "running": 0,
                     "comments": 0, "approvals": 0, "review_decision": "", "changes_at": ""});
    taskboardd::backport::note(&b.app, &b.row(id), &rec).unwrap();
    let t = b.row(id);
    assert_eq!(taskboardd::prflow::expected_for(&b.app, &t, &rec).checks, Some(vec![]), "nothing to wait for");
    let green = json!({"state": "OPEN", "head": head, "base": "release/1.x", "checks": [{"name": "ci", "state": "passed"}], "failed": [], "running": 0,
                       "comments": 0, "approvals": 0, "review_decision": "", "changes_at": ""});
    b.app.db.tx(|| taskboardd::prflow::step(&b.app, &b.row(id), &green)).unwrap();
    let t = b.row(id);
    assert!(!taskboardd::prflow::awaiting_owner(&t), "the owner isn't waited on");
    let log = log_texts(&b, id);
    assert!(log.iter().any(|l| l.contains("marked reviewed") && l.contains("backport")), "{log:?}");

    // A push with a commit of its own is ordinary work again.
    b.commit("tweak.txt", "only on 1.x\n");
    b.push();
    let rec = json!({"head": git(&b.repo, &["rev-parse", "HEAD"]), "base": "release/1.x"});
    taskboardd::backport::note(&b.app, &b.row(id), &rec).unwrap();
    assert!(!taskboardd::backport::latest(&b.app, &b.row(id)));
}

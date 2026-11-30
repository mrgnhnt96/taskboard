//! PR builds read from Azure DevOps (`azure_checks.rs`): a build still queued in Azure, which the PR
//! host doesn't show yet, holds the merge past `expected_wait_mins`; a finished one reads as passed or
//! failed; with none in Azure the expected wait runs out as before, sooner for a stacked PR when the
//! project says so. The host's statuses are read only for checks Azure doesn't post, and a build
//! event steps the PR without reading it from the host.

use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::{Config, PrProject};
use taskboardd::prhost::bitbucket::Http;
use taskboardd::prhost::limit::{self, Gate};
use taskboardd::prhost::{self, Check, FakeHost, HostResult, Record, Reviewer};
use taskboardd::util::{now_ts, RowExt};
use taskboardd::{azure_checks, board, midna, prflow, reports};

const BB: &str = "https://bitbucket.org/acme/webapp/pull-requests/9";
const HEAD: &str = "abc123def456";

/// Azure's Build API for tests: answers every builds query with `builds` and counts the calls, through
/// an Azure DevOps account's rate-limit gate when it has one.
#[derive(Default)]
struct FakeAzure {
    builds: Mutex<Vec<Value>>,
    calls: Mutex<Vec<String>>,
    fails: Mutex<bool>,
    gate: Option<Gate>,
}

impl Http for FakeAzure {
    fn call(&self, m: &str, url: &str, _b: Option<&Value>) -> HostResult<Value> {
        self.calls.lock().push(url.to_string());
        if *self.fails.lock() {
            return Err("Azure DevOps answered 503".into());
        }
        let v = json!({"value": self.builds.lock().clone()});
        match &self.gate {
            Some(g) => g.request(m, url, || Ok((v, None))),
            None => Ok(v),
        }
    }
}

impl FakeAzure {
    fn set(&self, status: &str, result: Option<&str>) {
        *self.builds.lock() = vec![json!({
            "id": 42, "status": status, "result": result, "sourceVersion": format!("{HEAD}0000"),
            "queueTime": "2026-11-20T19:10:00Z", "definition": {"id": 16, "name": "Roon Mobile"},
            "_links": {"web": {"href": "https://dev.azure.com/roonlabs/proj/_build/results?buildId=42"}}
        })];
    }
}

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
    azure: Arc<FakeAzure>,
}

fn board_with(f: impl FnOnce(&mut PrProject)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    cfg.pr.watch = true;
    cfg.pr.agents_merge = Some(true);
    let mut rules = PrProject {
        approvals: Some(1),
        expected: Some(vec!["roon_mobile".into()]),
        expected_wait_mins: Some(30.0),
        azure_project: Some("https://dev.azure.com/roonlabs/proj".into()),
        azure_pipelines: Some([("roon_mobile".to_string(), 16)].into_iter().collect()),
        ..Default::default()
    };
    f(&mut rules);
    cfg.pr.projects.insert("webapp".into(), rules);
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let azure = Arc::new(FakeAzure::default());
    azure_checks::install(&app, azure.clone());
    Board { app, dir, azure }
}

/// A board whose Azure reads go through an Azure DevOps account's rate-limit gate of their own.
fn gated_board() -> Board {
    let mut b = board_with(|_| {});
    let key = format!("azure devops:test-{}", b.dir.path().display());
    b.azure = Arc::new(FakeAzure { gate: Some(Gate::new("azure devops", key)), ..Default::default() });
    azure_checks::install(&b.app, b.azure.clone());
    b
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Result<Value, String> {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).map_err(|e| e.message)
    }
    fn pr_task(&self) -> i64 {
        let id = self.post("/tasks", json!({"title": "Ship it", "detail": "Do it.", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
        let repo = self.dir.path().join("webapp").to_string_lossy().to_string();
        midna::sync(&self.app, &[json!({"id": "s1", "name": "Term s1", "agent": "claude", "cwd": repo, "status": {"state": "working"}})], &[]).unwrap();
        for (event, extra) in [("tb.take", json!({"task": format!("T{id}")})), ("tb.done", json!({"summary": "Done", "pr": BB}))] {
            let mut b = json!({"event": event, "session": "s1", "claude_session": "c-s1", "cwd": "", "git": {}});
            for (k, v) in extra.as_object().unwrap() {
                b[k] = v.clone();
            }
            reports::handle(&self.app, b, false).unwrap();
        }
        id
    }
    fn phase(&self, id: i64) -> String {
        board::get_task(&self.app, id).unwrap().st("pr_phase")
    }
    fn flow(&self, id: i64) -> Value {
        serde_json::from_str(&board::get_task(&self.app, id).unwrap().st("pr_flow")).unwrap()
    }
    fn poll(&self) {
        prflow::refresh(&self.app).unwrap();
    }
    /// The push was first seen `mins` ago, and Azure was last asked long enough ago to ask again.
    fn age(&self, id: i64, mins: f64) {
        let mut runs = self.flow(id)["azure_runs"].clone();
        if let Some(e) = runs.get_mut(HEAD) {
            e["at"] = json!("2000-01-01T00:00:00Z");
        }
        prflow::merge_flow(&self.app, id, vec![("head_at", json!({HEAD: now_ts() - mins * 60.0})), ("azure_runs", runs)]).unwrap();
    }
    fn merge(&self, id: i64) -> Result<Value, String> {
        self.post(&format!("/tasks/T{id}/pr/merge"), json!({"agent": true, "who": "The agent"}))
    }
}

/// An approved PR with no checks on the host yet.
fn approved(base: &str) -> Record {
    Record {
        state: "OPEN".into(),
        title: "Hide the spinner".into(),
        author: "me".into(),
        head: HEAD.into(),
        branch: "fix/RRD-6420-hidden-spinner-ticker".into(),
        base: base.into(),
        base_head: "b1".into(),
        reviewers: vec![Reviewer { user: "rev".into(), name: "Rev".into(), state: "approved".into(), requested: true, ..Default::default() }],
        approvals: 1,
        ..Default::default()
    }
}

fn host(b: &Board, rec: Record) -> Arc<FakeHost> {
    let h = FakeHost::new("bitbucket", rec);
    prhost::install(&b.app, h.clone());
    h
}

fn checks(b: &Board, id: i64) -> Vec<Value> {
    b.flow(id)["rec"]["checks"].as_array().cloned().unwrap_or_default()
}

#[test]
fn a_build_queued_in_azure_holds_the_merge_past_the_expected_wait() {
    let b = board_with(|_| {});
    let id = b.pr_task();
    let h = host(&b, approved("main"));
    // The host's statuses say otherwise: they aren't read.
    h.rec.lock().checks = vec![Check { name: "roon_mobile".into(), state: "passed".into(), url: None, at: None }];
    b.azure.set("notStarted", None);
    b.poll();
    assert_eq!(b.phase(id), "checks");
    let c = checks(&b, id);
    assert_eq!(c.len(), 1);
    assert_eq!((c[0]["name"].as_str(), c[0]["state"].as_str()), (Some("roon_mobile"), Some("running")));
    assert_eq!(b.flow(id)["rec"]["builds_from"], "azure");
    assert_eq!(c[0]["url"], "https://dev.azure.com/roonlabs/proj/_build/results?buildId=42");
    let calls = b.azure.calls.lock().clone();
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[0].contains("_apis/build/builds?branchName=refs/heads/fix/RRD-6420-hidden-spinner-ticker&"), "{}", calls[0]);
    assert!(calls[1].contains("branchName=refs/pull/9/merge&"), "{}", calls[1]);
    assert!(h.calls().iter().any(|c| c == "read without checks") && !h.calls().iter().any(|c| c.starts_with("checks ")), "{:?}", h.calls());

    // Past expected_wait_mins the build is still queued: it still holds the stage and the merge.
    b.age(id, 45.0);
    b.poll();
    assert_eq!(b.phase(id), "checks");
    let e = b.merge(id).unwrap_err();
    assert!(e.contains("checks are still running: roon_mobile"), "{e}");
    assert!(!h.calls().iter().any(|c| c.starts_with("merge")), "{:?}", h.calls());

    // It starts, then passes: Azure says so, whatever the host shows.
    h.rec.lock().checks[0].state = "failed".into();
    b.azure.set("inProgress", None);
    b.poll();
    assert_eq!(checks(&b, id)[0]["state"], "running");
    b.azure.set("completed", Some("succeeded"));
    b.poll();
    assert_eq!(b.phase(id), "merge");
    b.merge(id).unwrap();
    assert!(!h.calls().iter().any(|c| c.starts_with("checks ")), "{:?}", h.calls());
}

#[test]
fn a_finished_azure_build_reads_as_passed_or_failed() {
    let b = board_with(|_| {});
    let id = b.pr_task();
    host(&b, approved("main"));
    b.azure.set("completed", Some("failed"));
    b.poll();
    let c = checks(&b, id);
    assert_eq!(c[0]["state"], "failed");
    assert_eq!(b.flow(id)["rec"]["failed"], json!(["roon_mobile"]));
    let e = b.merge(id).unwrap_err();
    assert!(e.contains("checks failed: roon_mobile"), "{e}");

    let b = board_with(|_| {});
    let id = b.pr_task();
    let h = host(&b, approved("main"));
    b.azure.set("completed", Some("succeeded"));
    b.poll();
    assert_eq!(checks(&b, id)[0]["state"], "passed");
    assert_eq!(b.phase(id), "merge", "a passed build is the expected check, so nothing waits");
    b.merge(id).unwrap();
    assert!(h.calls().iter().any(|c| c.starts_with("merge")));
}

#[test]
fn with_no_build_in_azure_the_expected_wait_runs_out_as_before() {
    let b = board_with(|_| {});
    let id = b.pr_task();
    host(&b, approved("main"));
    b.poll();
    assert_eq!(b.phase(id), "checks");
    assert!(checks(&b, id).is_empty());
    assert_eq!(b.flow(id)["azure_runs"][HEAD]["runs"]["roon_mobile"], Value::Null);
    let e = b.merge(id).unwrap_err();
    assert!(e.contains("expected checks haven't posted: roon_mobile (it waits up to 30 min"), "{e}");
    b.age(id, 31.0);
    b.poll();
    assert_eq!(b.phase(id), "merge");
    b.merge(id).unwrap();
}

#[test]
fn a_stacked_pr_with_no_build_in_azure_waits_only_its_own_wait() {
    let b = board_with(|r| r.azure_stacked_wait_mins = Some(5.0));
    let repo = b.dir.path().join("webapp");
    let git = |args: &[&str]| assert!(std::process::Command::new("git").arg("-C").arg(&repo).args(args).output().unwrap().status.success(), "git {args:?}");
    git(&["init", "-q"]);
    git(&["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/main"]);
    let id = b.pr_task();
    let h = host(&b, approved("feature/tickers"));
    b.poll();
    assert_eq!(b.flow(id)["azure_runs"][HEAD]["stacked"], true);
    b.age(id, 6.0);
    b.poll();
    assert_eq!(b.phase(id), "merge", "a stacked PR with no build in Azure stops waiting after 5 minutes");

    // Into the default branch the full wait holds.
    h.rec.lock().base = "main".into();
    b.age(id, 6.0);
    b.poll();
    assert_eq!(b.flow(id)["azure_runs"][HEAD]["stacked"], false);
    assert_eq!(b.phase(id), "checks");

    // A stacked PR whose build is queued still waits for it.
    h.rec.lock().base = "feature/tickers".into();
    b.azure.set("notStarted", None);
    b.age(id, 45.0);
    b.poll();
    assert_eq!(b.phase(id), "checks");
}

#[test]
fn the_host_s_statuses_are_read_only_for_checks_azure_doesn_t_post() {
    // Expected only Azure's pipeline: the host's other checks aren't read.
    let b = board_with(|_| {});
    let id = b.pr_task();
    let h = host(&b, approved("main"));
    h.rec.lock().checks = vec![Check { name: "sonar".into(), state: "failed".into(), url: None, at: None }];
    b.azure.set("completed", Some("succeeded"));
    b.poll();
    let names: Vec<String> = checks(&b, id).iter().map(|c| c["name"].as_str().unwrap().to_string()).collect();
    assert_eq!(names, vec!["roon_mobile"]);
    assert!(!h.calls().iter().any(|c| c.starts_with("checks ")), "{:?}", h.calls());
    assert_eq!(b.phase(id), "merge");

    // Expected another bot's check too: the host's statuses are read for it, and Azure's build counts
    // over the host's of the same name.
    let b = board_with(|r| r.expected = Some(vec!["roon_mobile".into(), "sonar".into()]));
    let id = b.pr_task();
    let h = host(&b, approved("main"));
    h.rec.lock().checks = vec![
        Check { name: "sonar".into(), state: "passed".into(), url: None, at: None },
        Check { name: "roon_mobile".into(), state: "failed".into(), url: None, at: None },
    ];
    b.azure.set("completed", Some("succeeded"));
    b.poll();
    let got: Vec<(String, String)> = checks(&b, id).iter().map(|c| (c["name"].as_str().unwrap().into(), c["state"].as_str().unwrap().into())).collect();
    assert_eq!(got, vec![("roon_mobile".to_string(), "passed".to_string()), ("sonar".to_string(), "passed".to_string())]);
    assert!(h.calls().iter().any(|c| c == &format!("checks {HEAD}")), "{:?}", h.calls());
    assert_eq!(b.phase(id), "merge");
}

#[test]
fn when_azure_can_t_be_read_the_host_s_statuses_count() {
    let b = board_with(|_| {});
    let id = b.pr_task();
    let h = host(&b, approved("main"));
    h.rec.lock().checks = vec![Check { name: "roon_mobile".into(), state: "running".into(), url: None, at: None }];
    *b.azure.fails.lock() = true;
    b.poll();
    let c = checks(&b, id);
    assert_eq!((c.len(), c[0]["state"].as_str()), (1, Some("running")));
    assert!(b.flow(id)["rec"]["builds_from"].is_null());
    assert!(h.calls().iter().any(|c| c == &format!("checks {HEAD}")), "{:?}", h.calls());
    assert_eq!(b.phase(id), "checks");
}

#[test]
fn a_build_event_steps_the_pr_without_reading_it_from_the_host() {
    let b = board_with(|_| {});
    let id = b.pr_task();
    let h = host(&b, approved("main"));
    b.azure.set("inProgress", None);
    b.poll();
    assert_eq!(b.phase(id), "checks");
    let reads = *h.reads.lock();

    b.azure.set("completed", Some("succeeded"));
    let v = b.post("/prs/event", json!({"url": BB, "kind": "build", "state": "succeeded", "head": HEAD, "provider": "azure"})).unwrap();
    assert_eq!((v["applied"].as_bool(), v["refreshed"].as_bool()), (Some(true), Some(true)), "{v}");
    assert_eq!(*h.reads.lock(), reads, "the PR isn't read from the host again");
    assert_eq!(checks(&b, id)[0]["state"], "passed");
    assert_eq!(b.phase(id), "merge");

    // A build of another commit reads the PR as before.
    b.post("/prs/event", json!({"url": BB, "kind": "build", "state": "started", "head": "ffff0000", "provider": "azure"})).unwrap();
    assert_eq!(*h.reads.lock(), reads + 1);
}

#[test]
fn the_poll_reads_the_builds_from_azure_while_the_host_says_nothing_changed() {
    let b = board_with(|_| {});
    let id = b.pr_task();
    let h = host(&b, approved("main"));
    *h.stamp.lock() = Some("s1".into());
    b.azure.set("inProgress", None);
    b.poll();
    assert_eq!(b.phase(id), "checks");
    let reads = *h.reads.lock();

    // Within a minute of the last read the kept record stands.
    b.azure.set("completed", Some("failed"));
    b.poll();
    assert_eq!(checks(&b, id)[0]["state"], "running");
    prflow::merge_flow(&b.app, id, vec![("azure_read_at", json!("2000-01-01T00:00:00Z"))]).unwrap();
    b.poll();
    assert_eq!(checks(&b, id)[0]["state"], "failed");
    assert_eq!(b.flow(id)["rec"]["failed"], json!(["roon_mobile"]));
    assert_eq!(*h.reads.lock(), reads, "the stamp held, so the PR wasn't read from the host in full");
}

#[test]
fn tb_pr_limits_counts_the_azure_reads() {
    let b = gated_board();
    b.pr_task();
    host(&b, approved("main"));
    b.azure.set("inProgress", None);
    b.poll();
    let counted = limit::status().iter().any(|a| a["host"] == "azure devops" && a["calls_by_reader"][azure_checks::PR_BUILDS] == 2);
    assert!(counted, "{:#?}", limit::status());
}

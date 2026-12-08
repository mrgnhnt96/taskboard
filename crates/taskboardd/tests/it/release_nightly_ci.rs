//! A release line's nightly runs read straight from the project's CI (Azure Pipelines here), as PR
//! builds are: a new line starts with the CI's past nightlies, a run the stream never sent (its relay was
//! idle) comes in on the next read, and none of it goes near the master-break watch.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::azure_checks;
use taskboardd::config::{Config, PrProject};
use taskboardd::prhost::bitbucket::Http;
use taskboardd::prhost::HostResult;
use taskboardd::util::RowExt;
use taskboardd::{board, p, release_lines, release_stages};

/// Azure's Build API: the nightly pipeline's definition by name, and its builds newest first.
#[derive(Default)]
struct FakeAzure {
    builds: Mutex<Vec<Value>>,
    calls: Mutex<Vec<String>>,
}

impl Http for FakeAzure {
    fn call(&self, _m: &str, url: &str, _b: Option<&Value>) -> HostResult<Value> {
        self.calls.lock().push(url.to_string());
        if url.contains("/_apis/build/definitions?") {
            return Ok(json!({"value": [{"id": 42, "name": "App Nightly"}]}));
        }
        Ok(json!({"value": self.builds.lock().clone()}))
    }
}

fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git").arg("-C").arg(repo).args(["-c", "user.name=T", "-c", "user.email=t@example.com"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn commit(repo: &Path, subject: &str) -> String {
    git(repo, &["commit", "--allow-empty", "-q", "-m", subject]);
    git(repo, &["rev-parse", "HEAD"])
}

/// A build of the nightly pipeline, as Azure lists it.
fn build(id: i64, sha: &str, day: &str, branch: &str, reason: &str, result: &str) -> Value {
    json!({"id": id, "buildNumber": format!("{}.1", day.replace('-', "")), "status": "completed", "result": result,
           "reason": reason, "sourceBranch": branch, "sourceVersion": sha, "definition": {"id": 42, "name": "App Nightly"},
           "queueTime": format!("{day}T05:00:00Z"), "startTime": format!("{day}T05:20:00Z"), "finishTime": format!("{day}T06:05:00Z"),
           "requestedFor": {"displayName": "Nightly Service", "uniqueName": "svc-nightly@acme.dev"},
           "_links": {"web": {"href": format!("https://dev.azure.com/acme/app/_build/results?buildId={id}")}}})
}

struct Board {
    app: Arc<App>,
    azure: Arc<FakeAzure>,
    repo: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    cfg.pr.azure_token_env = "TB_TEST_NO_AZURE_TOKEN".into();
    cfg.pr.projects.insert("mono".into(), PrProject { azure_project: Some("acme/app".into()), ..Default::default() });
    let app = App::for_tests(cfg);
    let repo = dir.path().join("mono");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    commit(&repo, "First");
    app.db.set_setting("midna_projects", Some(&json!([{"name": "mono", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let azure = Arc::new(FakeAzure::default());
    azure_checks::install(&app, azure.clone());
    Board { app, azure, repo, _dir: dir }
}

fn call(app: &App, method: &str, path: &str, body: Value) -> Value {
    api::dispatch(app, method, path, &Query::new(), &body).unwrap_or_else(|e| panic!("{method} {path}: {}", e.message))
}

fn task(app: &App, title: &str, pr: i64) -> i64 {
    let id = call(app, "POST", "/tasks", json!({"title": title, "detail": "Do it.", "project": "mono"}))["id"].as_i64().unwrap();
    let f = vec![
        ("status", json!("done")),
        ("finished_at", json!(taskboardd::util::now_iso())),
        ("pr_num", json!(pr)),
        ("pr_url", json!(format!("https://github.com/acme/mono/pull/{pr}"))),
        ("pr_phase", json!("merged")),
    ];
    board::update_task(app, id, f).unwrap();
    id
}

/// The line's nightly releases, oldest first: (name, tasks).
fn nightlies(app: &App, line: &str) -> Vec<(String, Vec<String>)> {
    let q: Query = [("project", "mono"), ("line", line), ("channel", "nightly")].iter().map(|(k, v)| (k.to_string(), v.to_string())).collect();
    let v = api::dispatch(app, "GET", "/releases", &q, &json!({})).unwrap();
    let mut out: Vec<(String, Vec<String>)> = v["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let shown = call(app, "GET", &format!("/releases/{}", r["ref"].as_str().unwrap()), json!({}));
            let tasks = shown["groups"].as_array().unwrap().iter().flat_map(|g| g["tasks"].as_array().unwrap().iter().map(|t| t["ref"].as_str().unwrap().to_string())).collect();
            (r["name"].as_str().unwrap().to_string(), tasks)
        })
        .collect();
    out.reverse();
    out
}

/// Every line, as the board's sweep looks at them once their CI read is due.
fn sweep(app: &App) {
    app.db.x("UPDATE release_lines SET checked_at = NULL", p![]).unwrap();
    release_lines::sweep(app).unwrap();
}

#[test]
fn a_line_reads_its_past_nightlies_from_azure_and_picks_up_a_run_the_relay_missed() {
    let b = new_board();
    call(&b.app, "POST", "/projects/mono", json!({"releases": "on"}));
    call(&b.app, "POST", "/releases/lines", json!({"name": "app", "tags": "app_*", "nightly": "App Nightly", "nightly_window": "05:00-06:00", "project": "mono"}));
    let one = task(&b.app, "One", 1);
    let c1 = commit(&b.repo, "Merge pull request #1 from acme/feat/one");
    let pr_head = commit(&b.repo, "PR head, never on main");
    git(&b.repo, &["reset", "-q", "--hard", &c1]);
    // Past runs, newest first: a pull request's build, a failed one, a daytime one outside the window, the nightly.
    let mut day = build(103, &c1, "2026-12-05", "refs/heads/main", "manual", "succeeded");
    day["startTime"] = json!("2026-12-05T14:00:00Z");
    *b.azure.builds.lock() = vec![
        build(104, &pr_head, "2026-12-06", "refs/pull/7/merge", "pullRequest", "succeeded"),
        day,
        build(102, &c1, "2026-12-04", "refs/heads/main", "manual", "failed"),
        build(101, &c1, "2026-12-03", "refs/heads/main", "manual", "succeeded"),
    ];
    sweep(&b.app);

    let calls = b.azure.calls.lock().clone();
    assert!(calls[0].starts_with("https://dev.azure.com/acme/app/_apis/build/definitions?name=App%20Nightly&"), "{calls:?}");
    assert!(calls[1].contains("definitions=42&branchName=refs/heads/main&") && calls[1].contains(&format!("$top={}", release_stages::BACKFILL_MAX)), "a new line reads further back: {calls:?}");
    let first = release_stages::nightly_name("2026-12-03", "101");
    assert_eq!(nightlies(&b.app, "app"), vec![(first.clone(), vec![format!("T{one}")])], "the window drops the daytime run; the PR's and the failed one never count");
    let line = b.app.db.q1("SELECT * FROM release_lines WHERE name = 'app'", p![]).unwrap().unwrap();
    assert!(line.s("nightly_backfill").is_some());
    let kept = b.app.db.q1("SELECT * FROM line_runs WHERE run = '101'", p![]).unwrap().unwrap();
    assert_eq!((kept.st("alias"), kept.st("requested_by")), ("20261203.1".to_string(), "Nightly Service <svc-nightly@acme.dev>".to_string()));
    assert_eq!(kept.st("url"), "https://dev.azure.com/acme/app/_build/results?buildId=101");

    // Nothing went through the stream, so the master-break watch heard of none of it.
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM stream_events", p![]).unwrap(), 0);
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM breaks", p![]).unwrap(), 0);

    // Overnight the relay was idle: the stream never sent the next nightly, but the next read lists it.
    let two = task(&b.app, "Two", 2);
    let c2 = commit(&b.repo, "Merge pull request #2 from acme/feat/two");
    b.azure.builds.lock().insert(0, build(105, &c2, "2026-12-07", "refs/heads/main", "schedule", "partiallySucceeded"));
    b.azure.calls.lock().clear();
    sweep(&b.app);
    assert!(b.azure.calls.lock().iter().any(|c| c.contains("$top=20&")), "later reads list the newest runs");
    let second = release_stages::nightly_name("2026-12-07", "105");
    assert_eq!(nightlies(&b.app, "app"), vec![(first, vec![format!("T{one}")]), (second.clone(), vec![format!("T{two}")])]);

    // The relay wakes and sends that build late, without a build id: it's the same run, not another.
    let late = json!({"v": 1, "id": "relay-9", "kind": "build", "at": "2026-12-07T06:05:00Z", "source": "ci-relay", "repo": "acme/mono",
                      "branch": "main", "head": c2, "state": "passed", "pipeline": "App Nightly",
                      "url": "https://dev.azure.com/acme/app/_build/results?buildId=105"});
    let r = call(&b.app, "POST", "/stream/events", late);
    assert!(r["results"][0]["result"].get("nightly").is_none(), "{r}");
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM line_runs", p![]).unwrap(), 3, "101, the daytime 103 and 105");
    assert_eq!(nightlies(&b.app, "app").len(), 2);
}

#[test]
fn each_line_of_a_project_reads_its_own_nightly_on_a_sweep() {
    let b = new_board();
    call(&b.app, "POST", "/projects/mono", json!({"releases": "on"}));
    for name in ["app", "watch"] {
        call(&b.app, "POST", "/releases/lines", json!({"name": name, "tags": format!("{name}_*"), "nightly": "42", "project": "mono"}));
    }
    let c1 = commit(&b.repo, "Merge pull request #1 from acme/feat/one");
    *b.azure.builds.lock() = vec![build(201, &c1, "2026-12-07", "refs/heads/main", "manual", "succeeded")];
    sweep(&b.app);
    assert!(b.azure.calls.lock().iter().all(|c| !c.contains("/definitions?")), "a pipeline's id needs no lookup");
    for (line, name) in [("app", release_stages::nightly_name("2026-12-07", "201")), ("watch", "2026-12-07 (run 201, watch)".to_string())] {
        let l = b.app.db.q1("SELECT * FROM release_lines WHERE name = ?", p![line]).unwrap().unwrap();
        let runs = b.app.db.q("SELECT name FROM line_runs WHERE line_id = ?", p![l.id()]).unwrap();
        assert_eq!(runs.iter().map(|r| r.st("name")).collect::<Vec<_>>(), vec![name], "{line} read its nightly too");
    }

    // A new nightly source reads its past runs again, from the start.
    call(&b.app, "POST", "/releases/lines/watch", json!({"nightly": "App Nightly", "project": "mono"}));
    let l = b.app.db.q1("SELECT * FROM release_lines WHERE name = 'watch'", p![]).unwrap().unwrap();
    assert!(l.s("nightly_backfill").is_none());
}

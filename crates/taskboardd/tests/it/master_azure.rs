//! The master watch for a project whose CI is Azure DevOps (#1204): its commits come from the
//! project's own fetched checkout, every pipeline's builds of them from one Azure Build API read, and
//! breaks open and close from them as they do from a repo host's checks.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::breaks::{self, MasterProject};
use taskboardd::config::{Config, PrProject};
use taskboardd::prhost::bitbucket::Http;
use taskboardd::prhost::HostResult;
use taskboardd::azure_checks;

/// Azure's Build API: answers every builds query with `builds` and keeps the URLs asked.
#[derive(Default)]
struct FakeAzure {
    builds: Mutex<Vec<Value>>,
    calls: Mutex<Vec<String>>,
}

impl Http for FakeAzure {
    fn call(&self, _m: &str, url: &str, _b: Option<&Value>) -> HostResult<Value> {
        self.calls.lock().push(url.to_string());
        Ok(json!({"value": self.builds.lock().clone()}))
    }
}

/// A build of `pipeline` on `sha`, newest first as Azure lists them.
fn build(id: i64, pipeline: &str, sha: &str, status: &str, result: Option<&str>) -> Value {
    json!({"id": id, "status": status, "result": result, "sourceVersion": sha, "definition": {"name": pipeline},
           "queueTime": "2026-11-30T19:10:00Z",
           "_links": {"web": {"href": format!("https://dev.azure.com/roonlabs/proj/_build/results?buildId={id}")}}})
}

fn git(dir: &Path, args: &[&str]) -> String {
    let o = Command::new("git").arg("-C").arg(dir).args(args).output().unwrap();
    assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
    String::from_utf8_lossy(&o.stdout).trim().to_string()
}

struct Board {
    app: Arc<App>,
    azure: Arc<FakeAzure>,
    /// A second clone that pushes to origin, as the other developers do.
    dev: std::path::PathBuf,
    _dir: tempfile::TempDir,
}

impl Board {
    /// A commit by `email`, pushed to origin's main; its sha.
    fn push(&self, email: &str) -> String {
        let name = email.split('@').next().unwrap();
        git(&self.dev, &["-c", &format!("user.name={name}"), "-c", &format!("user.email={email}"), "commit", "-q", "--allow-empty", "-m", &format!("Change by {name}")]);
        git(&self.dev, &["push", "-q", "origin", "HEAD:main"]);
        git(&self.dev, &["rev-parse", "HEAD"])
    }
    fn builds(&self, list: Vec<Value>) {
        *self.azure.builds.lock() = list;
    }
    fn check(&self) {
        breaks::check_project(&self.app, "roon", &self.app.cfg.master.projects["roon"]).unwrap();
    }
    fn master(&self) -> Value {
        api::dispatch(&self.app, "GET", "/master", &Query::new(), &json!({})).unwrap_or_else(|e| panic!("GET /master: {}", e.message))
    }
}

fn board_with(f: impl FnOnce(&mut Config)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let origin = dir.path().join("origin.git");
    let (project, dev) = (dir.path().join("roon"), dir.path().join("dev"));
    Command::new("git").args(["init", "-q", "--bare", "-b", "main"]).arg(&origin).output().unwrap();
    for clone in [&dev, &project] {
        Command::new("git").args(["clone", "-q"]).arg(&origin).arg(clone).output().unwrap();
    }
    let mut cfg = Config::for_tests(dir.path());
    cfg.owner_emails = vec!["sam@acme.dev".into()];
    cfg.master.fault_check = false;
    // No real Azure DevOps token from the shell reads a failed build's steps here.
    cfg.pr.azure_token_env = "TB_TEST_NO_AZURE_TOKEN".into();
    cfg.master.projects.insert("roon".into(), MasterProject { branch: Some("main".into()), ..Default::default() });
    cfg.pr.projects.insert("roon".into(), PrProject { azure_project: Some("roonlabs/proj".into()), ..Default::default() });
    f(&mut cfg);
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "roon", "path": project.to_string_lossy()}]).to_string())).unwrap();
    let azure = Arc::new(FakeAzure::default());
    azure_checks::install(&app, azure.clone());
    let b = Board { app, azure, dev, _dir: dir };
    b.push("bob@acme.dev");
    git(&project, &["fetch", "-q", "origin"]);
    b
}

#[test]
fn an_azure_project_s_break_opens_from_an_earlier_commit_s_build_and_closes_when_green() {
    let b = board_with(|_| {});
    let c1 = b.push("bob@acme.dev");
    let c2 = b.push("sam@acme.dev");
    // The head's builds are still queued; the commit before it failed in one pipeline.
    b.builds(vec![
        build(12, "roon", &c2, "notStarted", None),
        build(11, "roon_benchmarks", &c1, "completed", Some("failed")),
        build(10, "roon", &c1, "completed", Some("succeeded")),
    ]);
    b.check();

    let calls = b.azure.calls.lock().clone();
    assert_eq!(calls.len(), 1, "one Azure read for every pipeline: {calls:?}");
    assert!(calls[0].starts_with("https://dev.azure.com/roonlabs/proj/_apis/build/builds?branchName=refs/heads/main&"), "{}", calls[0]);
    assert!(!calls[0].contains("definitions="), "every pipeline that builds the branch, not only azure_pipelines");

    let v = b.master();
    let m = &v["open"][0];
    assert_eq!(m["ref"], "M1", "{v}");
    assert_eq!(m["checks"], json!(["roon_benchmarks"]));
    assert_eq!(m["last_head"], json!(c1), "the red commit is the one that failed, not the queued head");
    assert_eq!(m["suspects"][0]["sha"], json!(c1));
    assert_eq!(m["suspects"][0]["email"], "bob@acme.dev", "authors come from the checkout's git log");
    assert_eq!(v["watched"][0]["ci"], "azure");
    let watch: Value = serde_json::from_str(&b.app.db.get_setting("master_watch").unwrap().unwrap()).unwrap();
    assert_eq!((watch["roon"]["host"].as_str(), watch["roon"]["repo"].as_str()), (Some("azure"), Some("roon")), "an origin on no PR host: the repo is the project's name");
    assert!(v["watched"][0]["error"].is_null(), "{v}");

    // The head finishes green in every pipeline: the break closes at it.
    b.builds(vec![
        build(14, "roon_benchmarks", &c2, "completed", Some("succeeded")),
        build(12, "roon", &c2, "completed", Some("succeeded")),
        build(11, "roon_benchmarks", &c1, "completed", Some("failed")),
    ]);
    b.check();
    let v = b.master();
    assert!(v["open"].as_array().unwrap().is_empty(), "{v}");
    assert_eq!(v["closed"][0]["fixed_head"], json!(c2));
}

#[test]
fn a_failed_head_build_opens_a_break_with_its_link_and_new_pushes_are_fetched() {
    let b = board_with(|c| {
        // host = "azure" works without the PR rules naming the project too.
        c.pr.projects.clear();
        c.pr.projects.insert("roon".into(), PrProject { azure_project: Some("https://dev.azure.com/roonlabs/proj".into()), ..Default::default() });
        c.master.projects.get_mut("roon").unwrap().host = Some("azure".into());
    });
    let c1 = b.push("bob@acme.dev");
    b.builds(vec![build(20, "roon_mobile", &c1, "completed", Some("succeeded"))]);
    b.check();
    assert!(b.master()["open"].as_array().unwrap().is_empty());

    // Pushed after the last read: the watch fetches it before reading the builds.
    let c2 = b.push("sam@acme.dev");
    b.builds(vec![build(21, "roon_mobile", &c2, "completed", Some("failed")), build(20, "roon_mobile", &c1, "completed", Some("succeeded"))]);
    b.check();
    let v = b.master();
    let m = &v["open"][0];
    assert_eq!((m["head"].as_str(), m["green_head"].as_str()), (Some(c2.as_str()), Some(c1.as_str())), "{v}");
    assert_eq!(m["suspects"].as_array().unwrap().len(), 1, "only the commits since the last green head");
    assert_eq!(m["evidence"]["checks"][0]["url"], "https://dev.azure.com/roonlabs/proj/_build/results?buildId=21");
}

#[test]
fn host_azure_without_an_azure_project_says_what_to_set() {
    let b = board_with(|c| {
        c.pr.projects.clear();
        c.master.projects.get_mut("roon").unwrap().host = Some("azure".into());
    });
    b.check();
    let v = b.master();
    assert!(v["watched"][0]["error"].as_str().unwrap().contains("set azure_project in [pr.projects.roon]"), "{v}");
    assert!(b.azure.calls.lock().is_empty());
}

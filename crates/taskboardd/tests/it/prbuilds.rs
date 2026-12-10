//! PR builds stopped (#17): the owner's switch recording who, the cancels it triggers (the host's own
//! or a provider's command, retried, then an alert), checks counting as passed, the owner's push
//! builds, and build hooks for PRs on hosts the board doesn't watch.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::prhost::{self, Check, FakeHost, Record};
use taskboardd::util::RowExt;
use taskboardd::{board, dispatch, hooks, midna, prbuilds, prflow, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

fn board_with(f: impl FnOnce(&mut Config, &std::path::Path)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    cfg.pr.watch = true;
    f(&mut cfg, dir.path());
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    Board { app, dir }
}

impl Board {
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    fn get(&self, path: &str) -> Value {
        api::dispatch(&self.app, "GET", path, &Query::new(), &json!({})).unwrap_or_else(|e| panic!("GET {path}: {}", e.message))
    }
    fn report(&self, event: &str, extra: Value) {
        let mut b = json!({"event": event, "session": "s1", "claude_session": "c-s1", "cwd": "", "git": {}});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).unwrap();
    }
    fn pr_task(&self, url: &str) -> i64 {
        let id = self.post("/tasks", json!({"title": "Ship it", "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
        let repo = self.dir.path().join("webapp").to_string_lossy().to_string();
        midna::sync(&self.app, &[json!({"id": "s1", "name": "Term s1", "agent": "claude", "cwd": repo, "status": {"state": "working"}})], &[]).unwrap();
        self.report("tb.take", json!({"task": format!("T{id}")}));
        self.report("tb.done", json!({"summary": "Done", "pr": url}));
        id
    }
    fn task(&self, id: i64) -> serde_json::Map<String, Value> {
        board::get_task(&self.app, id).unwrap()
    }
    fn flow(&self, id: i64) -> Value {
        serde_json::from_str(&self.task(id).st("pr_flow")).unwrap()
    }
    fn queue(&self) -> Vec<Value> {
        serde_json::from_str(&self.app.db.get_setting("pr_build_cancels").unwrap().unwrap_or("[]".into())).unwrap()
    }
    /// Makes every waiting cancel due now.
    fn due_now(&self) {
        let q: Vec<Value> = self.queue().into_iter().map(|mut x| {
            x["next_at"] = json!("2000-01-01T00:00:00Z");
            x
        }).collect();
        self.app.db.set_setting("pr_build_cancels", Some(&Value::Array(q).to_string())).unwrap();
    }
}

const GH: &str = "https://github.com/acme/webapp/pull/9";

fn running() -> Record {
    Record {
        state: "OPEN".into(),
        author: "me".into(),
        head: "h1".into(),
        base: "main".into(),
        checks: vec![Check { name: "build".into(), state: "running".into(), url: Some("https://github.com/acme/webapp/actions/runs/55/job/1".into()), at: None }],
        threads: vec![],
        ..Default::default()
    }
}

#[test]
fn stopping_records_who_and_the_checks_count_as_passed_while_builds_are_cancelled() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", running());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "checks");

    let v = b.post("/pr-builds", json!({"stopped": true, "who": "Sam", "reason": "CI minutes ran out"}));
    assert_eq!((v["stopped"].as_bool(), v["by"].as_str(), v["reason"].as_str()), (Some(true), Some("Sam"), Some("CI minutes ran out")));
    assert_eq!(b.get("/state")["pr_builds"]["stopped"], true);
    assert_eq!(b.queue().len(), 1, "stopping cancels what's already running");

    taskboardd::runner::prs(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "review", "the checks count as passed");
    assert_eq!(b.task(id).st("pr_build"), "Builds stopped");
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel h1".to_string()), "{:?}", h.calls());
    assert_eq!(b.queue().len(), 1, "a follow-up sweep waits");
    assert_eq!(b.queue()[0]["round"], 1);
    assert_eq!(b.get("/pr-builds")["cancelling"], 0, "follow-ups aren't counted as cancelling");
    assert!(b.flow(id)["builds_cancelled"]["h1"].is_string());
    taskboardd::runner::prs(&b.app).unwrap();
    assert_eq!(b.queue().len(), 1, "a push's builds are cancelled once, then followed up");

    let v = b.post("/pr-builds", json!({"stopped": false, "who": "Sam"}));
    assert_eq!((v["stopped"].as_bool(), v["resumed_by"].as_str()), (Some(false), Some("Sam")));
    assert!(b.queue().is_empty(), "resuming drops the follow-ups");
    assert_eq!(v["recent"], json!([]), "the host's cancel stopped nothing, so nothing is recorded (#98)");
    let logged = b.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND text LIKE 'PR builds are stopped: cancelled%'", vec![json!(id)]).unwrap();
    assert_eq!(logged, 0, "nor told on the task");
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "checks", "resumed: the checks count again");
    assert!(api::dispatch(&b.app, "POST", "/pr-builds", &Query::new(), &json!({})).is_err());
}

#[test]
fn a_build_event_runs_the_provider_s_cancel_command_and_retries_then_alerts() {
    let b = board_with(|c, dir| {
        c.pr_builds.cancel.insert("azure".into(), format!("echo \"$TB_PROVIDER $TB_HEAD $TB_PR_NUM\" >> '{}'; exit 1", dir.join("cancels.log").display()));
    });
    let id = b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true, "who": "Sam"}));
    let v = b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h2", "provider": "azure"}));
    assert_eq!(v["builds"]["cancel"], "queued");
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "running", "head": "h2", "provider": "azure"}));
    assert_eq!(b.queue().len(), 1, "the same push is cancelled once");

    prbuilds::tick(&b.app).unwrap();
    let log = std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap();
    assert_eq!(log.trim(), "azure h2 9");
    assert_eq!(b.queue()[0]["tries"], 1);
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(b.queue()[0]["tries"], 1, "the next try waits 10 seconds");
    for _ in 0..4 {
        b.due_now();
        prbuilds::tick(&b.app).unwrap();
    }
    assert!(b.queue().is_empty(), "five tries, then it gives up");
    let alerts = dispatch::alerts(&b.app);
    assert_eq!(alerts.len(), 1);
    let text = alerts[0]["text"].as_str().unwrap();
    assert!(text.contains("couldn't cancel the builds of PR #9 at h2 after 5 tries"), "{text}");
    assert_eq!(alerts[0]["task"], format!("T{id}"));
}

#[test]
fn a_ci_without_a_cancel_command_alerts_at_once() {
    let b = board_with(|_, _| {});
    b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true}));
    assert_eq!(b.get("/pr-builds")["by"], "Sam", "the owner, when nobody's named");
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h3", "provider": "jenkins"}));
    prbuilds::tick(&b.app).unwrap();
    let alerts = dispatch::alerts(&b.app);
    assert!(alerts[0]["text"].as_str().unwrap().contains("there's no cancel command for jenkins in [pr_builds.cancel]"), "{}", alerts[0]);
}

#[test]
fn the_owner_s_own_push_builds_are_cancelled_too() {
    let b = board_with(|c, dir| {
        c.owner_emails = vec!["sam@acme.dev".into()];
        c.pr_builds.cancel.insert("github".into(), format!("echo \"$TB_BRANCH $TB_HEAD\" >> '{}'", dir.join("cancels.log").display()));
    });
    b.post("/pr-builds", json!({"stopped": true}));
    let v = b.post("/prs/event", json!({"kind": "build", "state": "started", "repo": "acme/webapp", "host": "github", "branch": "wip", "head": "p1",
                                        "author": "someone@acme.dev"}));
    assert_eq!(v["builds"]["owners"], false);
    assert!(b.queue().is_empty(), "not the owner's push");
    let v = b.post("/prs/event", json!({"kind": "build", "state": "started", "repo": "acme/webapp", "host": "github", "branch": "wip", "head": "p1",
                                        "author": "Sam@Acme.dev"}));
    assert_eq!(v["builds"]["cancel"], "queued");
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap().trim(), "wip p1");
    assert!(dispatch::alerts(&b.app).is_empty());
}

#[test]
fn a_push_is_swept_again_on_the_follow_up_schedule() {
    let b = board_with(|c, dir| {
        c.owner_emails = vec!["sam@acme.dev".into()];
        c.pr_builds.follow_up_secs = vec![10.0, 30.0];
        c.pr_builds.cancel.insert("github".into(), format!("echo \"$TB_HEAD\" >> '{}'", dir.join("cancels.log").display()));
    });
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"kind": "build", "state": "started", "repo": "acme/webapp", "host": "github", "branch": "wip", "head": "p1",
                                "author": "sam@acme.dev"}));
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(b.queue().len(), 1);
    let first_at = b.queue()[0]["first_at"].as_f64().unwrap();
    let next = taskboardd::util::iso(first_at + 10.0);
    assert_eq!(b.queue()[0]["next_at"].as_str(), Some(next.as_str()), "the first follow-up is 10 seconds after the cancel");
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(b.queue()[0]["round"], 1, "not due yet");
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(b.queue()[0]["round"], 2);
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    assert!(b.queue().is_empty(), "two follow-ups, then it's done");
    let log = std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap();
    assert_eq!(log.lines().count(), 3);
    let recent = b.get("/pr-builds")["recent"].as_array().cloned().unwrap();
    assert_eq!(recent.len(), 1, "the follow-ups reported nothing stopped");
    assert_eq!(recent[0]["follow_up"].as_bool(), Some(false));
}

#[test]
fn a_push_on_the_branch_of_an_owner_s_pr_is_cancelled_whoever_wrote_it() {
    let b = board_with(|c, _| c.owner_emails = vec!["sam@acme.dev".into()]);
    let id = b.pr_task(GH);
    let mut rec = running();
    rec.branch = "feature/login".into();
    let h = FakeHost::new("github", rec);
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true}));
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    b.app.db.set_setting("pr_build_cancels", None).unwrap();

    let ev = |branch: &str| json!({"kind": "build", "state": "started", "repo": "acme/webapp", "host": "github", "branch": branch, "head": "m1",
                                   "author": "pat@acme.dev"});
    let v = b.post("/prs/event", ev("other"));
    assert_eq!(v["builds"]["owners"], false);
    assert!(b.queue().is_empty());
    let v = b.post("/prs/event", ev("feature/login"));
    assert_eq!((v["builds"]["owners"].as_bool(), v["builds"]["task"].as_str()), (Some(true), Some(format!("T{id}").as_str())));
    assert_eq!(b.queue()[0]["key"], format!("T{id}:m1"));
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel m1".to_string()), "{:?}", h.calls());
}

#[test]
fn stopping_or_resuming_takes_down_the_give_up_alerts() {
    let b = board_with(|_, _| {});
    b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h3", "provider": "jenkins"}));
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(dispatch::alerts(&b.app).len(), 1);
    assert_eq!(b.get("/pr-builds")["recent"][0]["ok"], false);
    b.post("/pr-builds", json!({"stopped": false}));
    assert!(dispatch::alerts(&b.app).is_empty(), "resume clears the give-up alert");
}

#[test]
fn build_hooks_fire_for_a_pr_on_a_host_the_board_does_not_watch() {
    let b = board_with(|c, _| {
        std::fs::write(
            hooks::path(c),
            json!({"hooks": {"pr.checks": [{"hooks": [{"type": "command", "command": "echo '{\"decision\": \"skip\", \"reason\": \"cancelled them\"}'"}]}]}}).to_string(),
        )
        .unwrap();
    });
    let id = b.pr_task("https://gitlab.com/acme/webapp/-/merge_requests/4");
    assert_eq!(b.task(id).st("pr_host"), "gitlab");
    let v = b.post("/prs/event", json!({"url": "https://gitlab.com/acme/webapp/-/merge_requests/4", "kind": "build", "state": "started", "head": "g1"}));
    assert_eq!(v["task"], format!("T{id}"));
    assert_eq!(v["builds"]["hook"], "skip");
    assert_eq!(b.flow(id)["skip_checks"]["g1"], "cancelled them");
    let v = b.post("/prs/event", json!({"url": "https://gitlab.com/acme/webapp/-/merge_requests/4", "kind": "build", "state": "running", "head": "g1"}));
    assert!(v["builds"].get("hook").is_none(), "asked once per push");
}

#[test]
fn builds_on_a_pr_the_owner_opened_by_hand_are_cancelled_one_recent_entry_per_build() {
    let b = board_with(|c, _| c.pr_builds.owner_prs_secs = 120.0);
    b.pr_task(GH);
    let h = FakeHost::new("github", running());
    *h.open_prs.lock() = vec![prhost::OpenPr { num: 12, branch: "by-hand".into(), url: "https://github.com/acme/webapp/pull/12".into() }];
    *h.stops.lock() = vec!["CI #3".into(), "Lint #4".into()];
    prhost::install(&b.app, h.clone());
    b.post("/pr-builds", json!({"stopped": true}));
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(b.get("/pr-builds")["owner_prs"][0]["num"], 12, "read from the host on the repos the board knows");

    let v = b.post("/prs/event", json!({"kind": "build", "state": "started", "url": "https://github.com/acme/webapp/pull/12", "head": "x1"}));
    assert_eq!((v["task"].is_null(), v["builds"]["owners"].as_bool(), v["builds"]["pr"].as_i64()), (true, Some(true), Some(12)));
    assert_eq!(b.queue()[0]["key"], "acme/webapp#12:x1");
    assert_eq!((b.queue()[0]["num"].as_i64(), b.queue()[0]["branch"].as_str()), (Some(12), Some("by-hand")), "cancelled as that PR's, by its number");
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel x1".to_string()), "{:?}", h.calls());
    let recent = b.get("/pr-builds")["recent"].as_array().cloned().unwrap();
    let builds: Vec<&str> = recent.iter().filter_map(|r| r["build"].as_str()).collect();
    assert_eq!(builds, vec!["CI #3", "Lint #4"], "one entry per build, with its pipeline's name");

    let v = b.post("/prs/event", json!({"kind": "build", "state": "started", "repo": "acme/webapp", "host": "github", "branch": "by-hand", "head": "x2"}));
    assert_eq!(v["builds"]["pr"], 12, "or by its branch");
    let v = b.post("/prs/event", json!({"kind": "build", "state": "started", "repo": "acme/webapp", "host": "github", "branch": "someone-else", "head": "x3"}));
    assert_eq!(v["builds"]["owners"], false);
}

#[test]
fn the_feed_names_the_owner_s_hand_opened_prs_until_they_close() {
    let b = board_with(|c, dir| {
        c.owner_emails = vec!["sam@acme.dev".into()];
        c.pr_builds.cancel.insert("github".into(), format!("echo \"$TB_PR_NUM $TB_BRANCH\" >> '{}'", dir.join("cancels.log").display()));
    });
    b.post("/pr-builds", json!({"stopped": true}));
    let url = "https://github.com/acme/webapp/pull/14";
    let v = b.post("/prs/event", json!({"kind": "pr", "url": url, "author": "pat@acme.dev", "branch": "theirs"}));
    assert_eq!(v["owner_pr"]["owners"], false);
    let v = b.post("/prs/event", json!({"kind": "pr", "url": url, "author": "Sam@acme.dev", "branch": "hand2", "state": "open"}));
    assert_eq!(v["owner_pr"]["open"], true);
    let build = || json!({"kind": "build", "state": "started", "repo": "acme/webapp", "host": "github", "branch": "hand2", "head": "y1", "author": "pat@acme.dev"});
    assert_eq!(b.post("/prs/event", build())["builds"]["cancel"], "queued");
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap().trim(), "14 hand2");

    b.post("/prs/event", json!({"kind": "pr", "url": url, "mine": true, "state": "merged"}));
    b.app.db.set_setting("pr_build_cancels", None).unwrap();
    assert_eq!(b.post("/prs/event", build())["builds"]["owners"], false, "merged: no longer an open PR of the owner's");
}

#[test]
fn a_cancel_command_s_follow_ups_are_not_logged_on_the_task() {
    let b = board_with(|c, dir| {
        c.pr_builds.cancel.insert("azure".into(), format!("echo \"$TB_HEAD\" >> '{}'", dir.join("cancels.log").display()));
    });
    let id = b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h5", "provider": "azure", "definition": {"name": "webapp-ci"}}));
    prbuilds::tick(&b.app).unwrap();
    for _ in 0..4 {
        b.due_now();
        prbuilds::tick(&b.app).unwrap();
    }
    assert!(b.queue().is_empty());
    assert_eq!(std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap().lines().count(), 5, "the first cancel and four follow-ups ran");
    let logged = b.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND text LIKE 'PR builds are stopped: cancelled%'", vec![json!(id)]).unwrap();
    assert_eq!(logged, 1, "only the first cancel is told on the task");
    let recent = b.get("/pr-builds")["recent"].as_array().cloned().unwrap();
    assert_eq!(recent.len(), 1, "follow-ups that report nothing stay out of the recent list (#86)");
    assert_eq!(recent[0]["build"], "webapp-ci", "named by the build event's pipeline");
}

/// #86: a cancel command reports the builds it stopped in $TB_CANCELLED; a follow-up that stopped
/// some is kept, one entry per build.
#[test]
fn a_cancel_command_reports_what_it_stopped() {
    let b = board_with(|c, dir| {
        let log = dir.join("cancels.log");
        c.pr_builds.cancel.insert(
            "azure".into(),
            format!("echo x >> '{0}'; if [ $(wc -l < '{0}') -eq 2 ]; then echo 'Late #8' > \"$TB_CANCELLED\"; fi", log.display()),
        );
    });
    b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h6", "provider": "azure", "pipeline": "webapp-ci"}));
    prbuilds::tick(&b.app).unwrap();
    for _ in 0..4 {
        b.due_now();
        prbuilds::tick(&b.app).unwrap();
    }
    let recent = b.get("/pr-builds")["recent"].as_array().cloned().unwrap();
    let builds: Vec<(&str, bool)> = recent.iter().map(|r| (r["build"].as_str().unwrap_or(""), r["follow_up"] == true)).collect();
    assert_eq!(builds, vec![("Late #8", true), ("webapp-ci", false)]);
    assert_eq!(recent[0]["what"], "the azure cancel command stopped 1 build");
}

/// #86: a build event that names the repo `org/repo` still finds a hand-opened PR noted as `repo`.
#[test]
fn a_hand_opened_pr_matches_by_its_short_repo_name() {
    let b = board_with(|c, dir| {
        c.owner_emails = vec!["sam@acme.dev".into()];
        c.pr_builds.cancel.insert("azure".into(), format!("echo \"$TB_PR_NUM\" >> '{}'", dir.join("cancels.log").display()));
    });
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"kind": "pr", "host": "azure", "repo": "webapp", "num": 21, "author": "sam@acme.dev", "branch": "hand3"}));
    let v = b.post("/prs/event", json!({"kind": "build", "state": "started", "repo": "acme/webapp", "branch": "hand3", "head": "z1", "provider": "azure"}));
    assert_eq!(v["builds"]["pr"], 21, "{v}");
}

/// #91: a build event finds a board task's PR by its short repo name in any case, among the board's
/// repos, so two orgs' repos with one name don't clash.
#[test]
fn a_board_task_s_pr_matches_by_its_short_repo_name_in_any_case() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let task_of = |repo: &str| b.post("/prs/event", json!({"kind": "build", "state": "started", "repo": repo, "num": 9, "head": "h9"}))["task"].clone();
    assert_eq!(task_of("acme/webapp"), format!("T{id}"));
    assert_eq!(task_of("webapp"), format!("T{id}"));
    assert_eq!(task_of("ACME/webapp"), format!("T{id}"));
    assert_eq!(task_of("acme/other"), Value::Null);
    assert_eq!(task_of("globex/webapp"), Value::Null, "another org's webapp isn't acme's");

    // Another org's webapp #9 on the board: the short name no longer picks one, the full name does.
    let other = b.post("/tasks", json!({"title": "Other org", "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
    b.app.db.x("UPDATE tasks SET pr_host = 'github', pr_repo = 'globex/webapp', pr_num = 9 WHERE id = ?", vec![json!(other)]).unwrap();
    assert_eq!(task_of("webapp"), Value::Null, "two orgs' webapp #9: the short name is ambiguous");
    assert_eq!(task_of("Acme/WebApp"), format!("T{id}"));
    assert_eq!(task_of("globex/webapp"), format!("T{other}"));
    let on = |host: &str| b.post("/prs/event", json!({"kind": "build", "state": "started", "host": host, "repo": "globex/webapp", "num": 9}))["task"].clone();
    assert_eq!(on("bitbucket"), Value::Null, "only the board's PRs on the event's host");
    assert_eq!(on("GitHub"), format!("T{other}"));
}

/// #91: the owner's hand-opened PRs in two orgs' repos of one name stay apart.
#[test]
fn hand_opened_prs_in_two_orgs_repos_of_one_name_stay_apart() {
    let b = board_with(|c, _| c.owner_emails = vec!["sam@acme.dev".into()]);
    b.post("/pr-builds", json!({"stopped": true}));
    for repo in ["acme/webapp", "globex/webapp"] {
        b.post("/prs/event", json!({"kind": "pr", "host": "github", "repo": repo, "num": 5, "mine": true, "branch": format!("{repo}-b")}));
    }
    let noted = || -> Vec<String> {
        let v: Value = serde_json::from_str(&b.app.db.get_setting("pr_builds_owner_prs").unwrap().unwrap()).unwrap();
        v["prs"].as_array().unwrap().iter().map(|p| p["repo"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(noted(), vec!["acme/webapp", "globex/webapp"]);
    let build = |repo: &str| b.post("/prs/event", json!({"kind": "build", "state": "started", "host": "github", "repo": repo, "num": 5, "head": "q1"}))["builds"].clone();
    assert_eq!(build("Globex/webapp")["pr"], 5);
    assert_eq!(build("webapp")["owners"], false, "the short name names neither");
    b.post("/prs/event", json!({"kind": "pr", "host": "github", "repo": "GLOBEX/webapp", "num": 5, "mine": true, "state": "merged"}));
    assert_eq!(noted(), vec!["acme/webapp"], "only globex's PR closed");
}

/// #91: a cancel command that writes an empty $TB_CANCELLED stopped nothing, so even its first round
/// records nothing, as on the Python board; the push still isn't cancelled again on a poll.
#[test]
fn a_cancel_command_that_stopped_nothing_records_nothing() {
    let b = board_with(|c, _| {
        c.pr_builds.cancel.insert("azure".into(), ": > \"$TB_CANCELLED\"".into());
    });
    let id = b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h7", "provider": "azure"}));
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(b.get("/pr-builds")["recent"], json!([]));
    let logged = b.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND text LIKE 'PR builds are stopped: cancelled%'", vec![json!(id)]).unwrap();
    assert_eq!(logged, 0);
    assert!(b.flow(id)["builds_cancelled"]["h7"].is_string());
    assert_eq!(b.queue()[0]["round"], 1, "still followed up");
}

/// #98: the host's own cancel tells what it stopped on its first round, one recent entry per build.
#[test]
fn the_host_s_cancel_that_stopped_builds_is_recorded() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", running());
    *h.stops.lock() = vec!["CI #12".into()];
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true}));
    prbuilds::tick(&b.app).unwrap();
    let v = b.get("/pr-builds");
    assert_eq!((v["recent"][0]["what"].as_str(), v["recent"][0]["build"].as_str()), (Some("stopped 1 build"), Some("CI #12")));
    let logged = b.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND text LIKE 'PR builds are stopped: cancelled%'", vec![json!(id)]).unwrap();
    assert_eq!(logged, 1);
    assert!(b.flow(id)["builds_cancelled"]["h1"].is_string());
}

#[test]
fn the_old_listener_s_push_is_the_owner_s_build_event() {
    let b = board_with(|c, dir| {
        c.pr_builds.cancel.insert("github".into(), format!("echo \"$TB_BRANCH $TB_HEAD\" >> '{}'", dir.join("cancels.log").display()));
    });
    b.post("/pr-builds", json!({"stopped": true}));
    let v = b.post("/pr-builds/event", json!({"repo": "acme/webapp", "host": "github", "branch": "wip", "sha": "p1"}));
    assert_eq!((v["builds"]["owners"].as_bool(), v["builds"]["cancel"].as_str()), (Some(true), Some("queued")), "{v}");
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap().trim(), "wip p1");
    let feed: Value = serde_json::from_str(&b.app.db.get_setting("pr_feed").unwrap().unwrap()).unwrap();
    assert_eq!((feed["last_event"]["kind"].as_str(), feed["last_event"]["source"].as_str()), (Some("build"), Some("pr-builds")), "{feed}");
}

fn stream(b: &Board, kind: &str, extra: Value) -> Value {
    let n = b.app.db.count("SELECT COUNT(*) FROM stream_events", taskboardd::p![]).unwrap();
    let mut ev = json!({"id": format!("e-{n}"), "kind": kind, "at": "2026-10-12T15:00:00Z", "source": "relay"});
    for (k, v) in extra.as_object().unwrap() {
        ev[k] = v.clone();
    }
    let v = b.post("/stream/events", json!({"v": 1, "events": [ev]}));
    assert_eq!(v["results"][0]["status"], "accepted", "{v}");
    v["results"][0]["result"].clone()
}

/// The queue's items without their due time, which depends on when each was queued.
fn queued(b: &Board) -> Vec<Value> {
    b.queue().into_iter().map(|mut x| {
        x.as_object_mut().unwrap().remove("next_at");
        x
    }).collect()
}

#[test]
fn a_v1_push_to_a_board_pr_s_branch_queues_the_cancel_the_old_listener_s_does() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let mut rec = running();
    rec.branch = "feature/x".into();
    prhost::install(&b.app, FakeHost::new("github", rec));
    prflow::refresh(&b.app).unwrap();

    let push = |branch: &str| json!({"repo": "acme/webapp", "branch": branch, "after": "p1", "author": "pat@acme.dev"});
    let v = stream(&b, "push", push("feature/x"));
    assert_eq!(v["builds"]["owners"], true, "{v}");
    assert!(b.queue().is_empty(), "PR builds are running: nothing is queued");

    b.post("/pr-builds", json!({"stopped": true}));
    b.app.db.set_setting("pr_build_cancels", None).unwrap();
    let v = stream(&b, "push", push("feature/x"));
    assert_eq!((v["builds"]["task"].as_str(), v["builds"]["cancel"].as_str()), (Some(format!("T{id}").as_str()), Some("queued")), "{v}");
    let from_stream = queued(&b);
    assert_eq!(from_stream.len(), 1);
    assert_eq!(from_stream[0]["key"], format!("T{id}:p1"));
    b.app.db.set_setting("pr_build_cancels", None).unwrap();
    b.post("/pr-builds/event", json!({"repo": "acme/webapp", "branch": "feature/x", "sha": "p1"}));
    assert_eq!(queued(&b), from_stream, "the same cancel as /pr-builds/event");

    b.app.db.set_setting("pr_build_cancels", None).unwrap();
    let v = stream(&b, "push", push("other"));
    assert_eq!(v["builds"]["owners"], false);
    assert!(b.queue().is_empty(), "a push to a branch with no PR of the owner's queues nothing");
}

#[test]
fn a_v1_build_or_push_is_the_owner_s_by_me_names_aliases_or_mine() {
    let b = board_with(|c, _| {
        c.owner_emails = vec!["owner@example.com".into()];
        c.reviewers.me = vec!["owner@example.com".into(), "Owner".into(), "Owner Name".into()];
    });
    b.post("/reviewers", json!({"project": "webapp", "reviewer": "Owen Ner", "user": "owner-gh", "emails": ["owner@example.com"], "aliases": ["oner"]}));
    b.post("/reviewers", json!({"project": "webapp", "reviewer": "Pat", "user": "pat-gh", "emails": ["pat@example.com"]}));
    b.post("/pr-builds", json!({"stopped": true}));
    let build = |head: &str, extra: Value| {
        let mut e = json!({"repo": "acme/webapp", "branch": "wip", "head": head, "state": "started", "provider": "github"});
        for (k, v) in extra.as_object().unwrap() {
            e[k] = v.clone();
        }
        e
    };
    let v = stream(&b, "build", build("b1", json!({"author": "owner name"})));
    assert_eq!(v["builds"]["owners"], true, "a name in [reviewers] me, in any case: {v}");
    let v = stream(&b, "build", build("b2", json!({"author": "OWNER-GH"})));
    assert_eq!(v["builds"]["owners"], true, "the owner's roster row's host id: {v}");
    let v = stream(&b, "build", build("b3", json!({"author": "Pat", "mine": true})));
    assert_eq!(v["builds"]["owners"], true, "mine: true whatever its author: {v}");
    let v = stream(&b, "build", build("b4", json!({"author": "pat-gh"})));
    assert_eq!(v["builds"]["owners"], false, "another author's build: {v}");
    let v = stream(&b, "push", json!({"repo": "acme/webapp", "branch": "wip", "after": "p9", "author": "Owner"}));
    assert_eq!((v["builds"]["owners"].as_bool(), v["builds"]["cancel"].as_str()), (Some(true), Some("queued")), "the owner's push: {v}");
    let heads: Vec<String> = b.queue().iter().map(|x| x["head"].as_str().unwrap_or("").to_string()).collect();
    assert_eq!(heads, ["b1", "b2", "b3", "p9"]);
    let bad = b.post("/stream/events", json!({"v": 1, "events": [{"id": "bad", "kind": "build", "at": "2026-10-12T15:00:00Z", "source": "relay", "repo": "acme/webapp", "head": "x", "state": "started", "mine": "yes"}]}));
    assert_eq!(bad["results"][0]["why"], "mine is true or false.");
}

fn azure_running() -> Record {
    let check = |name: &str, id: i64| Check {
        name: name.into(),
        state: "running".into(),
        url: Some(format!("https://dev.azure.com/acme/webapp/_build/results?buildId={id}")),
        at: None,
    };
    Record { checks: vec![check("ci", 101), check("e2e", 102)], ..running() }
}

/// #799: each running check that links its Azure build gets the cancel command with that build's
/// `TB_BUILD_ID`, once per build.
#[test]
fn a_stop_cancels_each_running_azure_build_by_its_build_id() {
    let b = board_with(|c, dir| {
        c.pr_builds.cancel.insert("azure".into(), format!("[ -n \"$TB_BUILD_ID\" ] && echo \"$TB_BUILD_ID\" >> '{}'", dir.join("cancels.log").display()));
    });
    let id = b.pr_task(GH);
    prhost::install(&b.app, FakeHost::new("github", azure_running()));
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true}));
    assert_eq!(b.queue().len(), 2, "one cancel per running build: {:?}", b.queue());

    prbuilds::tick(&b.app).unwrap();
    let mut ran: Vec<String> = std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap().lines().map(String::from).collect();
    ran.sort();
    assert_eq!(ran, vec!["101", "102"]);
    let done = &b.flow(id)["builds_cancelled"];
    assert!(done["h1:101"].is_string() && done["h1:102"].is_string(), "{done}");
    taskboardd::runner::prs(&b.app).unwrap();
    assert_eq!(b.queue().iter().filter(|x| x["round"] == 0).count(), 0, "a cancelled build isn't queued again");
}

/// #799: a cancel command that exits on an empty build says which value the board didn't have.
#[test]
fn a_failed_cancel_command_names_the_empty_build_values() {
    let b = board_with(|c, _| {
        c.pr_builds.cancel.insert("azure".into(), "[ -n \"$TB_BUILD_ID\" ]".into());
    });
    b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h7", "provider": "azure"}));
    prbuilds::tick(&b.app).unwrap();
    assert_eq!(b.queue()[0]["error"], "the azure cancel command exited 1 (TB_BUILD_URL and TB_BUILD_ID were empty)");
}

const BB: &str = "https://bitbucket.org/acme/webapp/pull-requests/9";

/// The env a cancel command writes to `cancels.log`, one line per run.
fn env_line(dir: &std::path::Path) -> String {
    format!(
        "echo \"$TB_PROVIDER|$TB_PR|$TB_PR_NUM|$TB_BRANCH|$TB_SHA|$TB_HEAD|$TB_BUILD_ID|$TB_CANCEL_REASON\" >> '{}'",
        dir.join("cancels.log").display()
    )
}

fn cancels_log(b: &Board) -> Vec<String> {
    let mut ran: Vec<String> = std::fs::read_to_string(b.dir.path().join("cancels.log")).unwrap_or_default().lines().map(String::from).collect();
    ran.sort();
    ran
}

/// #1271: a project whose builds run on Azure Pipelines is cancelled through Azure alone, never its PR
/// host's Pipelines, even for a running check with no link; the command gets the PR, branch, commit
/// and reason.
#[test]
fn a_project_s_ci_is_the_only_one_its_builds_are_cancelled_through() {
    let b = board_with(|c, dir| {
        c.projects.entry("webapp".into()).or_default().pr_builds.ci = taskboardd::config::CiChoice::Azure;
        c.pr_builds.cancel.insert("azure".into(), env_line(dir));
    });
    let id = b.pr_task(BB);
    let unlinked = Check { name: "ci".into(), state: "running".into(), url: None, at: None };
    let h = FakeHost::new("bitbucket", Record { branch: "feat/x".into(), checks: vec![unlinked], ..running() });
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true}));
    let q = b.queue();
    assert_eq!(q.len(), 1, "{q:?}");
    assert_eq!(q[0]["provider"], "azure", "not the PR host's Pipelines");

    prbuilds::tick(&b.app).unwrap();
    assert!(!h.calls().iter().any(|c| c.starts_with("cancel")), "no Bitbucket Pipelines attempt: {:?}", h.calls());
    assert_eq!(cancels_log(&b), vec!["azure|9|9|feat/x|h1|h1||stopped"]);
    assert!(dispatch::alerts(&b.app).is_empty());
    assert!(b.flow(id)["builds_cancelled"]["h1"].is_string());

    // A build event naming another CI still goes through the project's.
    b.post("/prs/event", json!({"url": BB, "kind": "build", "state": "started", "head": "h2", "branch": "feat/x", "provider": "bitbucket"}));
    assert_eq!(b.queue().iter().find(|x| x["head"] == "h2").unwrap()["provider"], "azure");
}

/// #1271: on auto, the CI most of the PR's checks link to is the project's; a running check another CI
/// links to is left alone, and one with no link goes through the project's.
#[test]
fn on_auto_the_project_s_checks_pick_its_ci() {
    let b = board_with(|c, dir| {
        c.pr_builds.cancel.insert("azure".into(), env_line(dir));
    });
    b.pr_task(BB);
    let check = |name: &str, url: Option<&str>| Check { name: name.into(), state: "running".into(), url: url.map(String::from), at: None };
    let rec = Record {
        branch: "feat/y".into(),
        checks: vec![
            check("ci", Some("https://dev.azure.com/acme/webapp/_build/results?buildId=101")),
            check("e2e", Some("https://dev.azure.com/acme/webapp/_build/results?buildId=102")),
            check("pipelines", Some("https://bitbucket.org/acme/webapp/pipelines/results/7")),
            check("lint", None),
        ],
        ..running()
    };
    let h = FakeHost::new("bitbucket", rec);
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true}));
    let q = b.queue();
    assert!(q.iter().all(|x| x["provider"] == "azure"), "{q:?}");
    assert_eq!(q.len(), 3, "both Azure builds and the push, not the Pipelines run: {q:?}");

    prbuilds::tick(&b.app).unwrap();
    assert!(!h.calls().iter().any(|c| c.starts_with("cancel")), "{:?}", h.calls());
    assert_eq!(cancels_log(&b), vec!["azure|9|9|feat/y|h1|h1|101|stopped", "azure|9|9|feat/y|h1|h1|102|stopped", "azure|9|9|feat/y|h1|h1||stopped"]);
}

/// #1271: a failed cancel command's stderr stays in the cancel log: its last lines, where curl or az
/// says why, not only its exit code.
#[test]
fn a_failed_cancel_command_keeps_its_stderr() {
    let b = board_with(|c, _| {
        c.pr_builds.cancel.insert("azure".into(), "echo 'Cancelling build 55' >&2; echo 'curl: (22) The requested URL returned error: 401' >&2; exit 1".into());
        c.pr_builds.retry_secs = vec![0.0];
    });
    let id = b.pr_task(GH);
    b.post("/pr-builds", json!({"stopped": true}));
    b.post("/prs/event", json!({"url": GH, "kind": "build", "state": "started", "head": "h8", "provider": "azure",
                                "build_url": "https://dev.azure.com/acme/webapp/_build/results?buildId=55"}));
    prbuilds::tick(&b.app).unwrap();
    let why = "the azure cancel command exited 1: Cancelling build 55 · curl: (22) The requested URL returned error: 401";
    let recent = &b.get("/pr-builds")["recent"];
    assert_eq!(recent[0]["ok"], false);
    assert_eq!(recent[0]["what"], why, "{recent}");
    let alerts = dispatch::alerts(&b.app);
    assert!(alerts[0]["text"].as_str().unwrap().contains(why), "{}", alerts[0]);
    assert_eq!(alerts[0]["task"], format!("T{id}"));
}

/// #799: a host that has the account rate-limited holds the cancel until the limit ends, without spending a try.
#[test]
fn a_rate_limited_host_s_cancel_waits_for_the_limit_without_giving_up() {
    let b = board_with(|_, _| {});
    b.pr_task(GH);
    let h = FakeHost::new("github", running());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true}));
    let until = taskboardd::util::now_ts() + 600.0;
    *h.held.lock() = Some(until);
    for _ in 0..8 {
        b.due_now();
        prbuilds::tick(&b.app).unwrap();
    }
    let q = b.queue();
    assert_eq!(q.len(), 1, "still queued: {q:?}");
    assert_eq!(q[0]["tries"].as_i64().unwrap_or(0), 0);
    assert!(q[0]["error"].as_str().unwrap().contains("rate-limited"), "{}", q[0]["error"]);
    assert!(!h.calls().iter().any(|c| c.starts_with("cancel")), "no call while held: {:?}", h.calls());

    *h.held.lock() = None;
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel h1".to_string()), "{:?}", h.calls());
}

/// #803: a build the stop cancelled reads as failed on the host; the merge gate and the PR's checks
/// count it passed, as the stage does.
#[test]
fn a_failed_check_holds_neither_the_merge_nor_the_card_while_builds_are_stopped() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let failed = Record {
        checks: vec![
            Check { name: "build".into(), state: "failed".into(), url: None, at: None },
            Check { name: "e2e".into(), state: "running".into(), url: None, at: None },
        ],
        ..running()
    };
    prhost::install(&b.app, FakeHost::new("github", failed));
    prflow::refresh(&b.app).unwrap();
    let gate = |b: &Board| {
        let t = b.task(id);
        let rec = b.flow(id)["rec"].clone();
        taskboardd::prcmds::merge_blockers(&b.app, &t, &rec, true).unwrap()
    };
    assert!(gate(&b).iter().any(|x| x.starts_with("checks failed")), "{:?}", gate(&b));
    assert_eq!(board::pr_card(&b.app, &b.task(id))["checks"], "fail");

    b.post("/pr-builds", json!({"stopped": true}));
    let held = gate(&b);
    assert!(!held.iter().any(|x| x.starts_with("checks")), "{held:?}");
    assert_eq!(board::pr_card(&b.app, &b.task(id))["checks"], "pass");
}

/// #834: a build the board stopped reads as failed on the host. `tb pr status`, the merge gate and
/// `tb pr skip-checks` give it one verdict, passed, while builds stay stopped and (skipped) after a
/// resume. A later push's failure is still a failure.
#[test]
fn a_build_the_board_stopped_gets_one_verdict_in_status_merge_and_skip_checks() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", running());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true, "who": "Sam"}));
    prbuilds::tick(&b.app).unwrap();
    assert!(b.flow(id)["builds_cancelled"]["h1"].is_string());
    // The cancel lands: the host reads the build as failed.
    h.rec.lock().checks[0].state = "failed".into();
    let gate = |b: &Board| {
        let t = b.task(id);
        let rec = b.flow(id)["rec"].clone();
        taskboardd::prcmds::merge_blockers(&b.app, &t, &rec, true).unwrap()
    };

    let status = taskboardd::prcmds::status(&b.app, id).unwrap();
    assert_eq!(status["failures"], json!([]), "status doesn't list the stopped build as failed: {status}");
    assert_eq!(status["builds_note"], "PR builds are stopped: its checks count as passed");
    assert_eq!(b.task(id).st("pr_phase"), "review");
    assert!(!gate(&b).iter().any(|x| x.starts_with("checks")), "the merge agrees: {:?}", gate(&b));

    b.post(&format!("/tasks/T{id}/pr/skip-checks"), json!({"reason": "builds stopped", "all": true}));
    let skips = &b.flow(id)["skip_checks"];
    assert_eq!(skips["h1"]["stopped"], json!(["build"]), "{skips}");
    assert!(skips["*"]["stopped"].is_null(), "the stopped builds are this push's alone: {skips}");

    b.post("/pr-builds", json!({"stopped": false, "who": "Sam"}));
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "review", "skipped: the stopped build still counts as passed after a resume");
    let status = taskboardd::prcmds::status(&b.app, id).unwrap();
    assert_eq!(status["failures"], json!([]), "{status}");
    let note = status["builds_note"].as_str().unwrap();
    assert!(note.contains("builds stopped") && note.ends_with("Builds the board stopped count as passed: build"), "{note}");
    assert!(!gate(&b).iter().any(|x| x.starts_with("checks")), "{:?}", gate(&b));

    // A later push's build ran and failed.
    h.rec.lock().head = "h2".into();
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "fix", "a failure on a push the board didn't stop counts");
    assert!(gate(&b).iter().any(|x| x.starts_with("checks failed")), "{:?}", gate(&b));
    let e = api::dispatch(&b.app, "POST", &format!("/tasks/T{id}/pr/skip-checks"), &Query::new(), &json!({"reason": "again"})).unwrap_err();
    assert!(e.status == 409 && e.message.contains("not failures"), "{}", e.message);
}

/// #834: after a resume the builds the board cancelled read as failed again; `tb pr skip-checks` takes
/// them, as the stop's own builds, not as failures.
#[test]
fn skip_checks_takes_the_builds_the_board_cancelled_after_a_resume() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", running());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true, "who": "Sam"}));
    prbuilds::tick(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": false, "who": "Sam"}));
    h.rec.lock().checks[0].state = "failed".into();
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "fix");

    b.post(&format!("/tasks/T{id}/pr/skip-checks"), json!({"reason": "the board cancelled them"}));
    assert_eq!(b.task(id).st("pr_phase"), "review");
    assert_eq!(b.flow(id)["skip_checks"]["h1"]["stopped"], json!(["build"]));
    let status = taskboardd::prcmds::status(&b.app, id).unwrap();
    assert_eq!(status["failures"], json!([]), "{status}");
    let logged = b.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND text LIKE '%(builds the board stopped: build)%'", vec![json!(id)]).unwrap();
    assert_eq!(logged, 1);
}

/// #834: a refused `tb pr merge` is kept with the push it was refused on, for the alert raised once the
/// merge retries run out.
#[test]
fn a_refused_merge_is_kept_with_its_reason() {
    let b = board_with(|c, _| c.pr.approvals = 1);
    let id = b.pr_task(GH);
    prhost::install(&b.app, FakeHost::new("github", Record { checks: vec![Check { name: "build".into(), state: "passed".into(), url: None, at: None }], ..running() }));
    prflow::refresh(&b.app).unwrap();
    let e = api::dispatch(&b.app, "POST", &format!("/tasks/T{id}/pr/merge"), &Query::new(), &json!({})).unwrap_err();
    assert_eq!(e.status, 409, "{}", e.message);
    let refused = &b.flow(id)["merge_refused"];
    assert_eq!(refused["head"], "h1");
    let why = refused["why"].as_str().unwrap();
    assert!(!why.is_empty() && e.message.contains(why), "{why} / {}", e.message);
}

/// `[pr_builds.auto_cancel]` on with every trigger, and a PR from `feat` into `main`.
fn auto_board() -> Board {
    board_with(|c, _| c.pr_builds.auto_cancel.on = true)
}

fn on_feat() -> Record {
    Record { branch: "feat".into(), ..running() }
}

/// A reviewer asks for changes and says what on the PR, so the request counts.
fn request_changes(h: &FakeHost) {
    let mut r = h.rec.lock();
    r.review_decision = "CHANGES_REQUESTED".into();
    r.changes_at = Some("t1".into());
    r.reviewers = vec![prhost::Reviewer { user: "rev".into(), name: "Rev".into(), state: "changes".into(), requested: true, ..Default::default() }];
    r.threads = vec![prhost::Thread { id: "1".into(), kind: "summary".into(), author: "rev".into(), last_author: "rev".into(), last_id: "1".into(), text: "Rename this".into(), ..Default::default() }];
}

fn auto_logged(b: &Board, id: i64, like: &str) -> i64 {
    b.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND text LIKE ?", vec![json!(id), json!(like)]).unwrap()
}

#[test]
fn auto_cancel_is_off_unless_turned_on() {
    let b = board_with(|_, _| {});
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    h.rec.lock().state = "MERGED".into();
    prflow::refresh(&b.app).unwrap();
    assert!(b.queue().is_empty());
    assert_eq!(b.get("/pr-builds")["auto_cancel"], json!({"on": false, "when": ["merged", "changes_requested", "declined", "superseded", "task_failed"], "projects": {}}));
    assert_eq!(b.task(id).st("pr_phase"), "landing", "the merged PR's checks still run");
}

#[test]
fn a_merge_auto_cancels_the_pr_s_builds_sparing_its_base_and_raises_no_alert() {
    let b = auto_board();
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    *h.stops.lock() = vec!["CI #55".into()];
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    assert!(b.queue().is_empty(), "nothing to cancel while the PR needs its builds");

    h.rec.lock().state = "MERGED".into();
    prflow::refresh(&b.app).unwrap();
    let q = b.queue();
    assert_eq!(q.len(), 1, "{q:?}");
    assert_eq!((q[0]["reason"].as_str(), &q[0]["spare"]), (Some("merged"), &json!(["main"])));
    assert_eq!(b.flow(id)["auto_cancelled"]["h1"]["reason"], "merged");
    assert_eq!(b.task(id).st("pr_phase"), "merged", "the cancelled checks owe the merge nothing");

    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel h1 sparing main".to_string()), "{:?}", h.calls());
    let recent = &b.get("/pr-builds")["recent"];
    assert_eq!((recent[0]["build"].as_str(), recent[0]["reason"].as_str()), (Some("CI #55"), Some("merged")), "{recent}");
    assert_eq!(auto_logged(&b, id, "Auto-cancel (PR merged): cancelled the builds of PR #9%"), 1);

    // The host reads the cancelled build as stopped: no "may be broken" alert.
    h.rec.lock().checks[0].state = "stopped".into();
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "merged");
    assert!(dispatch::alerts(&b.app).iter().all(|a| !a["text"].as_str().unwrap_or("").contains("merged before its checks finished")), "{:?}", dispatch::alerts(&b.app));
    assert!(!b.get("/pr-builds")["stopped"].as_bool().unwrap(), "auto-cancel doesn't stop PR builds");
}

#[test]
fn an_override_merge_auto_cancels_the_running_builds_and_closes_the_task() {
    let b = auto_board();
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    *h.stops.lock() = vec!["CI #55".into()];
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.task(id).st("pr_phase"), "checks");

    // The owner merges past the running build (#1327): the board marks it merged itself, so the
    // merged trigger fires there, not on a later read.
    b.post(&format!("/tasks/T{id}/pr/merge"), json!({"override": true}));
    assert_eq!(h.rec.lock().state, "MERGED");
    let q = b.queue();
    assert_eq!(q.len(), 1, "{q:?}");
    assert_eq!((q[0]["reason"].as_str(), q[0]["head"].as_str(), &q[0]["spare"]), (Some("merged"), Some("h1"), &json!(["main"])));
    assert_eq!(b.flow(id)["auto_cancelled"]["h1"]["reason"], "merged");
    assert_eq!(b.task(id).st("pr_phase"), "merged", "it doesn't wait on the builds it cancelled");
    assert_eq!(auto_logged(&b, id, "Merged PR #9 before % finished%"), 0);

    // The next read sees it merged with the build still running: no second cancel, still merged.
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.queue().len(), 1);
    assert_eq!(b.task(id).st("pr_phase"), "merged");

    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel h1 sparing main".to_string()), "{:?}", h.calls());
    let recent = &b.get("/pr-builds")["recent"];
    assert_eq!((recent[0]["build"].as_str(), recent[0]["reason"].as_str()), (Some("CI #55"), Some("merged")), "{recent}");
}

#[test]
fn a_newer_push_cancels_only_the_older_commit_s_builds() {
    let b = auto_board();
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();

    h.rec.lock().head = "h2".into();
    prflow::refresh(&b.app).unwrap();
    let q = b.queue();
    assert_eq!(q.len(), 1, "{q:?}");
    assert_eq!((q[0]["head"].as_str(), q[0]["reason"].as_str(), &q[0]["only_head"]), (Some("h1"), Some("superseded"), &json!(true)));
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    let calls = h.calls();
    assert!(calls.contains(&"cancel h1 sparing main".to_string()), "{calls:?}");
    assert!(!calls.iter().any(|c| c.contains("h2") && c.starts_with("cancel")), "the newest push's builds run on: {calls:?}");
    assert_eq!(b.task(id).st("pr_phase"), "checks", "the newest push's checks still count");
    assert!(b.flow(id)["auto_cancelled"].get("h2").is_none());
}

#[test]
fn changes_requested_cancels_the_builds_and_their_stop_is_no_failure() {
    let b = auto_board();
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    request_changes(&h);
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.queue().len(), 1);
    assert_eq!(b.queue()[0]["reason"], "changes_requested");
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.queue().iter().filter(|x| x["round"] == 0).count(), 0, "asked once per request");

    // A CI that reads a cancelled build as failed.
    h.rec.lock().checks[0].state = "failed".into();
    prflow::refresh(&b.app).unwrap();
    assert_ne!(b.task(id).st("pr_phase"), "fix", "the board stopped that build");
    let status = taskboardd::prcmds::status(&b.app, id).unwrap();
    assert_eq!(status["failures"], json!([]), "{status}");
}

#[test]
fn a_check_that_failed_before_the_auto_cancel_still_counts() {
    let b = auto_board();
    let id = b.pr_task(GH);
    let mut rec = on_feat();
    rec.checks.push(Check { name: "lint".into(), state: "failed".into(), url: None, at: None });
    let h = FakeHost::new("github", rec);
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    request_changes(&h);
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.flow(id)["auto_cancelled"]["h1"]["settled"], json!(["lint"]));
    h.rec.lock().checks[0].state = "failed".into();
    prflow::refresh(&b.app).unwrap();
    let status = taskboardd::prcmds::status(&b.app, id).unwrap();
    let failed: Vec<&str> = status["failures"].as_array().unwrap().iter().map(|f| f["check"].as_str().unwrap()).collect();
    assert_eq!(failed, vec!["lint"], "{status}");
}

#[test]
fn a_failed_task_auto_cancels_its_open_pr_s_builds() {
    let b = auto_board();
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    *h.stops.lock() = vec!["CI #55".into()];
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    reports::finish_task(&b.app, &b.task(id), "owner", "Not needed", true, None).unwrap();
    let q = b.queue();
    assert_eq!((q.len(), q[0]["reason"].as_str(), q[0]["task_id"].as_i64()), (1, Some("task_failed"), Some(id)), "{q:?}");
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel h1 sparing main".to_string()), "{:?}", h.calls());
    assert_eq!(auto_logged(&b, id, "Auto-cancel (task failed): cancelled%"), 1);
}

#[test]
fn a_trigger_turned_off_or_a_pr_from_its_base_branch_cancels_nothing() {
    let b = board_with(|c, _| {
        c.pr_builds.auto_cancel.on = true;
        c.pr_builds.auto_cancel.when = vec!["merged".into()];
    });
    b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    h.rec.lock().head = "h2".into();
    prflow::refresh(&b.app).unwrap();
    assert!(b.queue().is_empty(), "superseded is off");
    {
        let mut r = h.rec.lock();
        r.branch = "main".into();
        r.state = "MERGED".into();
    }
    prflow::refresh(&b.app).unwrap();
    assert!(b.queue().is_empty(), "a PR from its base branch: its builds are the base's");
}

#[test]
fn an_owner_pr_off_the_board_is_auto_cancelled_when_it_merges_and_kept_through_a_resume() {
    let b = auto_board();
    let h = FakeHost::new("github", on_feat());
    prhost::install(&b.app, h.clone());
    let pr = |state: &str, head: &str| json!({"url": "https://github.com/acme/webapp/pull/5", "kind": "pr", "mine": true, "state": state, "branch": "feat", "head": head, "base": "main"});
    b.post("/prs/event", pr("open", "h1"));
    let v = b.post("/prs/event", pr("open", "h2"));
    assert_eq!(v["owner_pr"]["auto_cancel"], json!(["superseded"]));
    let v = b.post("/prs/event", pr("merged", "h2"));
    assert_eq!(v["owner_pr"]["auto_cancel"], json!(["merged"]));
    let q = b.queue();
    assert_eq!(q.iter().map(|x| (x["head"].as_str().unwrap(), x["reason"].as_str().unwrap(), x["num"].as_i64().unwrap())).collect::<Vec<_>>(),
               vec![("h1", "superseded", 5), ("h2", "merged", 5)]);

    b.post("/pr-builds", json!({"stopped": true, "who": "Sam"}));
    b.post("/pr-builds", json!({"stopped": false, "who": "Sam"}));
    assert_eq!(b.queue().len(), 2, "a resume keeps the auto-cancels");
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    let calls = h.calls();
    assert!(calls.contains(&"cancel h1 sparing main".to_string()) && calls.contains(&"cancel h2 sparing main".to_string()), "{calls:?}");
}

/// #1271: `tb project set --ci` names the CI a project's builds are cancelled through, over
/// config.toml's; `default` goes back to it; `tb project show` says which.
#[test]
fn a_project_s_own_ci_beats_config_toml_s_and_shows() {
    let b = board_with(|c, dir| {
        c.projects.entry("webapp".into()).or_default().pr_builds.ci = taskboardd::config::CiChoice::Azure;
        c.pr_builds.cancel.insert("github".into(), env_line(dir));
    });
    let shown = |b: &Board| b.get("/projects")["projects"].as_array().unwrap().iter().find(|p| p["name"] == "webapp").unwrap()["pr_builds"].clone();
    assert_eq!((shown(&b)["ci"].as_str(), &shown(&b)["ci_set"]), (Some("azure"), &Value::Null), "config.toml's");

    let v = b.post("/projects/webapp", json!({"ci": "GitHub"}));
    assert_eq!((v["pr_builds"]["ci"].as_str(), v["pr_builds"]["ci_set"].as_str()), (Some("github"), Some("github")));
    b.pr_task(BB);
    let h = FakeHost::new("bitbucket", Record { branch: "feat/x".into(), ..running() });
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    b.post("/pr-builds", json!({"stopped": true}));
    assert!(b.queue().iter().all(|x| x["provider"] == "github"), "{:?}", b.queue());

    let v = b.post("/projects/webapp", json!({"ci": "default"}));
    assert_eq!((v["pr_builds"]["ci"].as_str(), &v["pr_builds"]["ci_set"]), (Some("azure"), &Value::Null));
    b.post("/projects/webapp", json!({"ci": "auto"}));
    assert_eq!((shown(&b)["ci"].as_str(), shown(&b)["ci_set"].as_str()), (Some("auto"), Some("auto")), "auto over config.toml's azure");
    let e = api::dispatch(&b.app, "POST", "/projects/webapp", &Query::new(), &json!({"ci": "jenkins"})).unwrap_err();
    assert_eq!(e.status, 400, "{}", e.message);
}

/// #1271: `tb project set --auto-cancel-builds` turns auto-cancel on for one project, for the triggers
/// it names, or off over `[pr_builds.auto_cancel]`; `tb pr-builds` lists the projects that say.
#[test]
fn a_project_s_own_auto_cancel_beats_the_board_s() {
    let b = board_with(|_, _| {});
    let v = b.post("/projects/webapp", json!({"auto_cancel_builds": "merged, superseded"}));
    assert_eq!(v["pr_builds"]["auto_cancel"], json!({"on": true, "when": ["merged", "superseded"]}));
    assert_eq!(v["pr_builds"]["auto_cancel_set"], true);
    assert_eq!(b.get("/pr-builds")["auto_cancel"]["projects"], json!({"webapp": {"on": true, "when": ["merged", "superseded"]}}));

    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    request_changes(&h);
    prflow::refresh(&b.app).unwrap();
    assert!(b.queue().is_empty(), "changes requested isn't one of its triggers");
    h.rec.lock().state = "MERGED".into();
    prflow::refresh(&b.app).unwrap();
    assert_eq!(b.queue().iter().map(|x| x["reason"].as_str().unwrap()).collect::<Vec<_>>(), vec!["merged"], "on for this project though the board's is off");
    assert_eq!(b.flow(id)["auto_cancelled"]["h1"]["reason"], "merged");

    let e = api::dispatch(&b.app, "POST", "/projects/webapp", &Query::new(), &json!({"auto_cancel_builds": "merged,landed"})).unwrap_err();
    assert_eq!(e.status, 400);
    assert!(e.message.contains("landed"), "{}", e.message);
    let v = b.post("/projects/webapp", json!({"auto_cancel_builds": "default"}));
    assert_eq!((v["pr_builds"]["auto_cancel"]["on"].as_bool(), v["pr_builds"]["auto_cancel_set"].as_bool()), (Some(false), Some(false)));
    assert_eq!(b.get("/pr-builds")["auto_cancel"]["projects"], json!({}));
}

/// #1271: a project set off keeps its PRs' builds though the board auto-cancels.
#[test]
fn a_project_with_auto_cancel_off_keeps_its_builds() {
    let b = auto_board();
    b.post("/projects/webapp", json!({"auto_cancel_builds": "off"}));
    b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    h.rec.lock().state = "MERGED".into();
    prflow::refresh(&b.app).unwrap();
    assert!(b.queue().is_empty(), "{:?}", b.queue());
    let pr = json!({"url": "https://github.com/acme/webapp/pull/5", "kind": "pr", "mine": true, "state": "open", "branch": "feat", "head": "h1", "base": "main"});
    b.post("/prs/event", pr.clone());
    let mut merged = pr;
    merged["state"] = json!("merged");
    let v = b.post("/prs/event", merged);
    assert!(v["owner_pr"].get("auto_cancel").is_none(), "a hand-opened PR in its repo goes by its project too: {v}");
    assert!(b.queue().is_empty());
}

/// #1271: a declined PR's builds are auto-cancelled, sparing its base, and its stopped checks raise no alert.
#[test]
fn a_declined_pr_s_builds_are_auto_cancelled() {
    let b = auto_board();
    let id = b.pr_task(GH);
    let h = FakeHost::new("github", on_feat());
    *h.stops.lock() = vec!["CI #55".into()];
    prhost::install(&b.app, h.clone());
    prflow::refresh(&b.app).unwrap();
    h.rec.lock().state = "CLOSED".into();
    prflow::refresh(&b.app).unwrap();
    let q = b.queue();
    assert_eq!(q.iter().map(|x| (x["reason"].as_str().unwrap(), x["spare"].clone())).collect::<Vec<_>>(), vec![("declined", json!(["main"]))], "{q:?}");
    assert_eq!(b.flow(id)["auto_cancelled"]["h1"]["reason"], "declined");
    b.due_now();
    prbuilds::tick(&b.app).unwrap();
    assert!(h.calls().contains(&"cancel h1 sparing main".to_string()), "{:?}", h.calls());
    assert_eq!(b.get("/pr-builds")["recent"][0]["reason"], "declined");
    h.rec.lock().checks[0].state = "stopped".into();
    prflow::refresh(&b.app).unwrap();
    // Only the closed PR's own alert: none for its stopped build.
    let alerts = dispatch::alerts(&b.app);
    assert!(alerts.iter().all(|a| a["key"] == "pr-closed:1"), "{alerts:?}");
}

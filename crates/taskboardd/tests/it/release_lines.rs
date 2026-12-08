//! Release lines: one project's products, each with its own tags on any branch, whose releases hold the
//! work a tag's history has (cherry-picks found by ticket key), one release per channel a task reached.

use std::path::Path;
use std::process::Command;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::board;
use taskboardd::config::Config;
use taskboardd::p;
use taskboardd::{release_lines, release_stages};

fn git(repo: &Path, args: &[&str]) {
    let out = Command::new("git").arg("-C").arg(repo).args(["-c", "user.name=T", "-c", "user.email=t@example.com"]).args(args).output().unwrap();
    assert!(out.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&out.stderr));
}

fn commit(repo: &Path, subject: &str) {
    git(repo, &["commit", "--allow-empty", "-q", "-m", subject]);
}

fn new_board() -> (tempfile::TempDir, std::sync::Arc<App>, std::path::PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    let repo = dir.path().join("mono");
    std::fs::create_dir_all(&repo).unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    commit(&repo, "First");
    let projects = json!([{"name": "mono", "path": repo.to_string_lossy()}]);
    app.db.set_setting("midna_projects", Some(&projects.to_string())).unwrap();
    (dir, app, repo)
}

fn q(pairs: &[(&str, &str)]) -> Query {
    pairs.iter().map(|(k, v)| (k.to_string(), v.to_string())).collect()
}

fn try_call(app: &App, method: &str, path: &str, query: &Query, body: Value) -> Result<Value, (u16, String)> {
    api::dispatch(app, method, path, query, &body).map_err(|e| (e.status, e.message))
}

fn call(app: &App, method: &str, path: &str, body: Value) -> Value {
    try_call(app, method, path, &Query::new(), body).unwrap()
}

fn goal(app: &App, name: &str, product: &str) -> i64 {
    let g = call(app, "POST", "/goals", json!({"name": name, "project": "mono"}))["id"].as_i64().unwrap();
    app.db.x("UPDATE goals SET product = ? WHERE id = ?", p![product, g]).unwrap();
    g
}

fn task(app: &App, title: &str, goal: i64, pr: Option<i64>, key: Option<&str>) -> i64 {
    let id = call(app, "POST", "/tasks", json!({"title": title, "detail": "Do it.", "project": "mono", "goal": format!("G{goal}")}))["id"].as_i64().unwrap();
    let mut f = vec![("status", json!("done")), ("finished_at", json!(taskboardd::util::now_iso())), ("goal_id", json!(goal))];
    if let Some(n) = pr {
        f.extend([("pr_num", json!(n)), ("pr_url", json!(format!("https://github.com/o/mono/pull/{n}"))), ("pr_phase", json!("merged"))]);
    }
    if let Some(k) = key {
        f.push(("jira_key", json!(k)));
    }
    board::update_task(app, id, f).unwrap();
    id
}

fn look(app: &App) {
    for l in release_lines::lines_of(app, "mono").unwrap() {
        while release_lines::look(app, taskboardd::util::RowExt::id(&l), false).unwrap() > 0 {}
    }
}

/// (name, tasks) of the line's releases on a channel, oldest first.
fn releases(app: &App, line: &str, channel: &str) -> Vec<(String, Vec<String>)> {
    let v = try_call(app, "GET", "/releases", &q(&[("project", "mono"), ("line", line), ("channel", channel)]), json!({})).unwrap();
    let mut out: Vec<(String, Vec<String>)> = v["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let shown = try_call(app, "GET", &format!("/releases/{}", r["ref"].as_str().unwrap()), &Query::new(), json!({})).unwrap();
            let tasks = shown["groups"].as_array().unwrap().iter().flat_map(|g| g["tasks"].as_array().unwrap().iter().map(|t| t["ref"].as_str().unwrap().to_string())).collect();
            (r["name"].as_str().unwrap().to_string(), tasks)
        })
        .collect();
    out.reverse();
    out
}

#[test]
fn a_line_reads_its_tags_on_any_branch_into_a_release_per_channel() {
    let (_d, app, repo) = new_board();
    let add = json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "project": "mono"});
    assert_eq!(try_call(&app, "POST", "/releases/lines", &Query::new(), add.clone()).unwrap_err().0, 409, "releases are off");
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    let line = call(&app, "POST", "/releases/lines", add.clone());
    assert_eq!(line["takes"], json!(["product:Mobile"]));
    assert_eq!(try_call(&app, "POST", "/releases/lines", &Query::new(), add).unwrap_err().0, 409, "the name is taken");

    let m = goal(&app, "Mobile work", "Mobile");
    let d = goal(&app, "Desktop work", "Desktop");
    let one = task(&app, "One", m, Some(1), None);
    let picked = task(&app, "Picked", m, None, Some("MOB-7"));
    let desk = task(&app, "Desk", d, Some(3), None);

    commit(&repo, "Merge pull request #1 from o/feat/one");
    commit(&repo, "Desk (#3)");
    git(&repo, &["checkout", "-q", "-b", "release/1.88"]);
    git(&repo, &["tag", "mobile_earlyaccess_1.88-build.1"]);
    git(&repo, &["checkout", "-q", "main"]);
    commit(&repo, "MOB-7: fix the crash");
    git(&repo, &["checkout", "-q", "release/1.88"]);
    commit(&repo, "Fix the crash\n\n(cherry picked for MOB-7)");
    git(&repo, &["tag", "mobile_earlyaccess_1.88-build.2"]);
    git(&repo, &["tag", "mobile_production_1.88-RC.1"]);
    git(&repo, &["tag", "mobile_staging_1.88"]);
    git(&repo, &["checkout", "-q", "main"]);
    look(&app);

    let (t1, tp) = (format!("T{one}"), format!("T{picked}"));
    assert_eq!(
        releases(&app, "mobile", "early_access"),
        vec![("1.88 build 1".to_string(), vec![t1.clone()]), ("1.88 build 2".to_string(), vec![tp.clone()])],
        "each task in its first early access build; the desktop task isn't the line's"
    );
    assert_eq!(releases(&app, "mobile", "official"), vec![("1.88 RC 1".to_string(), vec![t1.clone(), tp.clone()])], "the same tasks in an official release too");
    let held = release_lines::task_releases(&app, picked).unwrap();
    assert_eq!(held[0]["furthest"], "official");
    assert_eq!(held[0]["releases"].as_array().unwrap().iter().find(|r| r["channel"] == "early_access").unwrap()["how"], "key");
    assert!(release_lines::task_releases(&app, desk).unwrap().iter().all(|l| l["releases"].as_array().unwrap().is_empty()));

    // The project's own line is untouched: the line's releases aren't in it, and the work is still unreleased there.
    let own = try_call(&app, "GET", "/releases", &q(&[("project", "mono"), ("line", "none")]), json!({})).unwrap();
    assert!(own["releases"].as_array().unwrap().is_empty());
    assert_eq!(own["unreleased"], 3);

    // The version ships: its official release takes the version's name.
    git(&repo, &["tag", "mobile_production_1.88", "release/1.88"]);
    look(&app);
    let official = try_call(&app, "GET", "/releases", &q(&[("project", "mono"), ("line", "mobile"), ("channel", "official")]), json!({})).unwrap();
    assert_eq!(official["releases"].as_array().unwrap().len(), 1);
    assert_eq!(official["releases"][0]["name"], "1.88");
    assert_eq!(official["releases"][0]["shipped"], true);
    let r = official["releases"][0]["ref"].as_str().unwrap().to_string();

    // Tags say what's in a line release, not people.
    assert_eq!(try_call(&app, "POST", &format!("/releases/{r}/fail"), &Query::new(), json!({})).unwrap_err().0, 409);
    assert_eq!(try_call(&app, "POST", "/releases/move", &Query::new(), json!({"task": t1, "release": r})).unwrap_err().0, 409);

    // Taking every task reads the tags again.
    let line = call(&app, "POST", "/releases/lines/mobile", json!({"takes": "all", "project": "mono"}));
    assert_eq!(line["takes"], json!([]));
    look(&app);
    assert_eq!(releases(&app, "mobile", "early_access")[0].1, vec![t1.clone(), format!("T{desk}")]);

    let listed = try_call(&app, "GET", "/releases/lines", &q(&[("project", "mono")]), json!({})).unwrap();
    assert_eq!(listed["lines"][0]["channels"]["early_access"]["releases"], 2);
    assert_eq!(listed["lines"][0]["channels"]["official"]["latest"]["name"], "1.88");
    assert_eq!(listed["lines"][0]["waiting_tags"], 0);

    call(&app, "POST", "/releases/lines/mobile/remove", json!({"project": "mono"}));
    let all = try_call(&app, "GET", "/releases", &q(&[("project", "mono")]), json!({})).unwrap();
    assert!(all["releases"].as_array().unwrap().is_empty(), "its releases went with it");
}

#[test]
fn a_new_line_reads_newest_tags_first_and_tasks_still_land_in_their_first_build() {
    let (_d, app, repo) = new_board();
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    let m = goal(&app, "Mobile work", "Mobile");
    let one = task(&app, "One", m, Some(1), None);
    let tag = |name: &str, day: u32| {
        let date = format!("2026-01-{day:02}T12:00:00Z");
        let out = Command::new("git").arg("-C").arg(&repo).env("GIT_COMMITTER_DATE", &date).args(["-c", "user.name=T", "-c", "user.email=t@example.com", "tag", "-a", "-m", name, name]).output().unwrap();
        assert!(out.status.success());
    };
    commit(&repo, "One (#1)");
    // 2.0's first candidate predates 2.1's, which predates 2.0's last: 2.0 is still the earlier release.
    tag("m_2.0-RC.1", 1);
    tag("m_2.1-RC.1", 2);
    tag("m_2.0-RC.2", 3);
    for n in 1..=27 {
        tag(&format!("m_earlyaccess_3.0-build.{n:02}"), 3 + n.min(25));
    }
    let id = call(&app, "POST", "/releases/lines", json!({"name": "m", "tags": "m_*", "project": "mono"}));
    assert_eq!(id["waiting_tags"], 0, "not looked at yet");
    let line = taskboardd::util::RowExt::id(&release_lines::lines_of(&app, "mono").unwrap()[0]);
    let told = || app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND kind = 'release'", p![one]).unwrap();

    release_lines::look(&app, line, false).unwrap();
    let listed = try_call(&app, "GET", "/releases/lines", &q(&[("project", "mono")]), json!({})).unwrap();
    assert_eq!(listed["lines"][0]["waiting_tags"], 5);
    assert_eq!(listed["lines"][0]["channels"]["early_access"]["latest"]["name"], "3.0 build 27", "the newest build is there at once");
    assert_eq!(told(), 0, "an older tag may still hold it");

    look(&app);
    let t1 = format!("T{one}");
    let holding = |channel: &str| releases(&app, "m", channel).into_iter().filter(|(_, tasks)| tasks.contains(&t1)).map(|(name, _)| name).collect::<Vec<_>>();
    assert_eq!(holding("early_access"), vec!["3.0 build 1"]);
    assert_eq!(holding("official"), vec!["2.0 RC 2"]);
    assert_eq!(told(), 2, "said once for each channel");
}

#[test]
fn a_line_takes_tasks_by_area_and_unknown_lines_are_not_found() {
    let (_d, app, repo) = new_board();
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    std::fs::write(repo.join(".taskboard.toml"), "[[areas]]\nname = \"Quill\"\npaths = [\"quill\"]\n").unwrap();
    let line = call(&app, "POST", "/releases/lines", json!({"name": "app", "tags": "app_*", "takes": ["area:quill"], "project": "mono"}));
    assert_eq!(line["takes"], json!(["area:Quill"]));
    let bad = try_call(&app, "POST", "/releases/lines", &Query::new(), json!({"name": "x", "tags": "x_*", "takes": ["team:core"], "project": "mono"}));
    assert_eq!(bad.unwrap_err().0, 400);
    assert_eq!(try_call(&app, "GET", "/releases", &q(&[("project", "mono"), ("line", "desktop")]), json!({})).unwrap_err().0, 404);
    assert_eq!(try_call(&app, "GET", "/releases", &q(&[("project", "mono"), ("channel", "beta")]), json!({})).unwrap_err().0, 400);
    assert_eq!(try_call(&app, "POST", "/releases/lines/desktop", &Query::new(), json!({"tags": "d_*", "project": "mono"})).unwrap_err().0, 404);
}

#[test]
fn a_task_of_its_own_product_keeps_off_its_goals_line_and_leaves_releases_it_was_in() {
    let (_d, app, repo) = new_board();
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    std::fs::write(repo.join(".taskboard.toml"), "[[areas]]\nname = \"Tooling\"\npaths = [\"ci\"]\n").unwrap();
    call(&app, "POST", "/releases/lines", json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "project": "mono"}));
    let m = goal(&app, "Mobile work", "Mobile");
    let app_task = task(&app, "Screen", m, Some(1), None);
    let harness = task(&app, "Test harness", m, Some(2), None);
    let ci = task(&app, "CI setup", m, Some(3), None);
    commit(&repo, "Merge pull request #1 from o/feat/screen");
    commit(&repo, "Merge pull request #2 from o/feat/harness");
    commit(&repo, "Merge pull request #3 from o/feat/ci");
    git(&repo, &["tag", "mobile_earlyaccess_1.0-build.1"]);
    look(&app);
    let (ta, th, tc) = (format!("T{app_task}"), format!("T{harness}"), format!("T{ci}"));
    assert_eq!(releases(&app, "mobile", "early_access"), vec![("1.0 build 1".to_string(), vec![ta.clone(), th.clone(), tc.clone()])], "the goal's product takes them all");

    // The harness takes no product of its own: off the line at once, and the board says whose product it is.
    let shown = call(&app, "POST", &format!("/tasks/{th}"), json!({"product": "none"}));
    assert_eq!(shown["product"], json!({"product": null, "from": "task"}));
    assert!(shown["stages"].as_array().unwrap().is_empty(), "no line takes it: {}", shown["stages"]);
    assert_eq!(call(&app, "GET", &format!("/tasks/{ta}"), json!({}))["product"], json!({"product": "Mobile", "from": "goal"}));
    assert_eq!(releases(&app, "mobile", "early_access"), vec![("1.0 build 1".to_string(), vec![ta.clone(), tc.clone()])]);

    // A line can skip an area too; a membership recorded before it is dropped at the line's next look.
    app.db.x("UPDATE tasks SET area = 'Tooling' WHERE id = ?", p![ci]).unwrap();
    look(&app);
    assert_eq!(releases(&app, "mobile", "early_access"), vec![("1.0 build 1".to_string(), vec![ta.clone(), tc.clone()])], "the line still takes the area");
    let line = call(&app, "POST", "/releases/lines/mobile", json!({"takes": ["product:Mobile", "!area:tooling"], "project": "mono"}));
    assert_eq!(line["takes"], json!(["product:Mobile", "!area:Tooling"]));
    look(&app);
    assert_eq!(releases(&app, "mobile", "early_access"), vec![("1.0 build 1".to_string(), vec![ta.clone()])], "the skipped area keeps off");

    // Back to its goal's product: later builds take it again.
    let shown = call(&app, "POST", &format!("/tasks/{th}"), json!({"product": "goal"}));
    assert_eq!(shown["product"], json!({"product": "Mobile", "from": "goal"}));
    assert_eq!(shown["stages"][0]["line"], "mobile");
}

fn head(repo: &Path) -> String {
    let out = Command::new("git").arg("-C").arg(repo).args(["rev-parse", "HEAD"]).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

fn nightly_event(id: &str, sha: &str, at: &str, extra: Value) -> Value {
    let mut ev = json!({"v": 1, "id": id, "kind": "build", "at": at, "source": "ci-relay", "repo": "o/mono", "branch": "main",
                        "head": sha, "state": "passed", "pipeline": "nightly.yml"});
    for (k, v) in extra.as_object().unwrap() {
        ev[k] = v.clone();
    }
    ev
}

/// A task's stage on the line: (stage, build).
fn stage(app: &App, task: i64) -> (Value, Value) {
    let d = call(app, "GET", &format!("/tasks/T{task}"), json!({}));
    let s = &d["stages"][0];
    assert_eq!(s["line"], "mobile");
    (s["stage"].clone(), s["build"].clone())
}

#[test]
fn nightly_runs_hold_merged_work_until_a_tag_picks_it_up() {
    let (_d, app, repo) = new_board();
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    let line = call(&app, "POST", "/releases/lines", json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "nightly": "nightly.yml", "project": "mono"}));
    assert_eq!(line["nightly"], "nightly.yml");
    let m = goal(&app, "Mobile work", "Mobile");
    let one = task(&app, "One", m, Some(1), None);
    let two = task(&app, "Two", m, Some(2), None);
    let three = task(&app, "Three", m, Some(3), None);
    let open = task(&app, "Open", m, None, Some("MOB-9"));
    assert_eq!(stage(&app, one), (json!("merged"), Value::Null));
    assert_eq!(stage(&app, open), (Value::Null, Value::Null), "not merged: no stage yet");

    commit(&repo, "Merge pull request #1 from o/feat/one");
    let first = iso_ago(3600.0);
    let r = call(&app, "POST", "/stream/events", nightly_event("n1", &head(&repo), &first, json!({})));
    assert_eq!(r["results"][0]["result"]["nightly"], json!(["mobile"]), "{r}");
    for (id, extra) in [("n0", json!({"state": "failed"})), ("c1", json!({"pipeline": "ci"}))] {
        let r = call(&app, "POST", "/stream/events", nightly_event(id, &head(&repo), &first, extra));
        assert!(r["results"][0]["result"].get("nightly").is_none(), "a failed run or another pipeline isn't a nightly: {r}");
    }
    look(&app);
    let built = release_stages::nightly_name(&first[..10], "n1");
    assert_eq!(releases(&app, "mobile", "nightly"), vec![(built.clone(), vec![format!("T{one}")])]);
    assert_eq!(stage(&app, one), (json!("nightly"), json!(built)));
    assert_eq!(stage(&app, two), (json!("merged"), Value::Null));

    // A tag picks up both; the next nightly doesn't take what a tag already holds.
    commit(&repo, "Merge pull request #2 from o/feat/two");
    git(&repo, &["tag", "mobile_earlyaccess_1.88-build.1"]);
    let later = iso_ago(-60.0);
    call(&app, "POST", "/stream/events", nightly_event("n2", &head(&repo), &later, json!({"name": "20991231.7"})));
    look(&app);
    let nightlies = releases(&app, "mobile", "nightly");
    let second = release_stages::nightly_name(&later[..10], "n2");
    assert_eq!(nightlies, vec![(built.clone(), vec![format!("T{one}")]), (second.clone(), vec![])], "named by day and run id");
    let found = try_call(&app, "GET", "/releases/build", &q(&[("project", "mono"), ("name", "20991231.7")]), json!({})).unwrap();
    assert_eq!(found["name"], json!(second), "the CI's own build number finds it");
    let found = try_call(&app, "GET", "/releases/build", &q(&[("project", "mono"), ("name", &format!("nightly {second}"))]), json!({})).unwrap();
    assert_eq!(found["name"], json!(second));
    assert_eq!(stage(&app, one), (json!("early_access"), json!("1.88 build 1")));
    assert_eq!(stage(&app, two), (json!("early_access"), json!("1.88 build 1")));
    let d = call(&app, "GET", &format!("/tasks/T{one}"), json!({}));
    assert_eq!(d["stages"][0]["reached"]["nightly"]["build"], json!(built), "it keeps the nightly it reached");

    let listed = |stage: &str| -> Vec<String> {
        let v = try_call(&app, "GET", "/releases/lines/mobile/tasks", &q(&[("project", "mono"), ("stage", stage)]), json!({})).unwrap();
        v["tasks"].as_array().unwrap().iter().map(|t| t["task"].as_str().unwrap().to_string()).collect()
    };
    assert_eq!(listed("early_access").len(), 2);
    assert_eq!(listed("merged"), vec![format!("T{three}")], "an open task isn't merged");
    let page = try_call(&app, "GET", "/releases/lines/mobile/tasks", &q(&[("project", "mono"), ("limit", "1")]), json!({})).unwrap();
    assert_eq!(page["tasks"].as_array().unwrap().len(), 1);
    assert_eq!(page["more"], true);

    // Another nightly workflow drops the runs of the old one.
    call(&app, "POST", "/releases/lines/mobile", json!({"nightly": "none", "project": "mono"}));
    assert!(releases(&app, "mobile", "nightly").is_empty());
    assert_eq!(stage(&app, one).0, json!("early_access"));
}

fn branch_commit(repo: &Path, branch: &str, subject: &str) -> String {
    git(repo, &["switch", "-q", "-c", branch]);
    commit(repo, subject);
    let sha = head(repo);
    git(repo, &["switch", "-q", "main"]);
    sha
}

/// (run, name, skipped) of the line's runs, oldest first.
fn runs(app: &App) -> Vec<(String, String, Option<String>)> {
    app.db
        .q("SELECT * FROM line_runs ORDER BY made_at, id", vec![])
        .unwrap()
        .iter()
        .map(|r| (r["run"].as_str().unwrap().to_string(), r["name"].as_str().unwrap().to_string(), r["skipped"].as_str().map(str::to_string)))
        .collect()
}

#[test]
fn only_default_branch_runs_the_line_lets_through_are_nightlies() {
    let (_d, app, repo) = new_board();
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    call(&app, "POST", "/releases/lines", json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "nightly": "nightly.yml", "project": "mono"}));
    let m = goal(&app, "Mobile work", "Mobile");
    let one = task(&app, "One", m, Some(1), None);
    commit(&repo, "Merge pull request #1 from o/feat/one");
    let main_sha = head(&repo);
    let feature = branch_commit(&repo, "feature/two", "Work on two");

    // Pull-request runs and runs on another branch never get in.
    let day = iso_ago(3600.0);
    for (id, extra) in [
        ("pr1", json!({"head": feature, "branch": "refs/heads/feature/two", "reason": "pullRequest"})),
        ("pr2", json!({"head": feature, "branch": "main", "pr": {"repo": "o/mono", "num": 2}})),
        ("br1", json!({"head": feature, "branch": "refs/heads/feature/two"})),
    ] {
        let r = call(&app, "POST", "/stream/events", nightly_event(id, &main_sha, &day, extra));
        assert!(r["results"][0]["result"].get("nightly").is_none(), "{id} isn't a nightly: {r}");
    }
    // A run that says nothing of its branch but built a commit the default branch hasn't: passed over
    // once it's old enough that the default branch would have it.
    let r = call(&app, "POST", "/stream/events", nightly_event("nb1", &feature, &iso_ago(3.0 * 86_400.0), json!({"branch": null})));
    assert_eq!(r["results"][0]["result"]["nightly"], json!(["mobile"]), "{r}");
    let r = call(&app, "POST", "/stream/events", nightly_event("ok1", &main_sha, &day, json!({"branch": "refs/heads/main", "reason": "manual"})));
    assert_eq!(r["results"][0]["result"]["nightly"], json!(["mobile"]), "refs/heads/main is the default branch: {r}");
    look(&app);
    let built = release_stages::nightly_name(&day[..10], "ok1");
    assert_eq!(releases(&app, "mobile", "nightly"), vec![(built.clone(), vec![format!("T{one}")])]);
    let skipped: Vec<_> = runs(&app).into_iter().filter_map(|(run, _, why)| Some((run, why?))).collect();
    assert_eq!(skipped, vec![("nb1".to_string(), "its commit isn't on the default branch".to_string())]);

    // A window and a requester narrow which default-branch runs count; changing them reads the runs again.
    let cron = json!({"started_at": format!("{}T05:25:00Z", &day[..10]), "requested_by": "svc-nightly"});
    call(&app, "POST", "/stream/events", nightly_event("cron1", &main_sha, &iso_ago(1800.0), cron));
    let bad = try_call(&app, "POST", "/releases/lines/mobile", &Query::new(), json!({"nightly_window": "early", "project": "mono"}));
    assert_eq!(bad.unwrap_err().0, 400);
    let line = call(&app, "POST", "/releases/lines/mobile", json!({"nightly_window": "5:00-6:00", "nightly_by": "SVC-nightly", "project": "mono"}));
    assert_eq!((line["nightly_window"].clone(), line["nightly_by"].clone()), (json!("05:00-06:00"), json!("SVC-nightly")));
    look(&app);
    let cron_name = release_stages::nightly_name(&day[..10], "cron1");
    assert_eq!(releases(&app, "mobile", "nightly"), vec![(cron_name.clone(), vec![format!("T{one}")])], "only the run the cron asked for");
    call(&app, "POST", "/releases/lines/mobile", json!({"nightly_window": "none", "nightly_by": "none", "project": "mono"}));
    look(&app);
    assert_eq!(releases(&app, "mobile", "nightly").len(), 2, "every default-branch run again");

    // The same run on another line gets that line's name in its own, so a name finds one build.
    call(&app, "POST", "/releases/lines", json!({"name": "watch", "tags": "watch_*", "nightly": "nightly.yml", "project": "mono"}));
    let at = iso_ago(600.0);
    call(&app, "POST", "/stream/events", nightly_event("ok2", &main_sha, &at, json!({})));
    let names: Vec<String> = runs(&app).into_iter().filter(|(run, _, _)| run == "ok2").map(|(_, name, _)| name).collect();
    let plain = release_stages::nightly_name(&at[..10], "ok2");
    assert_eq!(names, vec![plain.clone(), format!("{} (run ok2, watch)", &plain[..10])]);
    look(&app);
    let found = try_call(&app, "GET", "/releases/build", &q(&[("project", "mono"), ("name", &plain)]), json!({})).unwrap();
    assert_eq!(found["name"], json!(plain), "no --line needed");
}

#[test]
fn nightlies_named_the_old_way_and_pull_request_runs_are_cleaned_up() {
    let (_d, app, repo) = new_board();
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    let line = call(&app, "POST", "/releases/lines", json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "nightly": "nightly.yml", "project": "mono"}));
    assert!(line["nightly_window"].is_null());
    let m = goal(&app, "Mobile work", "Mobile");
    let one = task(&app, "One", m, Some(1), None);
    commit(&repo, "Merge pull request #1 from o/feat/one");
    let main_sha = head(&repo);
    let feature = branch_commit(&repo, "feature/two", "Work on two");
    let line_id = release_lines::lines_of(&app, "mono").unwrap()[0]["id"].as_i64().unwrap();

    // As an older board kept them: a pull request's run read first, holding the task, then the real nightly.
    let (early, late) = (iso_ago(7200.0), iso_ago(3600.0));
    for (run, sha, name, at, held) in [("77", &feature, "20261207.1", &early, true), ("78", &main_sha, "20261207.2", &late, false)] {
        let rid = app
            .db
            .insert("releases", taskboardd::fields!["project" => "mono", "name" => name, "line_id" => line_id, "channel" => "nightly", "made_at" => at, "source" => "ci"])
            .unwrap();
        app.db
            .insert("line_runs", taskboardd::fields!["line_id" => line_id, "run" => run, "sha" => sha, "name" => name, "made_at" => at, "release_id" => rid, "scanned_at" => at])
            .unwrap();
        if held {
            app.db.insert("release_tasks", taskboardd::fields!["task_id" => one, "line_id" => line_id, "channel" => "nightly", "release_id" => rid, "how" => "key", "at" => at]).unwrap();
        }
    }
    assert_eq!(releases(&app, "mobile", "nightly")[0], ("20261207.1".to_string(), vec![format!("T{one}")]));

    // The one-time re-read by ancestry comes first on an upgraded board.
    release_stages::reread_once(&app).unwrap();
    look(&app);
    let real = release_stages::nightly_name(&late[..10], "78");
    assert_eq!(releases(&app, "mobile", "nightly"), vec![(real.clone(), vec![format!("T{one}")])], "the pull request's run is gone; the task is in the real one");
    let found = try_call(&app, "GET", "/releases/build", &q(&[("project", "mono"), ("name", "20261207.2")]), json!({})).unwrap();
    assert_eq!(found["name"], json!(real), "the old name still finds it");
}

fn iso_ago(secs: f64) -> String {
    taskboardd::util::iso(taskboardd::util::now_ts() - secs)
}

/// Commits a change to `file` as someone else.
fn commit_as(repo: &Path, who: &str, file: &str, subject: &str) {
    std::fs::create_dir_all(repo.join(file).parent().unwrap()).unwrap();
    std::fs::write(repo.join(file), format!("{subject}\n")).unwrap();
    git(repo, &["add", file]);
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(["-c", &format!("user.name={who}"), "-c", &format!("user.email={}@example.com", who.to_lowercase()), "commit", "-q", "-m", subject])
        .output()
        .unwrap();
    assert!(out.status.success(), "{}", String::from_utf8_lossy(&out.stderr));
}

#[test]
fn lookups_go_both_ways_and_others_changes_to_my_files_name_their_build() {
    let (_d, app, repo) = new_board();
    // The board's owner commits as the repo's own user.email.
    git(&repo, &["config", "user.email", "t@example.com"]);
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    call(&app, "POST", "/releases/lines", json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "project": "mono"}));
    call(&app, "POST", "/releases/lines", json!({"name": "desktop", "tags": "app_*", "project": "mono"}));
    let m = goal(&app, "Mobile work", "Mobile");
    let mine = task(&app, "Retry the sync queue", m, Some(1), Some("MOB-412"));
    let bit = app.db.insert("bits", taskboardd::fields!["name" => "offline_sync", "kind" => "local", "project" => "mono"]).unwrap();
    app.db.insert("bit_links", taskboardd::fields!["bit_id" => bit, "task_id" => mine]).unwrap();

    commit_as(&repo, "T", "lib/sync/queue.dart", "Retry the sync queue (#1)");
    git(&repo, &["checkout", "-q", "-b", "backoff"]);
    commit_as(&repo, "Dana", "lib/sync/queue.dart", "Tune the retry backoff");
    git(&repo, &["checkout", "-q", "main"]);
    git(&repo, &["merge", "-q", "--no-ff", "backoff", "-m", "Merge pull request #5 from o/backoff\n\nTune the retry backoff"]);
    commit_as(&repo, "Lee", "lib/other.dart", "Unrelated (#6)");
    commit_as(&repo, "T", "lib/sync/queue.dart", "My own tweak (#7)");
    git(&repo, &["tag", "mobile_earlyaccess_1.88-build.1"]);
    git(&repo, &["tag", "app_earlyaccess_1.88-build.1"]);
    look(&app);

    // Which builds have the task, by ref or ticket key: each line's furthest, with its bits.
    let t = format!("T{mine}");
    for asked in [t.as_str(), "mob-412"] {
        let w = try_call(&app, "GET", "/releases/which", &q(&[("q", asked)]), json!({})).unwrap();
        let found = &w["tasks"][0];
        assert_eq!(found["task"], t.as_str());
        assert_eq!(found["bits"], json!(["offline_sync"]));
        let stages: Vec<(Value, Value, Value)> = found["stages"].as_array().unwrap().iter().map(|s| (s["line"].clone(), s["stage"].clone(), s["build"].clone())).collect();
        assert_eq!(stages, vec![(json!("mobile"), json!("early_access"), json!("1.88 build 1")), (json!("desktop"), json!("early_access"), json!("1.88 build 1"))]);
    }
    assert_eq!(try_call(&app, "GET", "/releases/which", &q(&[("q", "MOB-1")]), json!({})).unwrap_err().0, 404);
    assert_eq!(try_call(&app, "GET", "/releases/which", &q(&[("q", "sync queue")]), json!({})).unwrap_err().0, 400);

    // What's in a build, by its name: two lines have one by that name, so it says which.
    let build = |pairs: &[(&str, &str)]| try_call(&app, "GET", "/releases/build", &q(pairs), json!({}));
    assert_eq!(build(&[("project", "mono"), ("name", "1.88 build 1")]).unwrap_err().0, 409);
    assert_eq!(build(&[("project", "mono"), ("name", "1.88 build 9"), ("line", "mobile")]).unwrap_err().0, 404);
    let b = build(&[("project", "mono"), ("name", "1.88 Build 1"), ("line", "mobile")]).unwrap();
    assert_eq!(b["line"], "mobile");
    assert_eq!(b["bits_on"], json!(["offline_sync"]));
    assert_eq!(b["tags"][0]["tag"], "mobile_earlyaccess_1.88-build.1");
    let task_in = &b["groups"][0]["tasks"][0];
    assert_eq!((task_in["ref"].as_str(), task_in["how"].as_str(), task_in["stage"].as_str()), (Some(t.as_str()), Some("commit"), Some("early_access")));
    assert_eq!(task_in["bits"], json!(["offline_sync"]));

    // My work on the line carries its bits.
    let work = try_call(&app, "GET", "/releases/lines/mobile/tasks", &q(&[("project", "mono")]), json!({})).unwrap();
    assert_eq!(work["tasks"][0]["bits"], json!(["offline_sync"]));

    // Others' changes to files my tasks changed: Dana's merged PR, not Lee's other file nor my own tweak.
    let r = try_call(&app, "GET", "/releases/lines/mobile/related", &q(&[("project", "mono")]), json!({})).unwrap();
    assert_eq!((r["tasks"].as_i64(), r["files"].as_i64()), (Some(1), Some(1)), "{r}");
    let changes = r["changes"].as_array().unwrap();
    assert_eq!(changes.len(), 1, "{r}");
    let c = &changes[0];
    assert_eq!((c["title"].as_str(), c["pr"].as_i64(), c["author"].as_str()), (Some("Tune the retry backoff"), Some(5), Some("Dana")));
    assert_eq!(c["files"], json!(["lib/sync/queue.dart"]));
    assert_eq!(c["tasks"], json!([t]));
    assert_eq!((c["stage"].as_str(), c["build"].as_str()), (Some("early_access"), Some("1.88 build 1")));
    assert_eq!(try_call(&app, "GET", "/releases/lines/tablet/related", &q(&[("project", "mono")]), json!({})).unwrap_err().0, 404);
}

/// How many "In nightly …" lines a task's log has.
fn nightly_events(app: &App, task: i64) -> usize {
    app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND kind = 'release' AND text LIKE 'In nightly%'", p![task]).unwrap() as usize
}

#[test]
fn a_build_holds_a_task_by_its_merge_commit_not_its_ticket_key() {
    let (_d, app, repo) = new_board();
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    call(&app, "POST", "/releases/lines", json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "nightly": "nightly.yml", "project": "mono"}));
    let m = goal(&app, "Mobile work", "Mobile");
    // Merged long before the line's first run.
    let old = task(&app, "Old", m, Some(1), None);
    let long_ago = iso_ago(30.0 * 86_400.0);
    board::update_task(&app, old, vec![("created_at", json!(long_ago)), ("finished_at", json!(long_ago))]).unwrap();
    commit(&repo, "Old (#1)");
    // Its PR merges after a build whose history names its key.
    let late = task(&app, "Late", m, Some(2), Some("MOB-2"));
    // Its PR is still open: a tag's message naming its key doesn't hold it.
    let open = task(&app, "Open", m, Some(3), Some("MOB-3"));
    board::update_task(&app, open, vec![("pr_phase", json!("open"))]).unwrap();

    git(&repo, &["checkout", "-q", "-b", "feat/late"]);
    commit(&repo, "MOB-2: do the late work");
    git(&repo, &["checkout", "-q", "main"]);
    git(&repo, &["checkout", "-q", "-b", "release/1.9"]);
    commit(&repo, "MOB-3: picked before its PR merged");
    git(&repo, &["tag", "mobile_earlyaccess_1.9-build.1"]);
    git(&repo, &["checkout", "-q", "main"]);
    commit(&repo, "MOB-2: notes before the late work");
    let before_merge = head(&repo);

    let (first_at, second_at) = (iso_ago(7200.0), iso_ago(3600.0));
    let first = release_stages::nightly_name(&first_at[..10], "n1");
    let second = release_stages::nightly_name(&second_at[..10], "n2");
    call(&app, "POST", "/stream/events", nightly_event("n1", &before_merge, &first_at, json!({})));
    look(&app);
    assert_eq!(stage(&app, old), (json!("early_access"), json!("1.9 build 1")), "merged before the first run, in the tag");
    assert_eq!(stage(&app, open), (Value::Null, Value::Null), "an open PR is in no build, whatever a message names");
    let t_old = format!("T{old}");
    assert_eq!(releases(&app, "mobile", "nightly"), vec![(first.clone(), vec![t_old.clone()])], "the earlier build holds old work, not the work its PR merges later");
    assert_eq!(stage(&app, late), (json!("merged"), Value::Null));

    git(&repo, &["merge", "-q", "--no-ff", "feat/late", "-m", "Merged in feat/late (pull request #2)"]);
    call(&app, "POST", "/stream/events", nightly_event("n2", &head(&repo), &second_at, json!({})));
    look(&app);
    assert_eq!(stage(&app, late), (json!("nightly"), json!(second)), "the build with its merge commit holds it");
    assert_eq!(nightly_events(&app, late), 1);

    // Memberships made by the old rule are read again: the key put it in the earlier build.
    let line = app.db.val("SELECT id FROM release_lines", p![]).unwrap().as_i64().unwrap();
    let rid = |name: &str| app.db.val("SELECT id FROM releases WHERE name = ?", p![name]).unwrap().as_i64().unwrap();
    app.db.x("UPDATE release_tasks SET release_id = ?, how = 'key' WHERE task_id = ? AND channel = 'nightly'", p![rid(&first), late]).unwrap();
    app.db.insert("release_tasks", taskboardd::fields!["task_id" => open, "line_id" => line, "channel" => "nightly", "release_id" => rid(&first), "how" => "key"]).unwrap();
    assert_eq!(stage(&app, late), (json!("nightly"), json!(first)));
    release_stages::reread_once(&app).unwrap();
    look(&app);
    assert_eq!(stage(&app, late), (json!("nightly"), json!(second)));
    assert_eq!(stage(&app, open), (Value::Null, Value::Null));
    assert_eq!(releases(&app, "mobile", "nightly")[0], (first, vec![t_old]), "read again into the same releases");
    assert_eq!(nightly_events(&app, old), 1, "a task still in its build isn't told again");
    release_stages::reread_once(&app).unwrap();
    assert_eq!(app.db.count("SELECT COUNT(*) FROM line_runs WHERE scanned_at IS NULL", p![]).unwrap(), 0, "only once");
}

#[test]
fn others_changes_to_files_of_rebased_landings_are_related() {
    let (_d, app, repo) = new_board();
    git(&repo, &["config", "user.email", "t@example.com"]);
    call(&app, "POST", "/projects/mono", json!({"releases": "on"}));
    call(&app, "POST", "/releases/lines", json!({"name": "mobile", "tags": "mobile_*", "takes": ["product:Mobile"], "project": "mono"}));
    let m = goal(&app, "Mobile work", "Mobile");

    // My PR #11 lands rebased: its two commits go on main with no merge and no PR number.
    let rebased = task(&app, "Retry the sync queue", m, Some(11), None);
    git(&repo, &["checkout", "-q", "-b", "retry"]);
    commit_as(&repo, "T", "lib/sync/queue.dart", "Retry the sync queue");
    commit_as(&repo, "T", "lib/sync/backoff.dart", "Back off between tries");
    let head = String::from_utf8(Command::new("git").arg("-C").arg(&repo).args(["rev-parse", "HEAD"]).output().unwrap().stdout).unwrap();
    git(&repo, &["checkout", "-q", "main"]);
    commit_as(&repo, "Sam", "lib/other.dart", "Unrelated change");
    git(&repo, &["rebase", "-q", "main", "retry"]);
    git(&repo, &["checkout", "-q", "main"]);
    git(&repo, &["merge", "-q", "--ff-only", "retry"]);
    let rec = json!({"rec": {"head": head.trim(), "branch": "retry", "base": "main"}});
    app.db.x("UPDATE tasks SET pr_flow = ? WHERE id = ?", p![rec.to_string(), rebased]).unwrap();

    // My other task's PR is gone from this repo; its commit names its ticket key.
    let keyed = task(&app, "Fix the cart badge", m, Some(13), Some("MOB-9"));
    commit_as(&repo, "T", "lib/cart/badge.dart", "MOB-9 Fix the cart badge");

    // Others: a plain commit, a Bitbucket merge, and a plain commit on the keyed task's file.
    commit_as(&repo, "Dana", "lib/sync/queue.dart", "Log each retry");
    git(&repo, &["tag", "mobile_earlyaccess_1.88-build.1"]);
    git(&repo, &["checkout", "-q", "-b", "lee/jitter"]);
    commit_as(&repo, "Lee", "lib/sync/backoff.dart", "Add jitter");
    git(&repo, &["checkout", "-q", "main"]);
    git(&repo, &["merge", "-q", "--no-ff", "lee/jitter", "-m", "Merged in lee/jitter (pull request #12)\n\nAdd jitter"]);
    commit_as(&repo, "Kim", "lib/cart/badge.dart", "Round the badge");
    look(&app);

    let r = try_call(&app, "GET", "/releases/lines/mobile/related", &q(&[("project", "mono"), ("days", "7")]), json!({})).unwrap();
    assert_eq!((r["tasks"].as_i64(), r["files"].as_i64()), (Some(2), Some(3)), "{r}");
    let got: Vec<(Value, Value, Value, Value)> =
        r["changes"].as_array().unwrap().iter().map(|c| (c["author"].clone(), c["pr"].clone(), c["tasks"].clone(), c["build"].clone())).collect();
    let (rebased, keyed) = (format!("T{rebased}"), format!("T{keyed}"));
    assert_eq!(
        got,
        vec![
            (json!("Kim"), Value::Null, json!([keyed]), Value::Null),
            (json!("Lee"), json!(12), json!([rebased]), Value::Null),
            (json!("Dana"), Value::Null, json!([rebased]), json!("1.88 build 1")),
        ],
        "{r}"
    );
}

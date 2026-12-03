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
    let built = release_stages::nightly_name(&first[..10], 1);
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
    assert_eq!(nightlies, vec![(built.clone(), vec![format!("T{one}")]), ("20991231.7".to_string(), vec![])], "the CI's own build number names it");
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

//! A goal made for a GitHub issue closes it once the goal finishes, since each of its PRs only says
//! "Part of #<n>".

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::prhost::{self, FakeHost, Record};
use taskboardd::{board, fields};

fn new_board() -> (tempfile::TempDir, Arc<App>, Arc<FakeHost>) {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let host = FakeHost::new("github", Record::default());
    prhost::install(&app, host.clone());
    (dir, app, host)
}

fn post(app: &App, path: &str, body: Value) -> Value {
    api::dispatch(app, "POST", path, &Query::new(), &body).unwrap()
}

fn goal(app: &App, tldr: &str) -> (i64, i64, i64) {
    let g = post(app, "/goals", json!({"name": "Auto-cancel builds", "project": "webapp", "tldr": tldr}))["id"].as_i64().unwrap();
    let t = |title: &str| post(app, "/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp", "goal_id": g}))["id"].as_i64().unwrap();
    (g, t("CI host"), t("Triggers"))
}

fn ship(app: &App, t: i64, pr: i64, failed: bool) {
    app.db.update("tasks", &json!(t), fields!["pr_host" => "github", "pr_repo" => "acme/webapp", "pr_num" => pr, "pr_state" => "MERGED"]).unwrap();
    board::update_task(app, t, fields!["status" => "done", "failed" => failed as i64, "finished_at" => "2026-12-04T19:50:00Z"]).unwrap();
}

fn closes(host: &FakeHost) -> Vec<String> {
    host.calls().into_iter().filter(|c| c.starts_with("close issue")).collect()
}

#[test]
fn the_last_task_to_finish_closes_the_goals_issue() {
    let (_d, app, host) = new_board();
    let (g, a, b) = goal(&app, "Cancel a PR's builds once it no longer needs them. GitHub issue #1271.");
    ship(&app, a, 1272, false);
    assert!(closes(&host).is_empty(), "the goal isn't finished yet");
    ship(&app, b, 1273, false);
    assert_eq!(closes(&host), vec!["close issue acme/webapp#1271: Done: Auto-cancel builds finished with #1272, #1273 merged.".to_string()]);
    let notes = board::goal_notes(&app, g).unwrap();
    assert!(notes.iter().any(|n| n.get("text").and_then(|v| v.as_str()).is_some_and(|t| t.contains("Closed GitHub issue acme/webapp#1271"))), "{notes:?}");
}

#[test]
fn a_goal_with_a_failed_task_or_no_issue_closes_nothing() {
    let (_d, app, host) = new_board();
    let (_, a, b) = goal(&app, "See https://github.com/acme/webapp/issues/40");
    ship(&app, a, 41, false);
    ship(&app, b, 42, true);
    let (_, c, d) = goal(&app, "No issue here, only PR #12.");
    ship(&app, c, 43, false);
    ship(&app, d, 44, false);
    assert!(closes(&host).is_empty(), "{:?}", host.calls());
}

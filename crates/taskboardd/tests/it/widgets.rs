//! Widgets: the owner's commands the board runs on a schedule, each result kept so the Today page
//! can show the value, its last 30 days, a goal line and the latest error.

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::p;
use taskboardd::util::{advance_clock, iso, now_ts, reset_clock};
use taskboardd::widgets;

fn board() -> (tempfile::TempDir, std::sync::Arc<App>) {
    let dir = tempfile::tempdir().unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    (dir, app)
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

fn add(app: &App, id: &str, run: &str, extra: Value) -> Value {
    let mut body = json!({"id": id, "run": run, "every": "15m"});
    for (k, v) in extra.as_object().unwrap() {
        body[k] = v.clone();
    }
    call(app, "POST", "/widgets", body)["widget"].clone()
}

fn run(app: &App, id: &str) -> Value {
    call(app, "POST", &format!("/widgets/{id}/run"), json!({}))
}

fn listed(app: &App, id: &str) -> Value {
    call(app, "GET", "/widgets", json!({}))["widgets"].as_array().unwrap().iter().find(|w| w["id"] == id).cloned().unwrap_or(Value::Null)
}

fn due(app: &App) -> Vec<String> {
    widgets::due(app).unwrap().into_iter().map(|w| w.def.id).collect()
}

#[test]
fn an_added_widget_is_written_to_widgets_toml_and_runs_on_its_interval() {
    let (_d, app) = board();
    // An id of its own: a widget running in another test isn't due here.
    let w = add(&app, "reviews", "echo '{\"value\": 4}'", json!({"title": "PRs I'm reviewing", "show": "line:30d", "goal": "under:5"}));
    assert_eq!((w["title"].as_str(), w["show"].as_str(), w["window_days"].as_i64()), (Some("PRs I'm reviewing"), Some("line"), Some(30)));
    assert!(w["value"].is_null() && w["error"].is_null(), "{w}");
    let text = std::fs::read_to_string(widgets::path(&app)).unwrap();
    assert!(text.contains("[[widget]]") && text.contains("id = \"reviews\"") && text.contains("direction = \"under\""), "{text}");
    assert_eq!(due(&app), vec!["reviews"], "never run, so it's due");

    let r = run(&app, "reviews");
    assert_eq!(r["run"], json!({"ok": true, "value": 4.0}));
    let w = &r["widget"];
    assert_eq!(w["value"], 4.0);
    assert_eq!(w["goal"], json!({"value": 5.0, "direction": "under", "met": true}));
    assert_eq!(w["days"].as_array().unwrap().len(), 30);
    assert_eq!(w["days"].as_array().unwrap().last().unwrap()["value"], 4.0);
    assert!(due(&app).is_empty(), "it just ran");

    advance_clock(16.0 * 60.0);
    assert_eq!(due(&app), vec!["reviews"], "15 minutes on, it's due again");
    reset_clock();
}

#[test]
fn a_failing_run_keeps_the_last_good_value_beside_its_error() {
    let (_d, app) = board();
    let file = widgets::path(&app).with_file_name("n");
    std::fs::write(&file, "7").unwrap();
    let cmd = format!("n=$(cat '{0}'); [ \"$n\" = fail ] && {{ echo 'gh: not logged in' >&2; exit 3; }}; echo \"{{\\\"value\\\": $n}}\"", file.display());
    add(&app, "prs", &cmd, json!({"goal": {"value": 5, "direction": "under"}}));
    assert_eq!(run(&app, "prs")["run"]["value"], 7.0);
    std::fs::write(&file, "fail").unwrap();
    let r = run(&app, "prs");
    assert_eq!(r["run"]["ok"], false);
    assert_eq!(r["run"]["error"], "exited 3: gh: not logged in");
    let w = listed(&app, "prs");
    assert_eq!(w["value"], 7.0, "the last good value stays: {w}");
    assert!(w["at"].is_string() && w["error_at"].is_string(), "{w}");
    assert_eq!(w["error"], "exited 3: gh: not logged in");
    assert_eq!(w["goal"]["met"], false);
    let today = w["days"].as_array().unwrap().last().unwrap().clone();
    assert_eq!((today["runs"].as_i64(), today["errors"].as_i64(), today["value"].as_f64()), (Some(2), Some(1), Some(7.0)));

    std::fs::write(&file, "3").unwrap();
    run(&app, "prs");
    let w = listed(&app, "prs");
    assert!(w["error"].is_null(), "a good run clears the error: {w}");
    assert_eq!((w["value"].as_f64(), w["goal"]["met"].as_bool()), (Some(3.0), Some(true)));
}

#[test]
fn bad_output_and_a_slow_command_are_errors() {
    let (_d, app) = board();
    add(&app, "words", "echo hello", json!({}));
    assert!(run(&app, "words")["run"]["error"].as_str().unwrap().contains("didn't print JSON"));
    add(&app, "slow", "sleep 5; echo 1", json!({"timeout": "1s"}));
    let started = std::time::Instant::now();
    assert_eq!(run(&app, "slow")["run"]["error"], "it ran past its 1s timeout");
    assert!(started.elapsed().as_secs() < 4);
    assert!(listed(&app, "slow")["value"].is_null());
}

#[test]
fn a_list_counts_its_items_and_each_day_keeps_its_last_list() {
    let (_d, app) = board();
    let items = r#"[{"title": "Fix login", "url": "https://github.com/o/r/pull/1", "sub": "o/r"}, {"title": "Docs"}]"#;
    add(&app, "prs", &format!("echo '{items}'"), json!({"show": "list"}));
    run(&app, "prs");
    run(&app, "prs");
    let w = listed(&app, "prs");
    assert_eq!(w["value"], 2.0);
    assert_eq!(w["items"][0], json!({"title": "Fix login", "url": "https://github.com/o/r/pull/1", "sub": "o/r"}));
    assert_eq!(w["items"][1], json!({"title": "Docs"}));
    assert_eq!(app.db.count("SELECT COUNT(*) FROM widget_samples WHERE payload IS NOT NULL", p![]).unwrap(), 1, "only the day's last run keeps its list");
    assert_eq!(app.db.count("SELECT COUNT(*) FROM widget_samples", p![]).unwrap(), 2);
}

#[test]
fn a_series_sums_unless_it_says_its_value() {
    let (_d, app) = board();
    add(&app, "repos", r#"echo '{"series": [{"label": "web", "value": 2}, {"label": "api", "value": 5}]}'"#, json!({"show": "bars"}));
    run(&app, "repos");
    let w = listed(&app, "repos");
    assert_eq!(w["value"], 7.0);
    assert_eq!(w["series"][1], json!({"label": "api", "value": 5.0}));
    add(&app, "last", r#"echo '{"value": 5, "series": [{"label": "Mon", "value": 2}, {"label": "Tue", "value": 5}]}'"#, json!({"show": "bars"}));
    assert_eq!(run(&app, "last")["run"]["value"], 5.0);
}

#[test]
fn widgets_are_added_once_replaced_on_request_and_removed_with_their_history() {
    let (_d, app) = board();
    add(&app, "prs", "echo 1", json!({}));
    let again = try_call(&app, "POST", "/widgets", &Query::new(), json!({"id": "prs", "run": "echo 2"}));
    assert_eq!(again.unwrap_err().0, 409);
    let bad = try_call(&app, "POST", "/widgets", &Query::new(), json!({"id": "x", "run": "echo 2", "every": "5s"}));
    assert!(bad.unwrap_err().1.contains("once a minute"));
    add(&app, "prs", "echo 2", json!({"replace": true}));
    assert_eq!(run(&app, "prs")["run"]["value"], 2.0);

    let r = call(&app, "POST", "/widgets/prs/remove", json!({}));
    assert_eq!(r["runs"], 1);
    assert!(listed(&app, "prs").is_null());
    assert_eq!(app.db.count("SELECT COUNT(*) FROM widget_samples", p![]).unwrap(), 0);
    assert_eq!(try_call(&app, "POST", "/widgets/prs/run", &Query::new(), json!({})).unwrap_err().0, 404);
}

#[test]
fn a_hand_edited_file_shows_what_doesnt_run() {
    let (_d, app) = board();
    std::fs::write(
        widgets::path(&app),
        "run_when_runner_off = true\n\n[[widget]]\nid = \"ok\"\nevery = \"1h\"\nrun = \"echo 1\"\n\n[[widget]]\nid = \"fast\"\nevery = \"1s\"\nrun = \"echo 1\"\n",
    )
    .unwrap();
    let v = call(&app, "GET", "/widgets", json!({}));
    assert_eq!(v["widgets"].as_array().unwrap().len(), 1);
    assert_eq!(v["invalid"][0]["id"], "fast");
    assert_eq!(v["scheduled"], true, "the runner is off, but the file asks");
    assert_eq!(due(&app), vec!["ok"]);

    std::fs::write(widgets::path(&app), "[[widget]]\nid = \n").unwrap();
    let v = call(&app, "GET", "/widgets", json!({}));
    assert!(v["file_error"].as_str().unwrap().contains("isn't valid"), "{v}");
    assert_eq!(v["scheduled"], false, "a test board's runner is off");
    assert_eq!(try_call(&app, "POST", "/widgets", &Query::new(), json!({"id": "x", "run": "echo 1"})).unwrap_err().0, 409, "adding doesn't overwrite a broken file");
}

#[test]
fn the_state_poll_carries_a_stamp_that_moves_when_a_widget_runs() {
    let (_d, app) = board();
    add(&app, "prs", "echo 1", json!({}));
    let before = call(&app, "GET", "/state", json!({}))["widgets"].clone();
    run(&app, "prs");
    let after = call(&app, "GET", "/state", json!({}))["widgets"].clone();
    assert!(before.is_string() && before != after, "{before} {after}");

    let v = call(&app, "GET", "/widgets", json!({}));
    let stamp = v["stamp"].as_str().unwrap().to_string();
    let same = try_call(&app, "GET", "/widgets", &q(&[("since", &stamp)]), json!({})).unwrap();
    assert_eq!(same["unchanged"], true);
}

#[test]
fn a_date_range_reads_runs_by_day_and_old_runs_go_with_the_history_settings() {
    let (_d, app) = board();
    add(&app, "prs", "echo 1", json!({"show": "line:7d"}));
    let now = now_ts();
    for (days_ago, value, error) in [(400.0, Some(9.0), None), (3.0, Some(2.0), None), (3.0, None, Some("exited 1")), (1.0, Some(4.0), None)] {
        let at = iso(now - days_ago * 86400.0);
        app.db.insert("widget_samples", vec![("widget", json!("prs")), ("at", json!(at)), ("value", json!(value)), ("error", json!(error))]).unwrap();
    }
    let w = call(&app, "GET", "/widgets/prs", json!({}))["widget"].clone();
    let days = w["days"].as_array().unwrap();
    assert_eq!(days.len(), 7);
    let values: Vec<Value> = days.iter().map(|d| d["value"].clone()).collect();
    assert_eq!(values[3], 2.0, "{values:?}");
    assert_eq!(values[5], 4.0, "{values:?}");
    assert_eq!(days[3]["errors"], 1);
    assert_eq!(w["samples"].as_array().unwrap().len(), 3);

    let wide = try_call(&app, "GET", "/widgets/prs", &q(&[("from", "2020-01-01")]), json!({}));
    assert_eq!(wide.unwrap_err().0, 400);

    taskboardd::days::cleanup(&app).unwrap();
    assert_eq!(app.db.count("SELECT COUNT(*) FROM widget_samples", p![]).unwrap(), 3, "the 400-day-old run went");
    widgets::prune(&app, now + 86400.0).unwrap();
    let kept = app.db.q("SELECT value FROM widget_samples", p![]).unwrap();
    assert_eq!(kept.len(), 1, "the last good run stays");
    assert_eq!(kept[0]["value"], 4.0);
}

#[test]
fn a_past_day_reads_that_days_value_and_the_list_its_last_run_kept() {
    let (_d, app) = board();
    add(&app, "prs", "echo '[]'", json!({"show": "list"}));
    let now = now_ts();
    let list = |titles: &[&str]| json!(json!({"items": titles.iter().map(|t| json!({"title": t})).collect::<Vec<_>>()}).to_string());
    for (days_ago, value, payload, error) in [(2.0, Some(2.0), list(&["Old one", "Old two"]), None), (0.0, Some(1.0), list(&["New"]), None), (0.0, None, Value::Null, Some("exited 1"))] {
        let at = iso(now - days_ago * 86400.0);
        app.db.insert("widget_samples", vec![("widget", json!("prs")), ("at", json!(at)), ("value", json!(value)), ("payload", payload), ("error", json!(error))]).unwrap();
    }
    let day = (taskboardd::days::today() - chrono::Duration::days(2)).format("%Y-%m-%d").to_string();
    let w = try_call(&app, "GET", "/widgets/prs", &q(&[("to", &day)]), json!({})).unwrap()["widget"].clone();
    assert_eq!(w["value"], 2.0, "{w}");
    assert_eq!(w["items"][1]["title"], "Old two");
    assert!(w["error"].is_null(), "today's failure is after that day: {w}");
    assert_eq!(w["days"].as_array().unwrap().last().unwrap()["date"], day.as_str());

    let today = listed(&app, "prs");
    assert_eq!((today["value"].as_f64(), today["items"][0]["title"].as_str()), (Some(1.0), Some("New")));
    assert_eq!(today["error"], "exited 1");
}

//! `tb start G5 --past-limit`: today's pass past the daily usage limit, for chosen goals and tasks.

use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::RowExt;
use taskboardd::{board, midna, reports, runner};

struct Board {
    app: Arc<App>,
    _dir: tempfile::TempDir,
}

fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let cfg = Config::for_tests(dir.path());
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    midna::sync(&app, &[json!({"id": "s1", "name": "Planner", "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "idle"}})], &[]).unwrap();
    Board { app, _dir: dir }
}

fn app_q() -> Query {
    [(api::FROM.to_string(), "app".to_string())].into_iter().collect()
}

impl Board {
    fn get(&self, path: &str) -> Value {
        api::dispatch(&self.app, "GET", path, &Query::new(), &json!({})).unwrap_or_else(|e| panic!("GET {path}: {}", e.message))
    }
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &app_q(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    /// A goal with one planned task; the task's id.
    fn goal(&self, name: &str) -> (i64, i64) {
        let g = self.post("/goals", json!({"name": name, "project": "webapp"}))["id"].as_i64().unwrap();
        let r = reports::handle(&self.app, json!({"event": "tb.propose", "session": "s1", "goal": format!("G{g}"), "tasks": ["One::do it::est=1h"]}), false).unwrap();
        (g, r["created"][0].as_str().unwrap()[1..].parse().unwrap())
    }
    fn status(&self, id: i64) -> String {
        board::get_task(&self.app, id).unwrap().st("status")
    }
    /// Today's share of the week used up, the weekly cap not reached.
    fn reach_the_daily_limit(&self) {
        let now = taskboardd::util::now_ts();
        let resets = taskboardd::util::iso(now + 3.0 * 86400.0);
        let weekly = |pct: i64, at: f64| json!({"seven_day": {"used_percentage": pct, "resets_at": resets}, "observed_at": taskboardd::util::iso(at)});
        self.app.shared.lock().midna_usage = Some(weekly(30, now - 60.0));
        self.post("usage/daily", json!({"base": "even"}));
        self.app.shared.lock().midna_usage = Some(weekly(95, now));
        assert_eq!(taskboardd::usage::state(&self.app)["daily"]["limited"], true);
    }
}

#[test]
fn a_passed_goal_starts_past_the_daily_limit_while_the_rest_waits() {
    let b = new_board();
    let (passed, t1) = b.goal("Ship the fix");
    let (plain, t2) = b.goal("Tidy the docs");
    b.reach_the_daily_limit();

    let run = b.post(&format!("goals/G{plain}/run"), json!({}));
    let hint = run["limit_hint"].as_str().unwrap_or_default();
    assert!(hint.contains(&format!("tb start G{plain} --past-limit")), "{run}");
    let run = b.post(&format!("goals/G{passed}/run"), json!({"past_limit": true}));
    assert!(run["limit_hint"].is_null(), "{run}");
    assert_eq!(run["past_limit"], true);
    assert_eq!(b.get(&format!("goals/G{plain}"))["past_limit"], false);

    assert_eq!(runner::start_queued(&b.app).unwrap(), vec![t1], "only the passed goal's task starts");
    assert_eq!(b.status(t2), "queued");
    let card = b.get(&format!("tasks/T{t2}"));
    assert!(card["waiting"].as_str().unwrap_or_default().starts_with("Waits for today's usage limit"), "{card}");

    b.post(&format!("goals/G{passed}/run"), json!({"past_limit": "off"}));
    assert_eq!(b.get(&format!("goals/G{passed}"))["past_limit"], false, "dropped");
}

#[test]
fn a_task_holds_its_own_pass_without_its_goals() {
    let b = new_board();
    let (g, t) = b.goal("Tidy the docs");
    b.reach_the_daily_limit();
    b.post(&format!("goals/G{g}/run"), json!({}));
    assert!(runner::start_queued(&b.app).unwrap().is_empty());
    let card = b.get(&format!("tasks/T{t}"));
    assert_eq!(card["past_limit"], false);
    assert!(card["waiting"].as_str().unwrap_or_default().starts_with("Waits for today's usage limit"), "{card}");

    b.app.db.tx(|| taskboardd::usage_daily::set_pass(&b.app, "tasks", t, true)).unwrap();
    let card = b.get(&format!("tasks/T{t}"));
    assert_eq!(card["past_limit"], true, "{card}");
    assert!(!card["waiting"].as_str().unwrap_or_default().contains("usage limit"), "{card}");
    assert_eq!(b.get(&format!("goals/G{g}"))["past_limit"], false, "the goal has no pass of its own");
    assert_eq!(runner::start_queued(&b.app).unwrap(), vec![t]);
}

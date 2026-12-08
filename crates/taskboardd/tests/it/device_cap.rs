//! The opt-in cap on booted devices (#1302): off by default, and with one set, a task that would boot
//! a device past it waits in the device queue, on every path that lends one. Booted state is what
//! simctl and adb say, written by `devboot::note` (the probe's last step); the tests give it directly.

use std::collections::HashSet;
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::devboot::{self, Seen};
use taskboardd::util::{advance_clock, reset_clock, RowExt};
use taskboardd::{board, p, runner, waitsfor};

struct Board {
    app: Arc<App>,
    _dir: tempfile::TempDir,
}

fn board_with(cfg: impl FnOnce(&mut Config)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let mut c = Config::for_tests(dir.path());
    cfg(&mut c);
    let app = App::for_tests(c);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    Board { app, _dir: dir }
}

fn new_board() -> Board {
    board_with(|_| {})
}

impl Board {
    fn get(&self, path: &str) -> Value {
        api::dispatch(&self.app, "GET", path, &Query::new(), &json!({})).unwrap_or_else(|e| panic!("GET {path}: {}", e.message))
    }
    fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    fn task(&self, title: &str, devices: &str) -> i64 {
        self.post("/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp", "devices": devices}))["id"].as_i64().unwrap()
    }
    fn sim(&self, name: &str) {
        self.post("devices", json!({"name": name, "tags": "ios", "kind": "ios", "target": format!("udid-{name}")}));
    }
    fn emu(&self, name: &str, port: u16) {
        self.post("devices", json!({"name": name, "tags": "android", "kind": "android", "target": format!("emulator-{port}")}));
    }
    fn started(&self) -> Vec<i64> {
        self.app.db.q("SELECT DISTINCT task_id FROM jobs WHERE kind = 'agent' AND purpose = 'start' ORDER BY task_id", p![]).unwrap().iter().map(|j| j.i0("task_id")).collect()
    }
    fn lent(&self, t: i64) -> Value {
        self.get(&format!("tasks/T{t}"))["devices"]["lent"].clone()
    }
    fn why(&self, t: i64) -> Option<String> {
        self.get("devices")["waiting"].as_array().unwrap().iter().find(|w| w["ref"] == format!("T{t}")).map(|w| w["why"].as_str().unwrap().to_string())
    }
    /// simctl says these simulators are booted (and adb these emulators); the rest are shut down.
    fn booted(&self, sims: &[&str], emus: &[u16]) {
        let seen = Seen {
            ios: Some(sims.iter().map(|n| format!("udid-{n}")).collect::<HashSet<_>>()),
            android: Some(emus.iter().map(|p| format!("emulator-{p}")).collect::<HashSet<_>>()),
        };
        self.app.db.tx(|| devboot::note(&self.app, &seen)).unwrap();
    }
    fn state(&self, name: &str) -> Value {
        self.get(&format!("devices/{name}"))["booted"].clone()
    }
}

#[test]
fn with_no_cap_set_nothing_waits() {
    let b = new_board();
    b.sim("sim-a");
    b.sim("sim-b");
    b.emu("emu-a", 5554);
    b.booted(&["sim-a"], &[5554]);
    let t1 = b.task("One", "ios");
    let t2 = b.task("Two", "ios");
    let t3 = b.task("Three", "android");
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1, t2, t3], "no cap: every task with a free device starts");
    assert_eq!(b.get("devices")["max_booted"], json!([]));
    assert!(b.get("devices")["waiting"].as_array().unwrap().is_empty());
}

#[test]
fn a_task_that_would_boot_past_the_cap_waits_for_a_device() {
    let b = board_with(|c| {
        c.devices.max_booted.insert("ios simulator".into(), 1);
    });
    b.sim("sim-a");
    b.sim("sim-b");
    b.booted(&[], &[]);
    let t1 = b.task("One", "ios");
    let t2 = b.task("Two", "ios");
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1], "sim-a is booting for T1, so T2 waits");
    let why = b.why(t2).unwrap();
    assert!(why.starts_with("Waits for a device (1 iOS simulator is booted, and [devices] max_booted allows 1)"), "{why}");
    let w = waitsfor::waiting_line(&b.app, &board::get_task(&b.app, t2).unwrap()).unwrap();
    assert!(w.to_string().contains("Waits for a device"), "the card says so too: {w}");

    // It boots, then its task is parked and the sim stopped: still lent to T1, but not counted.
    advance_clock(5.0);
    b.booted(&["sim-a"], &[]);
    assert_eq!(b.state("sim-a"), "booted");
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1], "booted, it counts");
    advance_clock(5.0);
    b.booted(&[], &[]);
    let pool = b.get("devices");
    let a = pool["devices"].as_array().unwrap().iter().find(|d| d["name"] == "sim-a").unwrap().clone();
    assert_eq!((a["held_by"]["ref"].clone(), a["booted"].clone()), (json!(format!("T{t1}")), json!("shut down")), "lent, shut down");
    assert_eq!(pool["max_booted"], json!([{"key": "ios simulator", "max": 1, "booted": 0}]));
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1, t2], "a lent device that's shut down doesn't count");
    assert_eq!(b.lent(t2), json!(["sim-b"]));
    assert_eq!(b.lent(t1), json!(["sim-a"]), "and stays lent");
    reset_clock();
}

#[test]
fn a_device_lent_but_never_booted_stops_counting_after_a_while() {
    let b = board_with(|c| {
        c.devices.max_booted.insert("ios".into(), 1);
    });
    b.sim("sim-a");
    b.sim("sim-b");
    b.booted(&[], &[]);
    let t1 = b.task("One", "ios");
    let t2 = b.task("Two", "ios");
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1]);
    advance_clock(devboot::BOOTING_SECS + 1.0);
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1, t2]);
    reset_clock();
}

#[test]
fn a_booted_free_device_is_lent_first_and_boots_nothing_new() {
    let b = board_with(|c| {
        c.devices.max_booted.insert("ios".into(), 1);
    });
    b.sim("sim-a");
    b.sim("sim-b");
    // Left running by someone: it counts, so the cap is full, but lending it boots nothing.
    b.booted(&["sim-b"], &[]);
    let t1 = b.task("One", "ios");
    let t2 = b.task("Two", "ios");
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1]);
    assert_eq!(b.lent(t1), json!(["sim-b"]), "the booted one, not sim-a");
    assert!(b.why(t2).unwrap().starts_with("Waits for a device"));
}

#[test]
fn caps_count_per_kind_and_by_tag() {
    let b = board_with(|c| {
        c.devices.max_booted.insert("android emulator".into(), 1);
    });
    b.sim("sim-a");
    b.emu("emu-a", 5554);
    b.emu("emu-b", 5556);
    b.booted(&["sim-a"], &[5554]);
    let ios = b.task("Sim", "ios");
    let droid = b.task("Emu", "android");
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![ios, droid], "emu-a is booted and free: lent without passing the cap");
    assert_eq!(b.lent(droid), json!(["emu-a"]));
    let more = b.task("Another emu", "android");
    runner::start_queued(&b.app).unwrap();
    assert!(!b.started().contains(&more));
    assert!(b.why(more).unwrap().contains("1 Android emulator is booted"), "{:?}", b.why(more));

    // A tag caps too, over every device that carries it.
    b.post("devices/max-booted", json!({"max_booted": "android emulator=off, ios=1"}));
    b.post("devices/emu-b", json!({"tags": "android, slow"}));
    b.post("devices/max-booted", json!({"max_booted": "slow=1"}));
    runner::start_queued(&b.app).unwrap();
    assert!(b.started().contains(&more), "android's cap is off; emu-b is the only slow one");
}

#[test]
fn every_lending_path_keeps_the_cap() {
    let b = board_with(|c| {
        c.devices.max_booted.insert("ios".into(), 1);
    });
    b.sim("sim-a");
    b.sim("sim-b");
    b.booted(&[], &[]);
    let t1 = b.task("One", "ios");
    let plain = b.task("No device", "none");
    runner::start_queued(&b.app).unwrap();
    assert_eq!(b.started(), vec![t1, plain]);

    // tb task set --device on a running task: not lent past the cap.
    b.post(&format!("tasks/T{plain}"), json!({"devices": "ios"}));
    assert_eq!(b.lent(plain), json!([]), "sim-a is booting for T1");
    assert!(b.why(plain).unwrap().starts_with("Waits for a device"));

    // A start by hand (and a lend after a failed start) lends only within the cap.
    let t3 = b.task("Three", "ios");
    assert!(taskboardd::devices::lend(&b.app, &board::get_task(&b.app, t3).unwrap()).unwrap().is_empty());

    // A goal's reserved device is lent within the cap too.
    let g = b.post("/goals", json!({"name": "Sims", "project": "webapp", "run_in_order": false, "max_terminals": 4}))["id"].as_i64().unwrap();
    b.post(&format!("goals/G{g}/devices"), json!({"device": "sim-b", "reserved": true}));
    let gt = b.post("/tasks", json!({"title": "In goal", "detail": "Do it.", "project": "webapp", "goal_id": g, "devices": "ios"}))["id"].as_i64().unwrap();
    let mut q = Query::new();
    q.insert(api::FROM.into(), "app".into());
    api::dispatch(&b.app, "POST", &format!("goals/G{g}/run"), &q, &json!({})).unwrap();
    runner::start_queued(&b.app).unwrap();
    assert!(!b.started().contains(&gt));

    // Room for one more: the goal's task gets its reserved sim.
    b.post("devices/max-booted", json!({"max_booted": "ios=2"}));
    runner::start_queued(&b.app).unwrap();
    assert!(b.started().contains(&gt));
    assert_eq!(b.lent(gt), json!(["sim-b"]));

    // A running task's top-up (top_up) is lent within the cap too.
    b.sim("sim-c");
    b.app.db.tx(|| taskboardd::devices::top_up(&b.app).map(|_| ())).unwrap();
    assert_eq!(b.lent(plain), json!([]), "sim-a and sim-b fill ios=2");
    b.post("devices/max-booted", json!({"max_booted": "ios=3"}));
    b.app.db.tx(|| taskboardd::devices::top_up(&b.app).map(|_| ())).unwrap();
    assert_eq!(b.lent(plain), json!(["sim-c"]));

    // And the board's own boots ask the same question first.
    assert!(devboot::boot_blocker(&b.app, "sim-a").unwrap().is_none(), "lent to T1, booting it is what's asked");
    b.post("devices/max-booted", json!({"max_booted": "ios=1"}));
    assert!(devboot::boot_blocker(&b.app, "sim-b").unwrap().is_some(), "sim-a and sim-c count");
}

#[test]
fn max_booted_is_set_on_the_board_over_config_and_cleared_with_off() {
    let b = board_with(|c| {
        c.devices.max_booted.insert("android emulator".into(), 1);
    });
    assert_eq!(b.get("devices")["max_booted"], json!([{"key": "android emulator", "max": 1, "booted": 0}]));
    let v = b.post("devices/max-booted", json!({"max_booted": "ios=2"}));
    assert_eq!(v["max_booted"], json!([{"key": "android emulator", "max": 1, "booted": 0}, {"key": "ios", "max": 2, "booted": 0}]));
    let v = b.post("devices/max-booted", json!({"max_booted": "off"}));
    assert_eq!(v["max_booted"], json!([]), "off clears config.toml's too");
    let v = b.post("devices/max-booted", json!({"max_booted": "config"}));
    assert_eq!(v["max_booted"], json!([{"key": "android emulator", "max": 1, "booted": 0}]));
    let e = api::dispatch(&b.app, "POST", "devices/max-booted", &Query::new(), &json!({"max_booted": "ios"})).unwrap_err();
    assert!(e.message.contains("ios=2"), "{}", e.message);
}

#[test]
fn devices_show_booted_or_shut_down_cap_or_not() {
    let b = new_board();
    b.sim("sim-a");
    b.emu("emu-a", 5554);
    b.post("devices", json!({"name": "pixel-7", "tags": "android", "kind": "android_phone"}));
    assert_eq!(b.state("sim-a"), Value::Null, "not read yet");
    b.booted(&["sim-a"], &[]);
    assert_eq!((b.state("sim-a"), b.state("emu-a"), b.state("pixel-7")), (json!("booted"), json!("shut down"), Value::Null));
    // adb couldn't be asked: what it last said stays.
    let seen = Seen { ios: Some(HashSet::new()), android: None };
    b.app.db.tx(|| devboot::note(&b.app, &seen)).unwrap();
    assert_eq!((b.state("sim-a"), b.state("emu-a")), (json!("shut down"), json!("shut down")));
}

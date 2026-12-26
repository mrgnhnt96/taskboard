//! `tb device request` (#1302): a task asks for a new simulator or emulator, the ask waits in Needs
//! you, and on the owner's approval the board makes it (fake simctl and avdmanager), checks it, adds
//! it to the pool and lends it to the task. Turned down, the task is told. Only the owner answers.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::devadapter::Tools;
use taskboardd::device_doctor::Env;
use taskboardd::devfocus::WindowTools;
use taskboardd::util::RowExt;
use taskboardd::{devrequest, dispatch, p, runner};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
    tools: Tools,
}

fn exe(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    taskboardd::proc::make_runnable(path).unwrap();
}

const RUNTIMES: &str = r#"{"runtimes": [
  {"identifier": "com.apple.CoreSimulator.SimRuntime.iOS-18-2", "name": "iOS 18.2", "platform": "iOS", "isAvailable": true},
  {"identifier": "com.apple.CoreSimulator.SimRuntime.iOS-17-5", "name": "iOS 17.5", "platform": "iOS", "isAvailable": true}]}"#;

const TYPES: &str = r#"{"devicetypes": [
  {"identifier": "com.apple.CoreSimulator.SimDeviceType.iPhone-15", "name": "iPhone 15"},
  {"identifier": "com.apple.CoreSimulator.SimDeviceType.iPhone-16", "name": "iPhone 16"},
  {"identifier": "com.apple.CoreSimulator.SimDeviceType.iPad-Air", "name": "iPad Air"}]}"#;

fn host_abi() -> &'static str {
    if std::env::consts::ARCH == "aarch64" { "arm64-v8a" } else { "x86_64" }
}

/// A fake Mac in `dir`: Xcode whose `simctl create` makes a simulator (UDID from `next-udid`, else
/// NEW-UDID-1; `list devices` shows the UDID in `listed` when there is one, to fail its check), and an
/// Android SDK with system images for android-34 and android-35 whose avdmanager writes the AVD's
/// .ini. Every tool logs its arguments to `<tool>.log`.
fn fake(dir: &Path) -> Tools {
    let d = taskboardd::proc::sh_path(dir);
    let dev = dir.join("Xcode.app/Contents/Developer");
    std::fs::create_dir_all(dev.join("Applications/Simulator.app")).unwrap();
    std::fs::write(dir.join("runtimes.json"), RUNTIMES).unwrap();
    std::fs::write(dir.join("types.json"), TYPES).unwrap();
    exe(
        &dir.join("bin/xcrun"),
        &format!(
            r#"echo "$*" >> {d}/xcrun.log
case "$*" in
  'simctl help') exit 0 ;;
  'simctl list runtimes --json') cat {d}/runtimes.json ;;
  'simctl list devicetypes --json') cat {d}/types.json ;;
  'simctl list devices --json') cat {d}/devices.json 2>/dev/null || echo '{{"devices": {{}}}}' ;;
  'simctl create '*) u=$(cat {d}/next-udid 2>/dev/null || echo NEW-UDID-1); l=$(cat {d}/listed 2>/dev/null || echo $u)
    printf '{{"devices": {{"%s": [{{"udid": "%s", "name": "%s", "isAvailable": true, "state": "Shutdown"}}]}}}}' "$5" "$l" "$3" > {d}/devices.json
    echo "$u" ;;
  'simctl delete '*) exit 0 ;;
  *) exit 1 ;;
esac"#
        ),
    );
    exe(&dir.join("bin/xcode-select"), &format!("echo {}", taskboardd::proc::sh_path(&dev)));
    exe(&dir.join("bin/open"), &format!(r#"echo "$*" >> {d}/open.log"#));
    let sdk = dir.join("sdk");
    exe(&sdk.join("emulator/emulator"), &format!(r#"echo "$*" >> {d}/emulator.log"#));
    exe(&sdk.join("platform-tools/adb"), &format!(r#"echo "$*" >> {d}/adb.log"#));
    let avds = dir.join("home/.android/avd");
    std::fs::create_dir_all(&avds).unwrap();
    exe(
        &sdk.join("cmdline-tools/latest/bin/avdmanager"),
        &format!(
            r#"echo "$*" >> {d}/avdmanager.log
read answer; echo "$answer" > {d}/avdmanager.answer
[ "$1 $2" = 'create avd' ] && touch {avds}/"$4".ini
exit 0"#,
            avds = taskboardd::proc::sh_path(&avds)
        ),
    );
    for (api, tag) in [("34", "google_apis"), ("35", "google_apis"), ("35", "google_apis_playstore")] {
        std::fs::create_dir_all(sdk.join(format!("system-images/android-{api}/{tag}/{}", host_abi()))).unwrap();
    }
    Tools {
        env: Env {
            xcrun: dir.join("bin/xcrun"),
            xcode_select: dir.join("bin/xcode-select"),
            vars: HashMap::from([("ANDROID_HOME".to_string(), sdk.display().to_string())]),
            home: Some(dir.join("home")),
            bundle_bin: None,
            path_dirs: vec![],
            timeout: 10.0,
        },
        open: dir.join("bin/open"),
        windows: WindowTools::under(&dir.join("bin")),
        boot_timeout: 10.0,
        poll: Duration::from_millis(50),
        logs: dir.join("logs"),
    }
}

fn new_board() -> Board {
    board_with(|_| {})
}

fn board_with(set: impl FnOnce(&mut Config)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let mut cfg = Config::for_tests(dir.path());
    set(&mut cfg);
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let tools = fake(&dir.path().join("mac"));
    Board { app, dir, tools }
}

impl Board {
    fn call(&self, method: &str, path: &str, body: Value) -> Result<Value, (u16, String)> {
        api::dispatch(&self.app, method, path, &Query::new(), &body).map_err(|e| (e.status, e.message))
    }
    fn post(&self, path: &str, body: Value) -> Value {
        self.call("POST", path, body).unwrap_or_else(|e| panic!("POST {path}: {e:?}"))
    }
    fn get(&self, path: &str) -> Value {
        self.call("GET", path, json!({})).unwrap_or_else(|e| panic!("GET {path}: {e:?}"))
    }
    /// A running task.
    fn task(&self, title: &str) -> i64 {
        let t = self.post("/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
        runner::start_queued(&self.app).unwrap();
        t
    }
    fn approve(&self, n: &str, body: Value) -> Result<Value, (u16, String)> {
        devrequest::approve_with(&self.app, &self.tools, n, &body).map_err(|e| (e.status, e.message))
    }
    fn log(&self, tool: &str) -> String {
        std::fs::read_to_string(self.mac().join(format!("{tool}.log"))).unwrap_or_default()
    }
    fn mac(&self) -> PathBuf {
        self.dir.path().join("mac")
    }
    fn alert(&self, key: &str) -> Option<Value> {
        dispatch::alerts(&self.app).into_iter().find(|a| a["key"] == key)
    }
    /// What the board told task `t` about its request.
    fn told(&self, t: i64) -> Vec<String> {
        self.app
            .db
            .q("SELECT args FROM jobs WHERE kind = 'deliver' AND purpose = ? AND task_id = ? ORDER BY id", p![devrequest::ANSWERED, t])
            .unwrap()
            .iter()
            .map(|j| serde_json::from_str::<Value>(&j.st("args")).unwrap()["text"].as_str().unwrap_or("").to_string())
            .collect()
    }
    fn requests(&self) -> Vec<Value> {
        self.get("devices/requests")["requests"].as_array().cloned().unwrap_or_default()
    }
}

#[test]
fn an_approved_request_makes_a_simulator_and_lends_it_to_the_task() {
    let b = new_board();
    let t = b.task("Share sheet");
    let r = b.post("devices/requests", json!({"kind": "ios", "model": "iPhone 16", "why": "Check the share sheet", "task": format!("T{t}")}));
    assert_eq!(r["request"], "R1");
    assert_eq!(r["what"], "a new iOS simulator (iPhone 16)");

    // The ask waits in Needs you with Approve and Turn down, each a tb command for the owner.
    let a = b.alert("device-ask:1").expect("the ask is in Needs you");
    assert_eq!(a["title"], format!("T{t} asks for a new iOS simulator (iPhone 16)"));
    assert_eq!(a["detail"], "Check the share sheet");
    let commands: Vec<&str> = a["actions"].as_array().unwrap().iter().map(|x| x["command"].as_str().unwrap()).collect();
    assert_eq!(commands, vec!["tb device approve R1", "tb device reject R1"]);
    assert_eq!(b.requests().len(), 1);
    assert!(b.log("xcrun").is_empty(), "nothing is made before the owner says yes");

    // One open ask per task and kind.
    let again = b.call("POST", "devices/requests", json!({"kind": "ios", "task": format!("T{t}")})).unwrap_err();
    assert_eq!(again.0, 409, "{again:?}");
    assert!(again.1.contains("already asked for a new iOS simulator (iPhone 16) (R1)"), "{again:?}");

    let out = b.approve("R1", json!({})).unwrap();
    assert_eq!((out["device"].clone(), out["target"].clone(), out["lent"].clone()), (json!("iphone-16"), json!("NEW-UDID-1"), json!(true)), "{out}");
    assert!(
        b.log("xcrun").contains("simctl create iphone-16 com.apple.CoreSimulator.SimDeviceType.iPhone-16 com.apple.CoreSimulator.SimRuntime.iOS-18-2"),
        "the newest runtime by default: {}",
        b.log("xcrun")
    );
    let d = b.get("devices/iphone-16");
    assert_eq!((d["kind"].clone(), d["target"].clone()), (json!("ios"), json!("NEW-UDID-1")), "{d}");
    assert_eq!(d["tags"], json!(["ios", "iphone-16"]), "{d}");
    assert!(d["start_cmd"].is_null(), "the built-in adapter boots it: {d}");
    assert_eq!(taskboardd::devices::lent(&b.app, t).unwrap(), vec!["iphone-16".to_string()]);
    assert!(!b.log("xcrun").contains("simctl boot"), "it's made shut down; the task boots it with tb device start");

    // The ask is answered: gone from Needs you and the list, and the task is told how to boot it.
    assert!(b.alert("device-ask:1").is_none());
    assert!(b.requests().is_empty());
    let told = b.told(t);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].contains("the board made iphone-16 (iPhone 16, iOS 18.2) and lent it to") && told[0].contains("tb device start iphone-16"), "{told:?}");

    // A second simulator of the same model gets the next free name.
    b.post("devices/requests", json!({"kind": "ios", "model": "iphone 16", "runtime": "17", "task": format!("T{t}")}));
    std::fs::write(b.mac().join("next-udid"), "NEW-UDID-2").unwrap();
    let out = b.approve("R2", json!({})).unwrap();
    assert_eq!((out["device"].clone(), out["runtime"].clone()), (json!("iphone-16-2"), json!("iOS 17.5")), "{out}");
}

#[test]
fn only_the_owner_answers_a_request() {
    let b = new_board();
    let t = b.task("Share sheet");
    b.app.db.x("UPDATE tasks SET session_id = 'sess-t' WHERE id = ?", p![t]).unwrap();

    // From the task's own terminal: the task is the caller's.
    let r = b.post("devices/requests", json!({"kind": "android", "by_session": "sess-t"}));
    assert_eq!(r["task"], format!("T{t}"));
    for verb in ["approve", "reject"] {
        let e = b.call("POST", &format!("devices/requests/R1/{verb}"), json!({"by_session": "sess-t"})).unwrap_err();
        assert_eq!(e.0, 403, "{verb}: {e:?}");
    }
    assert_eq!(b.approve("R1", json!({"by_session": "sess-t"})).unwrap_err().0, 403);
    assert_eq!(b.requests().len(), 1, "still open");

    // The owner turns it down: the task hears it and how to borrow one instead.
    let out = b.post("devices/requests/R1/reject", json!({}));
    assert_eq!(out["rejected"], true);
    assert!(b.requests().is_empty() && b.alert("device-ask:1").is_none());
    let told = b.told(t);
    assert!(told[0].contains("turned down your device request R1 for a new Android emulator") && told[0].contains("--device tag:<tag>"), "{told:?}");
    assert!(b.log("avdmanager").is_empty(), "nothing made");
    assert_eq!(b.call("POST", "devices/requests/R1/approve", json!({})).unwrap_err().0, 404, "answered already");

    // Without a task, or with no kind, there's nothing to ask.
    assert_eq!(b.call("POST", "devices/requests", json!({"kind": "ios"})).unwrap_err().0, 400);
    assert_eq!(b.call("POST", "devices/requests", json!({"kind": "tv", "task": format!("T{t}")})).unwrap_err().0, 400);
}

#[test]
fn an_approved_android_request_makes_an_avd_from_the_best_system_image() {
    let b = new_board();
    let t = b.task("Auto");
    b.post("devices/requests", json!({"kind": "android", "model": "Pixel 9", "runtime": "35", "task": format!("T{t}")}));
    let out = b.approve("R1", json!({})).unwrap();
    assert_eq!((out["device"].clone(), out["target"].clone()), (json!("pixel-9"), json!("pixel-9")), "{out}");
    assert_eq!(out["runtime"], "Android 35 (google_apis_playstore)");
    assert_eq!(
        b.log("avdmanager").trim(),
        format!("create avd -n pixel-9 -k system-images;android-35;google_apis_playstore;{} -d pixel_9", host_abi())
    );
    assert_eq!(std::fs::read_to_string(b.mac().join("avdmanager.answer")).unwrap().trim(), "no", "no custom hardware profile");
    let d = b.get("devices/pixel-9");
    assert_eq!((d["kind"].clone(), d["tags"].clone()), (json!("android"), json!(["android", "pixel-9"])), "{d}");
    assert_eq!(taskboardd::devices::lent(&b.app, t).unwrap(), vec!["pixel-9".to_string()]);

    // No model: named for its Android version.
    let u = b.task("Other");
    b.post("devices/requests", json!({"kind": "android", "runtime": "34", "task": format!("T{u}")}));
    assert_eq!(b.approve("R2", json!({})).unwrap()["device"], "android-34");
}

#[test]
fn a_request_the_board_cant_make_stays_open() {
    let b = new_board();
    let t = b.task("Share sheet");

    // A model Xcode doesn't have: nothing made.
    b.post("devices/requests", json!({"kind": "ios", "model": "iPhone 99", "task": format!("T{t}")}));
    let e = b.approve("R1", json!({})).unwrap_err();
    assert_eq!(e.0, 409);
    assert!(e.1.contains("no device type called “iPhone 99”") && e.1.contains("iPhone 15, iPhone 16"), "{e:?}");
    assert!(!b.log("xcrun").contains("simctl create"));
    b.post("devices/requests/R1/reject", json!({}));

    // Made, but its check fails: deleted again, no device row, ask still open.
    b.post("devices/requests", json!({"kind": "ios", "task": format!("T{t}")}));
    std::fs::write(b.mac().join("listed"), "SOMETHING-ELSE").unwrap();
    let e = b.approve("R2", json!({})).unwrap_err();
    assert_eq!(e.0, 409);
    assert!(e.1.contains("its check failed") && e.1.contains("The ask stays open"), "{e:?}");
    assert!(b.log("xcrun").contains("simctl delete NEW-UDID-1"), "{}", b.log("xcrun"));
    assert!(b.call("GET", "devices/iphone-16", json!({})).is_err(), "no device row left");
    assert!(b.app.db.q1("SELECT id FROM devices", p![]).unwrap().is_none());
    assert_eq!(b.requests().len(), 1);
    assert!(b.alert("device-ask:2").is_some());
}

/// The board on Linux: a simulator already in the pool (a board's data moved from a Mac) isn't shown
/// or lent, and none can be added or asked for. Android emulators work as on a Mac.
#[test]
fn off_a_mac_simulators_are_hidden_and_refused() {
    let b = board_with(|c| c.devices.apple = false);
    let add = |name: &str, kind: &str| b.call("POST", "devices", json!({"name": name, "kind": kind, "tags": [kind]}));
    add("pixel-9", "android").unwrap();
    add("iphone-16", "android").unwrap();
    b.app.db.x("UPDATE devices SET kind = 'ios', tags = '[\"ios\"]' WHERE name = 'iphone-16'", p![]).unwrap();

    let names: Vec<Value> = b.get("devices")["devices"].as_array().unwrap().iter().map(|d| d["name"].clone()).collect();
    assert_eq!(names, vec![json!("pixel-9")]);
    assert_eq!(b.call("GET", "devices/iphone-16", json!({})).unwrap_err().0, 404);

    let t = b.task("Share sheet");
    for e in [
        add("iphone-17", "ios").unwrap_err(),
        b.call("POST", "devices/requests", json!({"kind": "ios", "task": format!("T{t}")})).unwrap_err(),
    ] {
        assert_eq!(e, (400, "An iOS simulator only runs on a Mac, and this board is on Linux.".into()));
    }
    assert!(b.requests().is_empty());

    let handoff = b.get(&format!("tasks/T{t}/handoff")).to_string();
    assert!(handoff.contains("device request --kind android") && !handoff.contains("simctl") && !handoff.contains("simulator"), "{handoff}");

    b.post("devices/requests", json!({"kind": "android", "model": "Pixel 9", "task": format!("T{t}")}));
    assert_eq!(b.approve("R1", json!({})).unwrap()["lent"], true);
    assert!(b.log("xcrun").is_empty(), "nothing of Xcode's is run");
}

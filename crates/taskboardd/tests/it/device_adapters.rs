//! The board boots devices itself (#1302): the iOS simulator and Android emulator adapters, run
//! against fake simctl, emulator and adb; the doctor and the cap checked before every built-in boot;
//! phones and devices with their own commands unchanged; and the handoff's start and stop lines.

use std::collections::HashMap;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::devadapter::{self, Tools};
use taskboardd::device_doctor::Env;
use taskboardd::devfocus::{self, WindowTools};
use taskboardd::{handoff, runner};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
    tools: Tools,
}

pub(crate) fn exe(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

const RUNTIMES: &str = r#"{"runtimes": [{"identifier": "com.apple.CoreSimulator.SimRuntime.iOS-17-5", "name": "iOS 17.5", "platform": "iOS", "isAvailable": true}]}"#;

/// A fake Mac in `dir`: Xcode whose simctl boots one simulator (AAAA-1111, booted while `booted`
/// exists), `open`, a Simulator app (running while `sim-app` exists, showing the simulator's window
/// while `window` does; a `wedged` one draws no windows and ignores a quit until it's killed), and an
/// Android SDK whose emulator runs while `emu-running` holds its port, with
/// an AVD called Pixel_7. Every tool logs its arguments to `<tool>.log`.
pub(crate) fn fake(dir: &Path) -> Tools {
    let d = dir.display();
    let dev = dir.join("Xcode.app/Contents/Developer");
    std::fs::create_dir_all(dev.join("Applications/Simulator.app")).unwrap();
    std::fs::write(dir.join("runtimes.json"), RUNTIMES).unwrap();
    exe(
        &dir.join("bin/xcrun"),
        &format!(
            r#"echo "$*" >> {d}/xcrun.log
case "$*" in
  'simctl help') exit 0 ;;
  'simctl list runtimes --json') cat {d}/runtimes.json ;;
  'simctl list devices --json') st=Shutdown; [ -f {d}/booted ] && st=Booted
    printf '{{"devices": {{"com.apple.CoreSimulator.SimRuntime.iOS-17-5": [{{"udid": "AAAA-1111", "name": "iPhone 15", "isAvailable": true, "state": "%s"}}]}}}}' $st ;;
  'simctl boot AAAA-1111') touch {d}/booted ;;
  'simctl bootstatus AAAA-1111') [ -f {d}/booted ] ;;
  'simctl shutdown AAAA-1111') rm -f {d}/booted ;;
  *) exit 1 ;;
esac"#
        ),
    );
    exe(&dir.join("bin/xcode-select"), &format!("echo {}", dev.display()));
    exe(&dir.join("bin/open"), &format!(r#"echo "$*" >> {d}/open.log; touch {d}/sim-app; [ -f {d}/wedged ] || touch {d}/window"#));
    exe(
        &dir.join("bin/osascript"),
        &format!(
            r#"case "$2" in
  *'to quit'*) echo quit >> {d}/osascript.log; [ -f {d}/wedged ] || rm -f {d}/sim-app {d}/window ;;
  *AXRaise*) echo raise >> {d}/osascript.log; [ -f {d}/sim-app ] && [ -f {d}/window ] && grep -q 'iPhone 15 – ' <<EOF && echo ok && exit 0
$2
EOF
    echo none ;;
  *) echo look >> {d}/osascript.log; [ -f {d}/sim-app ] && [ -f {d}/window ] && echo ok && exit 0; echo none ;;
esac"#
        ),
    );
    exe(&dir.join("bin/pgrep"), &format!(r#"[ "$*" = "-x Simulator" ] && [ -f {d}/sim-app ]"#));
    exe(&dir.join("bin/pkill"), &format!(r#"echo "$*" >> {d}/pkill.log; rm -f {d}/sim-app {d}/window {d}/wedged"#));
    let sdk = dir.join("sdk");
    exe(&sdk.join("emulator/emulator"), &format!(r#"echo "$*" >> {d}/emulator.log; echo "$4" > {d}/emu-running; while [ -f {d}/emu-running ]; do sleep 0.05; done"#));
    exe(
        &sdk.join("platform-tools/adb"),
        &format!(
            r#"echo "$*" >> {d}/adb.log
case "$*" in
  devices) echo "List of devices attached"; [ -f {d}/emu-running ] && printf 'emulator-%s\tdevice\n' "$(cat {d}/emu-running)" ;;
  *'emu avd name') echo Pixel_7; echo OK ;;
  *wait-for-device) while [ ! -f {d}/emu-running ]; do sleep 0.05; done ;;
  *'getprop sys.boot_completed') echo 1 ;;
  *'emu kill') rm -f {d}/emu-running ;;
esac"#
        ),
    );
    exe(&sdk.join("cmdline-tools/latest/bin/avdmanager"), "exit 0");
    let avds = dir.join("home/.android/avd");
    std::fs::create_dir_all(&avds).unwrap();
    std::fs::write(avds.join("Pixel_7.ini"), "").unwrap();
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

fn board_with(cfg: impl FnOnce(&mut Config)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let mut c = Config::for_tests(dir.path());
    cfg(&mut c);
    let app = App::for_tests(c);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let tools = fake(&dir.path().join("mac"));
    Board { app, dir, tools }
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
    fn power(&self, body: Value) -> Result<Value, (u16, String)> {
        devadapter::power_with(&self.app, &self.tools, &body).map_err(|e| (e.status, e.message))
    }
    fn log(&self, tool: &str) -> String {
        std::fs::read_to_string(self.mac().join(format!("{tool}.log"))).unwrap_or_default()
    }
    fn mac(&self) -> PathBuf {
        self.dir.path().join("mac")
    }
    fn state(&self, name: &str) -> Value {
        self.get(&format!("devices/{name}"))["booted"].clone()
    }
    fn sim(&self) {
        self.post("devices", json!({"name": "sim-a", "tags": "ios", "kind": "ios", "target": "AAAA-1111"}));
    }
}

#[test]
fn the_board_boots_and_stops_a_lent_simulator() {
    let b = new_board();
    b.sim();
    let t = b.task("Sim", "ios");
    runner::start_queued(&b.app).unwrap();

    let v = b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!((v["device"].clone(), v["adapter"].clone(), v["udid"].clone()), (json!("sim-a"), json!("ios-simulator"), json!("AAAA-1111")), "no name: the task's lent device");
    let xcrun = b.log("xcrun");
    assert!(xcrun.contains("simctl boot AAAA-1111\n") && xcrun.contains("simctl bootstatus AAAA-1111\n"), "{xcrun}");
    assert!(xcrun.find("simctl help").unwrap() < xcrun.find("simctl boot ").unwrap(), "the doctor checks first: {xcrun}");
    assert_eq!(b.log("open"), "-a Simulator --args -CurrentDeviceUDID AAAA-1111\n");
    assert_eq!(b.state("sim-a"), "booted", "written at once, before the next probe");

    let s = b.power(json!({"action": "status", "task": format!("T{t}")})).unwrap();
    assert_eq!((s["booted"].clone(), s["adapter"].clone(), s["lent_to"].clone()), (json!("booted"), json!("ios-simulator"), json!(format!("T{t}"))));
    assert_eq!((s["slim"].clone(), s["features"].clone()), (json!(false), json!([])));

    b.power(json!({"action": "stop", "task": format!("T{t}")})).unwrap();
    assert!(b.log("xcrun").contains("simctl shutdown AAAA-1111\n"));
    assert_eq!(b.state("sim-a"), "shut down");

    let r = b.power(json!({"action": "restart", "name": "sim-a", "task": format!("T{t}")})).unwrap();
    assert_eq!(r["action"], "restart");
    assert_eq!(b.state("sim-a"), "booted");
    assert!(b.mac().join("booted").exists());
}

#[test]
fn a_start_relaunches_a_simulator_app_that_draws_no_windows() {
    let b = new_board();
    b.sim();
    let t = b.task("Sim", "ios");
    runner::start_queued(&b.app).unwrap();
    // Simulator has been open since login, drawing nothing, and ignores a quit (#1360).
    std::fs::write(b.mac().join("sim-app"), "").unwrap();
    std::fs::write(b.mac().join("wedged"), "").unwrap();

    let v = b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!(v["relaunched_simulator"], true, "{v}");
    assert!(b.log("osascript").contains("quit\n"), "asked to quit first: {}", b.log("osascript"));
    assert_eq!(b.log("pkill"), "-TERM -x Simulator\n", "a TERM was enough, so no KILL");
    assert_eq!(b.log("open").lines().count(), 3, "opened by the boot, again, then after the relaunch: {}", b.log("open"));
    assert!(b.mac().join("window").exists(), "the window is up");
    assert_eq!(b.state("sim-a"), "booted");
}

#[test]
fn a_start_leaves_a_simulator_app_that_shows_the_window_alone() {
    let b = new_board();
    b.sim();
    let t = b.task("Sim", "ios");
    runner::start_queued(&b.app).unwrap();

    let v = b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!(v["relaunched_simulator"], false, "{v}");
    assert_eq!(b.log("osascript"), "look\n", "one look, and nothing raised by a start");
    assert_eq!(b.log("pkill"), "");
}

#[test]
fn focus_relaunches_simulator_for_a_booted_simulator_with_no_window() {
    let b = new_board();
    for f in ["booted", "sim-app", "wedged"] {
        std::fs::write(b.mac().join(f), "").unwrap();
    }
    let mac = b.tools.mac();
    assert_eq!(devfocus::ios_window(&mac, "sim-a", "AAAA-1111", true), Ok(devfocus::Shown::Relaunched));
    assert_eq!(b.log("pkill"), "-TERM -x Simulator\n");
    assert!(b.log("osascript").ends_with("quit\nraise\n"), "raised once it's back: {}", b.log("osascript"));

    // Now it's there: raised, with nothing else run.
    std::fs::remove_file(b.mac().join("osascript.log")).unwrap();
    assert_eq!(devfocus::focus_with(&mac, "sim-a", "ios", "AAAA-1111"), Ok(()));
    assert_eq!(b.log("osascript"), "raise\n");
    assert_eq!(b.log("pkill").lines().count(), 1);
}

#[test]
fn focus_never_relaunches_simulator_for_a_simulator_that_isn_t_booted() {
    let b = new_board();
    for f in ["sim-app", "wedged"] {
        std::fs::write(b.mac().join(f), "").unwrap();
    }
    let e = devfocus::ios_window(&b.tools.mac(), "sim-a", "AAAA-1111", true).unwrap_err();
    assert_eq!(e, "sim-a isn't booted, and Simulator didn't boot it. tb device start sim-a boots it.");
    assert_eq!(b.log("pkill"), "", "other simulators' windows stay");
    assert!(!b.log("osascript").contains("quit"));
}

#[test]
fn the_board_boots_and_stops_an_emulator() {
    let b = new_board();
    b.post("devices", json!({"name": "emu-a", "tags": "android", "kind": "android", "target": "Pixel_7"}));
    let v = b.power(json!({"action": "start", "name": "emu-a"})).unwrap();
    assert_eq!((v["serial"].clone(), v["avd"].clone(), v["adapter"].clone()), (json!("emulator-5554"), json!("Pixel_7"), json!("android-emulator")));
    assert_eq!(b.log("emulator"), "-avd Pixel_7 -port 5554 -no-boot-anim\n");
    let adb = b.log("adb");
    assert!(adb.contains("-s emulator-5554 wait-for-device\n") && adb.contains("-s emulator-5554 shell getprop sys.boot_completed\n"), "{adb}");
    assert_eq!(b.state("emu-a"), "booted");

    // Starting it again finds it running: no second emulator.
    b.power(json!({"action": "start", "name": "emu-a"})).unwrap();
    assert_eq!(b.log("emulator").lines().count(), 1);

    let s = b.power(json!({"action": "status", "name": "emu-a"})).unwrap();
    assert_eq!((s["booted"].clone(), s["lent_to"].clone()), (json!("booted"), Value::Null));

    b.power(json!({"action": "stop", "name": "emu-a"})).unwrap();
    assert!(b.log("adb").contains("-s emulator-5554 emu kill\n"));
    assert!(!b.mac().join("emu-running").exists());
    assert_eq!(b.state("emu-a"), "shut down");
}

#[test]
fn a_boot_the_doctor_fails_is_refused_before_anything_runs() {
    let b = new_board();
    b.sim();
    std::fs::write(b.mac().join("runtimes.json"), r#"{"runtimes": []}"#).unwrap();
    let (code, msg) = b.power(json!({"action": "start", "name": "sim-a"})).unwrap_err();
    assert_eq!(code, 409);
    assert!(msg.starts_with("Can't boot sim-a: An iOS runtime is missing"), "{msg}");
    assert!(!b.log("xcrun").contains("simctl boot "), "nothing booted");
    assert!(b.state("sim-a").is_null());
    let alerts = taskboardd::dispatch::alerts(&b.app);
    assert!(alerts.iter().any(|a| a["key"] == "device-doctor:ios-runtime"), "{alerts:?}");
}

#[test]
fn a_boot_past_the_cap_is_refused() {
    let b = board_with(|c| {
        c.devices.max_booted.insert("android".into(), 1);
    });
    b.post("devices", json!({"name": "emu-a", "tags": "android", "kind": "android", "target": "Pixel_7"}));
    b.post("devices", json!({"name": "emu-b", "tags": "android", "kind": "android", "target": "Other"}));
    b.app.db.x("UPDATE devices SET booted = 1 WHERE name = 'emu-b'", taskboardd::p![]).unwrap();
    let (code, msg) = b.power(json!({"action": "start", "name": "emu-a"})).unwrap_err();
    assert_eq!(code, 409);
    assert_eq!(msg, "Can't boot emu-a now: 1 Android emulator is booted, and [devices] max_booted allows 1. It boots once another stops (tb device stop).");
    assert_eq!(b.log("emulator"), "");
}

#[test]
fn a_task_starts_only_its_own_devices() {
    let b = new_board();
    b.sim();
    b.post("devices", json!({"name": "emu-a", "tags": "android", "kind": "android", "target": "Pixel_7"}));
    let t = b.task("Sim", "ios");
    runner::start_queued(&b.app).unwrap();
    let (code, msg) = b.power(json!({"action": "start", "name": "emu-a", "task": format!("T{t}")})).unwrap_err();
    assert_eq!(code, 409);
    assert!(msg.starts_with(&format!("emu-a isn't lent to T{t}")), "{msg}");
    assert!(b.power(json!({"action": "status", "name": "emu-a", "task": format!("T{t}")})).is_ok(), "status works for any device");

    let none = b.task("None", "none");
    let (_, msg) = b.power(json!({"action": "start", "task": format!("T{none}")})).unwrap_err();
    assert!(msg.contains("has no device lent to it") && msg.contains("--device tag:<tag>"), "{msg}");
    let (code, msg) = b.power(json!({"action": "start"})).unwrap_err();
    assert_eq!((code, msg.starts_with("Name the device")), (400, true), "{msg}");
}

#[test]
fn a_device_with_its_own_commands_keeps_them() {
    let b = new_board();
    let out = b.dir.path().join("phone.txt");
    b.post(
        "devices",
        json!({"name": "pixel", "tags": "phone", "kind": "android_phone",
               "start_cmd": format!("echo up {{device}} {{task}} > {}", out.display()), "stop_cmd": format!("echo down >> {}", out.display())}),
    );
    // A simulator the owner gave a start command keeps using it.
    b.post("devices", json!({"name": "sim-own", "tags": "ios-own", "kind": "ios", "target": "AAAA-1111", "start_cmd": "xcrun simctl boot {target}"}));
    assert_eq!(b.get("devices/sim-own")["adapter"], "custom");
    assert_eq!(b.get("devices/sim-own")["builtin_kind"], true);
    assert_eq!(b.get("devices/pixel")["adapter"], "custom");

    let t = b.task("Phone", "phone");
    runner::start_queued(&b.app).unwrap();
    let h = handoff::build(&b.app, t).unwrap();
    assert!(h.contains(&format!("Start it: echo up pixel T{t} > {}", out.display())), "the handoff still gives its own command: {h}");
    assert!(h.contains(&format!("Stop it when you're done: echo down >> {}", out.display())), "{h}");

    let v = b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!(v["adapter"], "custom");
    b.power(json!({"action": "stop", "task": format!("T{t}")})).unwrap();
    assert_eq!(std::fs::read_to_string(&out).unwrap(), format!("up pixel T{t}\ndown\n"));
    assert!(b.state("pixel").is_null(), "a phone's booted state stays unknown");
    assert_eq!(b.log("xcrun"), "", "no doctor for a device with its own commands");

    let failing = b.post("devices", json!({"name": "rig", "start_cmd": "echo broken >&2; exit 3"}));
    assert_eq!(failing["adapter"], "custom");
    let (code, msg) = b.power(json!({"action": "start", "name": "rig"})).unwrap_err();
    assert_eq!((code, msg.contains("rig's start command failed") && msg.contains("broken")), (409, true), "{msg}");
}

#[test]
fn the_handoff_says_tb_device_start_for_a_device_the_board_boots() {
    let b = new_board();
    b.sim();
    let t = b.task("Sim", "ios");
    runner::start_queued(&b.app).unwrap();
    let h = handoff::build(&b.app, t).unwrap();
    assert!(h.contains("Start it: tb device start\nDone with it: tb device stop"), "{h}");
    assert!(!h.contains("simctl"), "no raw commands: {h}");

    // Two lent devices: each line names its device.
    b.post("devices", json!({"name": "emu-a", "tags": "android", "kind": "android", "target": "Pixel_7"}));
    let two = b.task("Two", "ios-x, android");
    b.post("devices/emu-a", json!({"tags": "android,ios-x"}));
    b.post("devices", json!({"name": "emu-b", "tags": "android", "kind": "android", "target": "Pixel_7"}));
    runner::start_queued(&b.app).unwrap();
    let h = handoff::build(&b.app, two).unwrap();
    assert!(h.contains("emu-a:\n  Start it: tb device start emu-a\n  Done with it: tb device stop emu-a"), "{h}");
    assert!(h.contains("emu-b:\n  Start it: tb device start emu-b"), "{h}");

    // Clearing a simulator's own start command hands it to the board.
    b.post("devices", json!({"name": "sim-own", "kind": "ios", "target": "BBBB", "start_cmd": "boot-it"}));
    assert_eq!(b.get("devices/sim-own")["adapter"], "custom");
    assert_eq!(b.post("devices/sim-own", json!({"start_cmd": "none"}))["adapter"], "ios-simulator");
}

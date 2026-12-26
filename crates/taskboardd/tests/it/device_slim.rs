//! Slim mode (#1302): the board boots simulators through simslim and emulators through avdslim,
//! with what they keep set globally (config.toml, then the board's setting), per project (the repo's
//! .taskboard.toml, then the board's) and per device; run against fake simslim and avdslim.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::devadapter::{self, Tools};
use taskboardd::devslim::KindLists;
use taskboardd::util::RowExt;
use taskboardd::{devfeatures, devices, handoff, p, runner};

use super::device_adapters::{exe, fake};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
    tools: Tools,
}

/// The adapters' fake Mac, plus simslim and avdslim on PATH. simslim copies the profile it's given
/// to `profile.json`; its `on` refuses without --no-reboot while `old-runtime` exists (iOS before
/// 18.5), and `on` without --preserve-boot-state boots the simulator, as the real one reboots it.
/// avdslim's `start` runs the emulator on port 5560.
fn board_with(cfg: impl FnOnce(&mut Config)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let mut c = Config::for_tests(dir.path());
    cfg(&mut c);
    let app = App::for_tests(c);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let mac = dir.path().join("mac");
    let mut tools = fake(&mac);
    let d = taskboardd::proc::sh_path(&mac);
    exe(
        &mac.join("path/simslim"),
        &format!(
            r#"[ "$1" = --version ] && {{ echo 'simslim 0.15.0'; exit 0; }}
echo "$*" >> {d}/simslim.log
prev=; for a; do [ "$prev" = --profile ] && cp "$a" {d}/profile.json; prev=$a; done
case "$*" in
  on*--no-reboot*) exit 0 ;;
  on*) [ -f {d}/old-runtime ] && {{ echo 'error: this runtime does not keep overrides; use --no-reboot' >&2; exit 1; }}
    case "$*" in *--preserve-boot-state*) ;; *) touch {d}/booted ;; esac ;;
  off*) touch {d}/booted ;;
esac"#
        ),
    );
    exe(
        &mac.join("path/avdslim"),
        &format!(
            r#"[ "$1" = --version ] && {{ echo 'avdslim 1.3.0'; exit 0; }}
echo "$*" >> {d}/avdslim.log
case "$1" in start) echo 5560 > {d}/emu-running ;; esac"#
        ),
    );
    tools.env.path_dirs = vec![mac.join("path")];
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
    fn power(&self, body: Value) -> Result<Value, (u16, String)> {
        devadapter::power_with(&self.app, &self.tools, &body).map_err(|e| (e.status, e.message))
    }
    fn start(&self, name: &str) -> Value {
        self.power(json!({"action": "start", "name": name})).unwrap_or_else(|e| panic!("start {name}: {e:?}"))
    }
    fn mac(&self) -> PathBuf {
        self.dir.path().join("mac")
    }
    fn log(&self, tool: &str) -> String {
        std::fs::read_to_string(self.mac().join(format!("{tool}.log"))).unwrap_or_default()
    }
    fn clear_logs(&self) {
        for t in ["simslim", "avdslim", "xcrun", "emulator"] {
            let _ = std::fs::remove_file(self.mac().join(format!("{t}.log")));
        }
    }
    fn profile(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.mac().join("profile.json")).unwrap()).unwrap()
    }
    fn repo(&self) -> PathBuf {
        self.dir.path().join("webapp")
    }
    fn sim(&self) {
        self.post("devices", json!({"name": "sim-a", "tags": "ios", "kind": "ios", "target": "AAAA-1111"}));
    }
    fn emu(&self) {
        self.post("devices", json!({"name": "emu-a", "tags": "android", "kind": "android", "target": "Pixel_7"}));
    }
    fn slim_of(&self, name: &str) -> Value {
        self.get(&format!("devices/{name}"))["slim"].clone()
    }
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap();
}

#[test]
fn slim_is_off_by_default_and_boots_plain() {
    let b = board_with(|_| {});
    b.sim();
    let v = b.start("sim-a");
    assert_eq!(v["slim"], false);
    assert_eq!(b.log("simslim"), "", "no slim tool runs");
    assert_eq!(b.slim_of("sim-a")["on"], false);
    let o = b.get("devices");
    assert_eq!((o["slim"]["kinds"]["ios"]["on"].clone(), o["slim"]["kinds"]["ios"]["from"].clone()), (json!(false), json!("config")));
}

#[test]
fn a_slim_simulator_keeps_every_levels_features_and_the_narrowest_slim_wins() {
    let b = board_with(|c| {
        c.devices.slim.ios = true;
        c.devices.slim.keep = KindLists::Both(vec!["push".into()]);
    });
    write(&b.repo().join(".taskboard.toml"), "[devices]\nkeep = { ios = [\"icloud\"] }\nslim = { android = true }\n");
    b.sim();
    b.post("devices/sim-a", json!({"slim_keep": "Photos, ios:com.apple.healthd"}));
    let t = b.post("/tasks", json!({"title": "Sim", "detail": "Do it.", "project": "webapp", "devices": "ios"}))["id"].as_i64().unwrap();
    runner::start_queued(&b.app).unwrap();

    let v = b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!(v["slim"], true);
    let log = b.log("simslim");
    assert!(log.starts_with("on AAAA-1111 --preserve-boot-state --profile "), "slimmed before it boots: {log}");
    let xcrun = b.log("xcrun");
    assert!(xcrun.contains("simctl boot AAAA-1111\n"), "then booted: {xcrun}");
    let p = b.profile();
    assert_eq!(p["except"], json!(["icloud", "photos"]), "global, then project, then device");
    assert_eq!(p["keep"], json!(["com.apple.apsd", "com.apple.healthd"]));

    let s = b.power(json!({"action": "status", "task": format!("T{t}")})).unwrap();
    assert_eq!(s["features"], json!(["push", "icloud", "photos", "ios:com.apple.healthd"]));
    let d = b.slim_of("sim-a");
    assert_eq!((d["on"].clone(), d["from"].clone(), d["own"]["keep"].clone()), (json!(true), json!("config"), json!(["photos", "ios:com.apple.healthd"])));

    // The project says off for iOS on the board, over config.toml's on.
    b.post("devices/slim", json!({"kind": "ios", "slim": "off", "project": "webapp"}));
    assert_eq!((b.slim_of("sim-a")["on"].clone(), b.slim_of("sim-a")["from"].clone()), (json!(false), json!("project")));
    // The device says on, over the project.
    b.post("devices/sim-a", json!({"slim": "on"}));
    assert_eq!((b.slim_of("sim-a")["on"].clone(), b.slim_of("sim-a")["from"].clone()), (json!(true), json!("device")));
    // Back to its default: the project's off again; turning it off on the next boot runs `simslim off` once.
    b.post("devices/sim-a", json!({"slim": "default"}));
    b.power(json!({"action": "stop", "task": format!("T{t}")})).unwrap();
    b.clear_logs();
    b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!(b.log("simslim"), "off AAAA-1111\n");
    b.power(json!({"action": "stop", "task": format!("T{t}")})).unwrap();
    b.clear_logs();
    b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!(b.log("simslim"), "", "nothing left to undo");

    let o = b.get("devices")["slim"].clone();
    assert_eq!(o["projects"][0]["name"], "webapp");
    assert_eq!(o["projects"][0]["ios"], json!({"slim": false, "keep": ["icloud"]}), "the board's slim over the file's keep");
}

#[test]
fn a_runtime_that_keeps_no_overrides_is_slimmed_live_every_boot() {
    let b = board_with(|c| c.devices.slim.ios = true);
    std::fs::write(b.mac().join("old-runtime"), "").unwrap();
    b.sim();
    b.start("sim-a");
    let log = b.log("simslim");
    let lines: Vec<&str> = log.lines().collect();
    assert_eq!(lines.len(), 2, "{log}");
    assert!(lines[0].starts_with("on AAAA-1111 --preserve-boot-state --profile "));
    assert!(lines[1].starts_with("on AAAA-1111 --no-reboot --profile "), "live, after the boot: {log}");
    assert!(b.log("xcrun").find("simctl bootstatus").is_some());

    // A feature kept now, on the simulator still live-slim: turned back on, then slimmed again.
    b.post("devices/sim-a", json!({"slim_keep": ["ios:web", "push"]}));
    b.clear_logs();
    b.start("sim-a");
    let log = b.log("simslim");
    assert!(log.contains("enable AAAA-1111 web,com.apple.apsd\n"), "{log}");
    assert!(log.find("enable ").unwrap() < log.find("--no-reboot").unwrap());

    // Slim off: a live slim ends with its boot, but it's booted now, so `off` clears it.
    b.post("devices/slim", json!({"kind": "ios", "slim": "off"}));
    b.clear_logs();
    b.start("sim-a");
    assert_eq!(b.log("simslim"), "off AAAA-1111\n");
}

#[test]
fn a_slim_emulator_boots_through_avdslim_with_its_host_features() {
    let b = board_with(|c| c.devices.slim.android = true);
    b.post("devices/keep", json!({"kind": "android", "keep": "android-auto,bluetooth,camera"}));
    b.emu();
    let v = b.start("emu-a");
    assert_eq!((v["serial"].clone(), v["slim"].clone()), (json!("emulator-5560"), json!(true)));
    let keep = "--keep=com.google.android.projection.gearhead --keep=com.android.camera2 --keep=com.android.cameraextensions --keep=com.android.DeviceAsWebcam --skip=bluetooth";
    assert_eq!(
        b.log("avdslim"),
        format!("disable audio Pixel_7\nenable camera Pixel_7\ndisable dpad Pixel_7\ndisable bootanim Pixel_7\nstart Pixel_7 {keep}\n")
    );
    assert_eq!(b.log("emulator"), "", "avdslim starts the emulator");
    assert!(b.log("adb").contains("-s emulator-5560 shell getprop sys.boot_completed\n"));

    // With a golden snapshot, a changed kept set stops it, re-bakes, and boots it again; host
    // features didn't change, so they're left alone.
    std::fs::create_dir_all(b.mac().join("home/.android/avd/Pixel_7.avd/snapshots/avdslim_clean")).unwrap();
    b.post("devices/emu-a", json!({"slim_keep": "location"}));
    b.clear_logs();
    b.start("emu-a");
    assert_eq!(b.log("avdslim"), format!("bake Pixel_7 {keep},location\nstart Pixel_7 {keep},location\n"));
    assert!(b.log("adb").contains("-s emulator-5560 emu kill\n"), "stopped first");

    // The same set again on the running emulator: just `on`.
    b.clear_logs();
    b.start("emu-a");
    assert_eq!(b.log("avdslim"), format!("on emulator-5560 {keep},location\n"));

    // Slim off: audio back on (camera stays), a plain boot, then `avdslim off` once.
    b.post("devices/emu-a", json!({"slim": "off"}));
    b.clear_logs();
    let v = b.start("emu-a");
    assert_eq!(v["slim"], Value::Null);
    assert_eq!(b.log("avdslim"), "enable audio Pixel_7\noff emulator-5560\n");
    b.clear_logs();
    b.start("emu-a");
    assert_eq!(b.log("avdslim"), "");
}

#[test]
fn a_package_kept_after_a_slim_boot_is_restored() {
    let b = board_with(|c| c.devices.slim.android = true);
    b.emu();
    b.start("emu-a");
    b.post("devices/emu-a", json!({"slim_keep": "android:com.google.android.tts"}));
    b.clear_logs();
    b.start("emu-a");
    assert_eq!(b.log("avdslim"), "off emulator-5560\non emulator-5560 --keep=com.google.android.tts\n");
}

#[test]
fn unknown_feature_names_fail_loudly_with_the_list() {
    let b = board_with(|_| {});
    b.sim();
    b.emu();
    let (code, msg) = b.call("POST", "devices/keep", json!({"kind": "android", "keep": ["android-auto", "telepathy"]})).unwrap_err();
    assert_eq!(code, 400);
    assert!(msg.contains("“telepathy” isn't a feature") && msg.contains("android-auto") && msg.contains("android:<package>"), "{msg}");
    let (code, msg) = b.call("POST", "devices/sim-a", json!({"slim_keep": "bluetooth"})).unwrap_err();
    assert_eq!(code, 400);
    assert!(msg.contains("means nothing on an iOS simulator"), "{msg}");
    let (_, msg) = b.call("POST", "devices/slim", json!({"kind": "watch", "slim": "on"})).unwrap_err();
    assert!(msg.contains("ios, android or all"), "{msg}");
    let (code, _) = b.call("POST", "devices/slim", json!({"kind": "ios", "slim": "on", "project": "nope"})).unwrap_err();
    assert_eq!(code, 404);
    b.post("devices", json!({"name": "my-phone", "tags": "phone", "kind": "device"}));
    let (_, msg) = b.call("POST", "devices/my-phone", json!({"slim": "on"})).unwrap_err();
    assert!(msg.contains("has no slim mode"), "{msg}");

    // A name in a repo's file can't be checked when it's written: the slim boot it would shape is refused.
    write(&b.repo().join(".taskboard.toml"), "[devices]\nslim = true\nkeep = [\"telepathy\"]\n");
    let t = b.post("/tasks", json!({"title": "Emu", "detail": "Do it.", "project": "webapp", "devices": "android"}))["id"].as_i64().unwrap();
    runner::start_queued(&b.app).unwrap();
    let (code, msg) = b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap_err();
    assert_eq!(code, 409);
    assert!(msg.contains("“telepathy” isn't a feature") && msg.contains("the project"), "{msg}");
    assert_eq!(b.log("avdslim"), "", "nothing ran");
}

#[test]
fn the_board_setting_goes_back_to_config() {
    let b = board_with(|c| c.devices.slim.android = true);
    let o = b.post("devices/slim", json!({"kind": "all", "slim": "on"}));
    assert_eq!((o["slim"]["kinds"]["ios"]["on"].clone(), o["slim"]["kinds"]["ios"]["from"].clone()), (json!(true), json!("board")));
    let o = b.post("devices/keep", json!({"kind": "ios", "keep": ["push"]}));
    assert_eq!(o["slim"]["kinds"]["ios"]["keep"], json!(["push"]));
    b.post("devices/slim", json!({"kind": "all", "slim": "config"}));
    let o = b.post("devices/keep", json!({"kind": "ios", "keep": "config"}));
    assert_eq!(o["slim"]["kinds"]["ios"], json!({"on": false, "from": "config", "keep": []}));
    assert_eq!(o["slim"]["kinds"]["android"]["on"], true);
    assert_eq!(b.app.db.get_setting("device_slim").unwrap(), None, "nothing left on the board");
}

impl Board {
    fn task_on(&self, devices: &str, more: Value) -> i64 {
        let mut body = json!({"title": "Dev", "detail": "Do it.", "project": "webapp", "devices": devices});
        for (k, v) in more.as_object().unwrap() {
            body[k] = v.clone();
        }
        let t = self.post("/tasks", body)["id"].as_i64().unwrap();
        runner::start_queued(&self.app).unwrap();
        t
    }
    fn loan(&self, body: Value) -> Value {
        devfeatures::loan_with(&self.app, &self.tools, &body).unwrap_or_else(|e| panic!("loan {body}: {e:?}"))
    }
    fn notes(&self, t: i64) -> String {
        self.app.db.q("SELECT text FROM events WHERE task_id = ? ORDER BY id", p![t]).unwrap().iter().map(|r| r.st("text")).collect::<Vec<_>>().join("\n")
    }
}

#[test]
fn a_tasks_and_its_goals_features_reach_the_boot() {
    let b = board_with(|c| {
        c.devices.slim.ios = true;
        c.devices.slim.keep = KindLists::Both(vec!["push".into()]);
    });
    b.sim();
    let g = b.post("goals", json!({"name": "Photos", "project": "webapp"}))["id"].as_i64().unwrap();
    let v = b.post(&format!("goals/{g}/devices/features"), json!({"features": ["icloud"]}));
    assert_eq!(v["features"], json!(["icloud"]));
    let t = b.task_on("ios", json!({"goal_id": g, "features": "photos,push"}));
    assert!(b.notes(t).contains("Its devices keep photos, push"), "{}", b.notes(t));

    b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    assert_eq!(b.profile()["except"], json!(["icloud", "photos"]), "the goal's, then the task's, on top of the board's push");
    let s = b.power(json!({"action": "status", "task": format!("T{t}")})).unwrap();
    assert_eq!((s["features"].clone(), s["needed"].clone()), (json!(["push", "icloud", "photos"]), json!(["icloud", "photos", "push"])));

    let h = handoff::build(&b.app, t).unwrap();
    assert!(h.contains("It boots slim, with only these features on: push, icloud, photos."), "{h}");
    assert!(h.contains("tb device enable <feature>[,…]") && h.contains("never run simslim yourself"), "{h}");

    // none clears the task's own; the goal's stay.
    b.post(&format!("/tasks/{t}"), json!({"features": "none"}));
    let s = b.power(json!({"action": "status", "task": format!("T{t}")})).unwrap();
    assert_eq!(s["needed"], json!(["icloud"]));
    let (code, msg) = b.call("POST", &format!("/tasks/{t}"), json!({"features": "telepathy"})).unwrap_err();
    assert!(code == 400 && msg.contains("“telepathy” isn't a feature"), "{msg}");
}

#[test]
fn a_tasks_features_reach_an_emulators_boot() {
    let b = board_with(|c| c.devices.slim.android = true);
    b.emu();
    let t = b.task_on("android", json!({"features": ["android-auto"]}));
    b.power(json!({"action": "start", "task": format!("T{t}")})).unwrap();
    let log = b.log("avdslim");
    assert!(log.contains("start Pixel_7 --keep=com.google.android.projection.gearhead\n"), "{log}");
}

#[test]
fn a_feature_on_for_one_loan_goes_back_off_when_the_loan_ends() {
    let b = board_with(|c| c.devices.slim.ios = true);
    b.sim();
    let t = b.task_on("ios", json!({}));
    let task = format!("T{t}");
    b.power(json!({"action": "start", "task": task})).unwrap();
    assert_eq!(b.profile()["except"], json!([]));

    // Booted: simslim turns it on in place, no reboot.
    b.clear_logs();
    let v = b.loan(json!({"action": "enable", "features": "photos", "task": task}));
    assert_eq!((v["changed"].clone(), v["rebooted"].clone(), v["loan"].clone()), (json!(true), json!(false), json!(["photos"])));
    assert_eq!(v["said"], "Turned photos on for this loan on sim-a, without a reboot.");
    assert_eq!(b.log("simslim"), "enable AAAA-1111 photos\n");
    let s = b.power(json!({"action": "status", "task": task})).unwrap();
    assert_eq!((s["features"].clone(), s["loan"].clone()), (json!(["photos"]), json!(["photos"])));
    let v = b.loan(json!({"action": "enable", "features": "photos", "task": task}));
    assert_eq!(v["said"], "sim-a keeps photos already.");

    // Unknown names, devices not lent, and tasks without a loan are refused.
    let e = devfeatures::loan_with(&b.app, &b.tools, &json!({"action": "enable", "features": "android-auto", "task": task})).unwrap_err();
    assert!(e.message.contains("means nothing on an iOS simulator"), "{}", e.message);
    b.emu();
    let e = devfeatures::loan_with(&b.app, &b.tools, &json!({"action": "enable", "features": "camera", "name": "emu-a", "task": task})).unwrap_err();
    assert_eq!(e.status, 409, "{}", e.message);

    // The loan ends: the board turns it back off on the booted simulator (a slim `on` reboots it).
    b.app.db.x("UPDATE tasks SET status = 'done' WHERE id = ?", p![t]).unwrap();
    devices::release_idle(&b.app).unwrap();
    b.clear_logs();
    devfeatures::revert_with(&b.app, &b.tools).unwrap();
    assert!(b.log("simslim").starts_with("on AAAA-1111 --profile "), "{}", b.log("simslim"));
    assert_eq!(b.profile()["except"], json!([]));
    assert!(b.notes(t).contains("Turned photos back off on sim-a: its loan ended (it rebooted cold)"), "{}", b.notes(t));
    let s = b.power(json!({"action": "status", "name": "sim-a"})).unwrap();
    assert_eq!((s["features"].clone(), s["loan"].clone()), (json!([]), json!([])));
    b.clear_logs();
    devfeatures::revert_with(&b.app, &b.tools).unwrap();
    assert_eq!(b.log("simslim"), "", "once");
}

#[test]
fn turning_a_loan_feature_off_reconciles_and_an_emulator_reboots_cold_for_host_features() {
    let b = board_with(|c| c.devices.slim.android = true);
    b.emu();
    let t = b.task_on("android", json!({}));
    let task = format!("T{t}");
    b.power(json!({"action": "start", "task": task})).unwrap();
    b.clear_logs();
    let v = b.loan(json!({"action": "enable", "features": "camera", "task": task}));
    assert_eq!((v["changed"].clone(), v["rebooted"].clone()), (json!(true), json!(true)), "{v}");
    assert!(v["said"].as_str().unwrap().contains("rebooted cold"), "{v}");
    let log = b.log("avdslim");
    assert!(log.contains("enable camera Pixel_7\n") && log.contains("start Pixel_7 --keep=com.android.camera2"), "{log}");

    b.clear_logs();
    let v = b.loan(json!({"action": "disable", "features": "camera", "task": task}));
    assert_eq!((v["changed"].clone(), v["loan"].clone()), (json!(true), json!([])), "{v}");
    assert!(b.log("avdslim").contains("disable camera Pixel_7\n"), "{}", b.log("avdslim"));
    let v = b.loan(json!({"action": "disable", "features": "camera", "task": task}));
    assert_eq!(v["said"], "camera wasn't turned on for this loan.");
}

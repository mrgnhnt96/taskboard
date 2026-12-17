//! A parked task's devices (#1302): while it waits on the owner, a set time or Midna's busy gate, its
//! simulator or emulator is shut down and stays lent; when it resumes the board boots it again (within
//! the booted cap) before its next message goes in, and tells the agent.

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
use taskboardd::devfocus::WindowTools;
use taskboardd::devpark::{self, LEAD_SECS, PARK_AFTER_SECS};
use taskboardd::util::{advance_clock, iso, now_ts, reset_clock, RowExt};
use taskboardd::{deliver, devices, midna, p, reports, transcript};

pub(crate) struct Board {
    pub(crate) app: Arc<App>,
    pub(crate) dir: tempfile::TempDir,
    pub(crate) tools: Tools,
}

fn exe(path: &Path, body: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
}

const RUNTIMES: &str = r#"{"runtimes": [{"identifier": "com.apple.CoreSimulator.SimRuntime.iOS-17-5", "name": "iOS 17.5", "platform": "iOS", "isAvailable": true}]}"#;

/// A fake Mac in `dir`: simctl boots one simulator (AAAA-1111, booted while `booted` exists), and an
/// Android SDK's emulator runs Pixel_7 while `emu-running` holds its port. Each tool logs to `<tool>.log`.
fn fake(dir: &Path) -> Tools {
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
    exe(&dir.join("bin/open"), &format!(r#"echo "$*" >> {d}/open.log"#));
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

/// A board with a terminal for each of `terms` (s1, s2, …), at their prompts.
pub(crate) fn board_with(terms: &[&str], cfg: impl FnOnce(&mut Config)) -> Board {
    reset_clock();
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    let mut c = Config::for_tests(dir.path());
    // These tests are about parking: the board doesn't take an unused device back here (`device_return`).
    c.devices.return_after_mins = Some(0.0);
    cfg(&mut c);
    let app = App::for_tests(c);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let list: Vec<Value> = terms
        .iter()
        .map(|s| json!({"id": s, "name": format!("Term {s}"), "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "working"}}))
        .collect();
    midna::sync(&app, &list, &[]).unwrap();
    let tools = fake(&dir.path().join("mac"));
    Board { app, dir, tools }
}

impl Board {
    pub(crate) fn get(&self, path: &str) -> Value {
        api::dispatch(&self.app, "GET", path, &Query::new(), &json!({})).unwrap_or_else(|e| panic!("GET {path}: {}", e.message))
    }
    pub(crate) fn post(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    pub(crate) fn report(&self, sid: &str, event: &str, extra: Value) -> Value {
        let mut b = json!({"event": event, "session": sid, "claude_session": format!("c-{sid}"), "cwd": ""});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).unwrap_or_else(|e| panic!("{event}: {}", e.message))
    }
    /// Task T<n> asking for `devices`, taken by terminal `sid`, with its lent device booted by the board.
    pub(crate) fn running(&self, sid: &str, title: &str, devices: &str) -> i64 {
        let t = self.post("/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp", "devices": devices}))["id"].as_i64().unwrap();
        self.report(sid, "tb.take", json!({"task": format!("T{t}")}));
        self.report(sid, "hook.prompt", json!({"prompt": format!("[task-board:T{t}] go")}));
        devadapter::power_with(&self.app, &self.tools, &json!({"action": "start", "task": format!("T{t}")})).unwrap();
        t
    }
    pub(crate) fn stop(&self, sid: &str, extra: Value) {
        let mut b = json!({"last_message": "Waiting.", "reply": "Waiting."});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        self.report(sid, "hook.stop", b);
    }
    pub(crate) fn sweep(&self) {
        devpark::sweep_with(&self.app, &self.tools).unwrap();
    }
    pub(crate) fn log(&self, tool: &str) -> String {
        std::fs::read_to_string(self.dir.path().join(format!("mac/{tool}.log"))).unwrap_or_default()
    }
    pub(crate) fn state(&self, name: &str) -> Value {
        self.get(&format!("devices/{name}"))["booted"].clone()
    }
    pub(crate) fn sim(&self, name: &str, target: &str) {
        self.post("devices", json!({"name": name, "tags": "ios", "kind": "ios", "target": target}));
    }
    pub(crate) fn parked(&self, task: i64) -> bool {
        devpark::holds(&self.app, task).unwrap()
    }
    pub(crate) fn events(&self, task: i64, has: &str) -> usize {
        self.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND text LIKE ?", p![task, format!("%{has}%")]).unwrap() as usize
    }
    pub(crate) fn transcript(&self, sid: &str, lines: &[Value]) -> String {
        let dir = self.app.cfg.claude_projects.join("-webapp");
        std::fs::create_dir_all(&dir).unwrap();
        let p: PathBuf = dir.join(format!("c-{sid}.jsonl"));
        std::fs::write(&p, lines.iter().map(|l| l.to_string()).collect::<Vec<_>>().join("\n")).unwrap();
        p.to_string_lossy().to_string()
    }
}

fn boots(log: &str, cmd: &str) -> usize {
    log.lines().filter(|l| *l == cmd).count()
}

#[test]
fn a_question_shuts_its_simulator_down_and_the_answer_boots_it_first() {
    let b = board_with(&["s1"], |_| {});
    b.sim("sim-a", "AAAA-1111");
    let t = b.running("s1", "Sim", "ios");
    assert_eq!(b.state("sim-a"), "booted");

    b.report("s1", "tb.question", json!({"text": "Ship it?"}));
    b.stop("s1", json!({}));
    b.sweep();
    assert_eq!(b.state("sim-a"), "booted", "a turn that just ended keeps its device");

    advance_clock(PARK_AFTER_SECS + 1.0);
    b.sweep();
    assert!(b.log("xcrun").contains("simctl shutdown AAAA-1111\n"), "{}", b.log("xcrun"));
    assert_eq!(b.state("sim-a"), "shut down");
    assert_eq!(devices::lent(&b.app, t).unwrap(), vec!["sim-a".to_string()], "still lent to it");
    assert!(b.parked(t));
    assert_eq!(b.events(t, "Shut sim-a down while it waits on"), 1);
    b.sweep();
    assert_eq!(b.events(t, "Shut sim-a down"), 1, "once");

    b.post(&format!("/tasks/T{t}/answer"), json!({"text": "Yes", "when": "now"}));
    assert_eq!(deliver::take(&b.app, Some("s1"), "hook.stop").unwrap(), None, "the answer waits for its device");

    b.sweep();
    assert_eq!(boots(&b.log("xcrun"), "simctl boot AAAA-1111"), 2, "booted again");
    assert_eq!(b.state("sim-a"), "booted");
    assert!(!b.parked(t));
    let got = deliver::take(&b.app, Some("s1"), "hook.stop").unwrap().expect("the answer goes in now");
    let text = got["text"].as_str().unwrap();
    assert!(text.contains("Yes") && text.contains("sim-a was shut down while this task waited, and the board booted it again."), "{text}");
}

#[test]
fn a_wait_until_boots_its_simulator_again_ahead_of_the_time() {
    let b = board_with(&["s1"], |_| {});
    b.sim("sim-a", "AAAA-1111");
    let t = b.running("s1", "Sim", "ios");
    b.report("s1", "tb.wait_until", json!({"at": "in 40m", "then": "check the build"}));
    b.stop("s1", json!({}));
    advance_clock(PARK_AFTER_SECS + 1.0);
    b.sweep();
    assert_eq!(b.state("sim-a"), "shut down");
    assert_eq!(b.events(t, "Shut sim-a down while it waits until"), 1);

    advance_clock(20.0 * 60.0);
    b.sweep();
    assert_eq!(b.state("sim-a"), "shut down", "20 minutes to go");

    advance_clock(40.0 * 60.0 - 20.0 * 60.0 - PARK_AFTER_SECS - LEAD_SECS + 30.0);
    b.sweep();
    assert_eq!(b.state("sim-a"), "booted", "up before its time comes");

    let out = b.report("s1", "hook.prompt", json!({"prompt": "The build finished, check it."}));
    let ctx = out["context"].as_str().unwrap_or_default();
    assert!(ctx.contains("sim-a was shut down while this task waited, and the board booted it again."), "{out}");
    let again = b.report("s1", "hook.prompt", json!({"prompt": "And again."}));
    assert!(!again["context"].as_str().unwrap_or_default().contains("sim-a"), "told once: {again}");
}

#[test]
fn a_short_wait_keeps_its_device() {
    let b = board_with(&["s1"], |_| {});
    b.sim("sim-a", "AAAA-1111");
    b.running("s1", "Sim", "ios");
    b.report("s1", "tb.wait_until", json!({"at": "in 10m", "then": "check the build"}));
    b.stop("s1", json!({}));
    advance_clock(PARK_AFTER_SECS + 1.0);
    b.sweep();
    assert_eq!(b.state("sim-a"), "booted");
}

#[test]
fn a_parked_emulator_is_killed_and_boots_again() {
    let b = board_with(&["s1"], |_| {});
    b.post("devices", json!({"name": "emu-a", "tags": "android", "kind": "android", "target": "Pixel_7"}));
    let t = b.running("s1", "Emu", "android");
    assert_eq!(b.state("emu-a"), "booted");
    b.report("s1", "tb.question", json!({"text": "Which API level?"}));
    b.stop("s1", json!({}));
    advance_clock(PARK_AFTER_SECS + 1.0);
    b.sweep();
    assert!(b.log("adb").contains("-s emulator-5554 emu kill\n"), "{}", b.log("adb"));
    assert_eq!(b.state("emu-a"), "shut down");
    assert!(b.parked(t));

    b.post(&format!("/tasks/T{t}/answer"), json!({"text": "34", "when": "now"}));
    b.sweep();
    assert_eq!(b.log("emulator").lines().count(), 2, "booted again");
    assert_eq!(b.state("emu-a"), "booted");
    assert!(!b.parked(t));
    b.app.db.x("UPDATE devices SET booted = 0", p![]).unwrap();
    std::fs::remove_file(b.dir.path().join("mac/emu-running")).ok();
}

#[test]
fn a_parked_device_frees_its_slot_and_a_resume_waits_for_the_cap() {
    let b = board_with(&["s1", "s2"], |c| {
        c.devices.max_booted.insert("ios".into(), 1);
    });
    b.sim("sim-a", "AAAA-1111");
    b.sim("sim-b", "BBBB-2222");
    let t1 = b.running("s1", "First", "ios");
    b.report("s1", "tb.question", json!({"text": "Ship it?"}));
    b.stop("s1", json!({}));
    advance_clock(PARK_AFTER_SECS + 1.0);
    b.sweep();
    assert_eq!(b.state("sim-a"), "shut down");

    // Its slot is free: a second task is lent the other simulator, which boots.
    let t2 = b.post("/tasks", json!({"title": "Second", "detail": "Do it.", "project": "webapp", "devices": "ios"}))["id"].as_i64().unwrap();
    b.report("s2", "tb.take", json!({"task": format!("T{t2}")}));
    assert_eq!(devices::lent(&b.app, t2).unwrap(), vec!["sim-b".to_string()]);
    b.app.db.x("UPDATE devices SET booted = 1, booted_at = ? WHERE name = 'sim-b'", p![iso(now_ts())]).unwrap();

    b.post(&format!("/tasks/T{t1}/answer"), json!({"text": "Yes", "when": "now"}));
    b.sweep();
    b.sweep();
    assert_eq!(boots(&b.log("xcrun"), "simctl boot AAAA-1111"), 1, "not past the cap");
    assert!(b.parked(t1), "it waits in the device queue");
    let said: Vec<String> = b.app.db.q("SELECT text FROM events WHERE task_id = ? AND text LIKE ?", p![t1, "%booted again yet%"]).unwrap().iter().map(|e| e.st("text")).collect();
    assert_eq!(said.len(), 1, "said once: {said:?}");
    assert!(said[0].contains("max_booted") && said[0].ends_with("so it waits in the device queue"), "{said:?}");
    assert_eq!(deliver::take(&b.app, Some("s1"), "hook.stop").unwrap(), None, "its answer waits with it");

    advance_clock(1.0);
    b.app.db.x("UPDATE devices SET booted = 0, booted_at = ? WHERE name = 'sim-b'", p![iso(now_ts())]).unwrap();
    b.sweep();
    assert_eq!(b.state("sim-a"), "booted");
    assert!(!b.parked(t1));
    assert!(deliver::take(&b.app, Some("s1"), "hook.stop").unwrap().is_some());
}

fn midna_wait_started(id: &str, tool: &str, at: &str) -> [Value; 2] {
    [
        json!({"type": "assistant", "timestamp": at, "message": {"content": [{"type": "tool_use", "id": tool, "name": "Bash", "input": {"command": "midna system wait", "run_in_background": true}}]}}),
        json!({"type": "user", "timestamp": at, "message": {"content": [{"type": "tool_result", "tool_use_id": tool, "content": format!("Command running in background with ID: {id}.")}]},
               "toolUseResult": {"stdout": "", "backgroundTaskId": id}}),
    ]
}

#[test]
fn a_turn_ending_on_midna_system_wait_is_held_by_midna() {
    let b = board_with(&["s1"], |_| {});
    let now = iso(now_ts());
    let [a, r] = midna_wait_started("w1", "toolu_w1", &now);
    let other = json!({"type": "user", "timestamp": now, "message": {"content": [{"type": "tool_result", "tool_use_id": "toolu_b1", "content": "Command running in background with ID: b1."}]},
                       "toolUseResult": {"stdout": "", "backgroundTaskId": "b1"}});
    let path = b.transcript("s1", &[a, r, other]);
    let got = transcript::background_running(&b.app.cfg.claude_projects, Some(&path)).unwrap();
    assert_eq!((got.commands, got.midna_waits), (2, 1));
}

#[test]
fn midna_s_busy_gate_parks_its_simulator_until_the_wait_ends() {
    let b = board_with(&["s1"], |_| {});
    b.sim("sim-a", "AAAA-1111");
    let t = b.running("s1", "Sim", "ios");
    let now = iso(now_ts());
    let path = b.transcript("s1", &midna_wait_started("w1", "toolu_w1", &now));
    b.stop("s1", json!({"transcript_path": path}));
    advance_clock(PARK_AFTER_SECS + 1.0);
    b.sweep();
    assert_eq!(b.state("sim-a"), "shut down");
    assert_eq!(b.events(t, "Shut sim-a down while Midna holds its work"), 1);

    // The wait ends and wakes it: the turn starts before the simulator is up, so it's told twice.
    let out = b.report("s1", "hook.prompt", json!({"prompt": "<task-notification>\n<task-id>w1</task-id>\n<status>completed</status>\n</task-notification>"}));
    let ctx = out["context"].as_str().unwrap_or_default();
    assert!(ctx.contains("sim-a was shut down while this task waited. The board is booting it again and tells you once it's up"), "{out}");
    b.sweep();
    assert_eq!(b.state("sim-a"), "booted");
    let got = deliver::take(&b.app, Some("s1"), "hook.stop").unwrap().expect("word it's up");
    assert!(got["text"].as_str().unwrap().contains("sim-a is booted again."), "{got}");
}

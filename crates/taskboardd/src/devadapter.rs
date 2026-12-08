//! The board boots and shuts down pool devices itself (#1302): agents run `tb device start | stop |
//! restart | status [<name>]`, and the board runs the device's adapter.
//!
//! - `ios-simulator` (an iOS simulator with no start command of its own): `xcrun simctl boot <udid>`,
//!   Simulator.app opened on it, then `simctl bootstatus` until it's booted; `simctl shutdown` stops it.
//! - `android-emulator` (an Android emulator with no start command of its own): `emulator -avd <name>`
//!   with the board's flags on a free port, `adb wait-for-device`, then `sys.boot_completed`; `adb emu
//!   kill` stops it.
//! - `custom` (phones and every other kind, and a simulator or emulator the owner gave a start
//!   command): the owner's `start_cmd` and `stop_cmd`, as before. A simulator or emulator moves to the
//!   built-in adapter once its start command is cleared (`tb device set <name> --start none`).
//!
//! Every built-in boot keeps the cap on booted devices (`devboot`) and runs the doctor first
//! (`device_doctor::before_boot`). A built-in boot or stop writes the device's booted state at once,
//! so the cap sees it before the next probe. Slim mode (`devslim`) fills `BootOpts`: a slim boot goes
//! through simslim or avdslim.

use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{json, Value};

use crate::app::App;
use crate::device_doctor::{self, Env, Kind};
use crate::proc::run_with;
use crate::util::*;
use crate::{board, p};

/// How the board boots a device.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Adapter {
    IosSimulator,
    AndroidEmulator,
    Custom,
}

impl Adapter {
    pub fn word(self) -> &'static str {
        match self {
            Adapter::IosSimulator => "ios-simulator",
            Adapter::AndroidEmulator => "android-emulator",
            Adapter::Custom => "custom",
        }
    }

    pub fn builtin(self) -> bool {
        self != Adapter::Custom
    }
}

fn has_cmd(d: &Row, key: &str) -> bool {
    d.s(key).is_some_and(|c| !c.trim().is_empty())
}

/// The adapter a device boots with: the built-in one for a simulator or emulator, unless the owner
/// gave it a start command of its own; its own commands for everything else.
pub fn adapter_of(d: &Row) -> Adapter {
    match device_doctor::kind_of(d) {
        _ if has_cmd(d, "start_cmd") => Adapter::Custom,
        Some(Kind::Ios) => Adapter::IosSimulator,
        Some(Kind::Android) => Adapter::AndroidEmulator,
        None => Adapter::Custom,
    }
}

/// What a boot asks for beyond the device itself.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct BootOpts {
    /// Boot through simslim or avdslim.
    pub slim: bool,
    /// Board feature names kept in slim mode (android-auto, …).
    pub features: Vec<String>,
    /// A slim setting the board can't read (an unknown feature): a slim boot is refused with it.
    pub problem: Option<String>,
}

/// The slim mode and features this boot of `d` has, for the task it's lent to (`devslim`).
pub fn boot_opts(app: &App, d: &Row, task: Option<&Row>) -> BootOpts {
    crate::devslim::boot_opts(app, d, task)
}

/// The emulator's flags beyond `-avd` and `-port`.
fn emulator_flags(_opts: &BootOpts) -> Vec<String> {
    vec!["-no-boot-anim".into()]
}

/// What the adapters run: the doctor's tools, `open`, and how long a boot may take.
#[derive(Debug, Clone)]
pub struct Tools {
    pub env: Env,
    pub open: PathBuf,
    /// Seconds a boot may take, from start until it says it's booted.
    pub boot_timeout: f64,
    /// How often a boot asks whether it's done.
    pub poll: Duration,
    /// Where an emulator's (or a custom start command's) output goes: `<logs>/<device>.log`.
    pub logs: PathBuf,
}

impl Tools {
    pub fn real(app: &App) -> Tools {
        Tools {
            env: Env::real(),
            open: PathBuf::from("/usr/bin/open"),
            boot_timeout: app.cfg.devices.boot_timeout_secs,
            poll: Duration::from_secs(2),
            logs: app.cfg.data.join("devices"),
        }
    }

    fn log(&self, name: &str) -> PathBuf {
        self.logs.join(format!("{name}.log"))
    }
}

/// A tool's answer: its stdout when it exits 0, else what it said.
fn call(prog: &Path, args: &[&str], timeout: f64) -> std::result::Result<String, String> {
    let a: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    match run_with(prog, &a, None, timeout, &[], None) {
        Ok(o) if o.code == Some(0) => Ok(o.stdout),
        Ok(o) => {
            let said = one_line(if o.stderr.trim().is_empty() { &o.stdout } else { &o.stderr }, 300);
            Err(if said.is_empty() { format!("{} {} exited {}", prog.display(), args.join(" "), o.code.unwrap_or(-1)) } else { said })
        }
        Err(crate::proc::RunError::TimedOut) => Err(format!("{} {} took over {timeout} seconds", prog.display(), args.join(" "))),
        Err(crate::proc::RunError::Spawn(e)) => Err(format!("{} couldn't start: {e}", prog.display())),
    }
}

fn refuse<T>(why: impl Into<String>) -> Result<T> {
    err(409, why.into())
}

// ---- iOS simulators ----

/// The simulator a device boots (its target UDID, else one named like the device) and its state.
fn sim_of(env: &Env, d: &Row) -> Result<(String, String)> {
    let name = d.st("name");
    let target = d.st("target").trim().to_string();
    let list = call(&env.xcrun, &["simctl", "list", "devices", "--json"], env.timeout).or_else(|e| refuse(format!("Can't ask simctl about {name}: {e}")))?;
    let v: Value = serde_json::from_str(&list).unwrap_or(Value::Null);
    let sims = v["devices"].as_object().into_iter().flat_map(|o| o.values()).filter_map(|l| l.as_array()).flatten();
    for s in sims {
        let hit = if target.is_empty() {
            s["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&name))
        } else {
            s["udid"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(&target))
        };
        if hit {
            return Ok((s["udid"].as_str().unwrap_or_default().to_string(), s["state"].as_str().unwrap_or_default().to_string()));
        }
    }
    refuse(format!("{name}'s simulator isn't on this Mac. tb devices doctor {name} says which it looks for."))
}

fn boot_ios(app: &App, tools: &Tools, d: &Row, opts: &BootOpts) -> Result<Value> {
    let env = &tools.env;
    let name = d.st("name");
    let (udid, state) = sim_of(env, d)?;
    let slimmed = opts.slim || d.s("slim_applied").is_some();
    let live = crate::devslim::before_ios_boot(app, tools, d, &udid, state == "Booted", opts)?;
    // simslim may have booted, rebooted or shut it down.
    let state = if slimmed { sim_of(env, d)?.1 } else { state };
    if state != "Booted" {
        if let Err(e) = call(&env.xcrun, &["simctl", "boot", &udid], env.timeout) {
            // Booted in the meantime (by Simulator.app or another boot) is what was asked.
            if !e.contains("current state: Booted") {
                return refuse(format!("Couldn't boot {name}: {e}"));
            }
        }
    }
    // The window: a booted simulator with none still runs, so a failure here doesn't fail the boot.
    let _ = call(&tools.open, &["-a", "Simulator", "--args", "-CurrentDeviceUDID", &udid], env.timeout);
    crate::progress::stage(&format!("{name} is booting"));
    if let Err(e) = call(&env.xcrun, &["simctl", "bootstatus", &udid], tools.boot_timeout) {
        return refuse(format!("{name} didn't finish booting: {e}"));
    }
    if let Some(after) = live {
        crate::devslim::after_ios_boot(app, tools, d, &udid, after)?;
    }
    Ok(json!({"udid": udid, "slim": opts.slim}))
}

fn stop_ios(tools: &Tools, d: &Row) -> Result<Value> {
    let env = &tools.env;
    let (udid, state) = sim_of(env, d)?;
    if state != "Shutdown" {
        if let Err(e) = call(&env.xcrun, &["simctl", "shutdown", &udid], env.timeout) {
            if !e.contains("current state: Shutdown") {
                return refuse(format!("Couldn't stop {}: {e}", d.st("name")));
            }
        }
    }
    Ok(json!({"udid": udid}))
}

fn ios_booted(tools: &Tools, d: &Row) -> Option<bool> {
    sim_of(&tools.env, d).ok().map(|(_, s)| s == "Booted")
}

// ---- Android emulators ----

fn adb_of(env: &Env) -> Result<PathBuf> {
    match device_doctor::android_tools(env).and_then(|t| t.adb) {
        Some(a) => Ok(a),
        None => refuse("adb isn't installed. tb devices doctor says how to install it."),
    }
}

/// The running emulators: (serial, AVD name).
fn running(env: &Env, adb: &Path) -> Vec<(String, String)> {
    let Ok(list) = call(adb, &["devices"], env.timeout) else { return vec![] };
    crate::devboot::running_emulators(&list)
        .into_iter()
        .map(|s| {
            let avd = call(adb, &["-s", &s, "emu", "avd", "name"], env.timeout).ok().and_then(|o| o.lines().next().map(|l| l.trim().to_string())).unwrap_or_default();
            (s, avd)
        })
        .collect()
}

/// The serial of the emulator running this AVD, if one is.
pub(crate) fn serial_of(env: &Env, adb: &Path, avd: &str) -> Option<String> {
    running(env, adb).into_iter().find(|(_, a)| a.eq_ignore_ascii_case(avd)).map(|(s, _)| s)
}

/// The port to run on: the device's own `emulator-<port>` target, else the first even port from 5554
/// that no running emulator has.
fn port_for(d: &Row, taken: &[String]) -> Option<u16> {
    if let Some(p) = crate::devfocus::emulator_port(d.st("target").trim()) {
        return Some(p);
    }
    (5554..=5682).step_by(2).find(|p| !taken.iter().any(|s| s == &format!("emulator-{p}")))
}

fn avd(env: &Env, d: &Row) -> Result<String> {
    match device_doctor::avd_of(env, d) {
        Some(a) => Ok(a),
        None => refuse(format!("{0}'s AVD isn't on this Mac. tb devices doctor {0} says which it looks for.", d.st("name"))),
    }
}

/// The last lines of a log, for a boot that failed.
fn tail(path: &Path) -> String {
    let text = std::fs::read_to_string(path).unwrap_or_default();
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    one_line(&lines[lines.len().saturating_sub(3)..].join(" / "), 400)
}

/// Starts a command the board doesn't wait for, in a process group of its own (so it outlives the
/// request and a daemon restart), its output in `log`.
fn spawn(prog: &Path, args: &[String], log: &Path, env: &[(String, String)]) -> std::io::Result<std::process::Child> {
    if let Some(dir) = log.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let out = std::fs::File::create(log)?;
    let errf = out.try_clone()?;
    Command::new(prog).args(args).envs(env.iter().map(|(k, v)| (k, v))).stdin(Stdio::null()).stdout(out).stderr(errf).process_group(0).spawn()
}

/// Reaps a child once it exits, so it isn't left a zombie under the board.
fn reap(mut child: std::process::Child) {
    std::thread::spawn(move || {
        let _ = child.wait();
    });
}

fn boot_android(app: &App, tools: &Tools, d: &Row, opts: &BootOpts) -> Result<Value> {
    let avd = avd(&tools.env, d)?;
    let adb = adb_of(&tools.env)?;
    if opts.slim {
        return crate::devslim::boot_android_slim(app, tools, d, opts, &avd, &adb);
    }
    let unslim = crate::devslim::before_android_unslim(tools, d, &avd)?;
    let out = boot_android_plain(tools, d, opts, &avd, &adb)?;
    if unslim {
        crate::devslim::after_android_unslim(app, tools, d, out["serial"].as_str().unwrap_or_default())?;
    }
    Ok(out)
}

fn boot_android_plain(tools: &Tools, d: &Row, opts: &BootOpts, avd: &str, adb: &Path) -> Result<Value> {
    let env = &tools.env;
    let name = d.st("name");
    let (avd, adb) = (avd.to_string(), adb.to_path_buf());
    let serial = match serial_of(env, &adb, &avd) {
        Some(s) => s,
        None => {
            let Some(emulator) = device_doctor::android_tools(env).and_then(|t| t.emulator) else {
                return refuse("The Android emulator isn't installed. tb devices doctor says how to install it.");
            };
            let taken: Vec<String> = running(env, &adb).into_iter().map(|(s, _)| s).collect();
            let Some(port) = port_for(d, &taken) else { return refuse("Every emulator port from 5554 to 5682 is taken.") };
            let mut args = vec!["-avd".to_string(), avd.clone(), "-port".into(), port.to_string()];
            args.extend(emulator_flags(opts));
            let log = tools.log(&name);
            let mut child = spawn(&emulator, &args, &log, &[]).or_else(|e| refuse(format!("The emulator couldn't start: {e}")))?;
            let serial = format!("emulator-{port}");
            let waited = wait_booted(tools, &adb, &serial, &mut child);
            match waited {
                Ok(()) => reap(child),
                Err(e) => {
                    let _ = call(&adb, &["-s", &serial, "emu", "kill"], env.timeout);
                    let _ = child.kill();
                    reap(child);
                    let said = tail(&log);
                    return refuse(format!("{name} didn't boot: {e}{}", if said.is_empty() { String::new() } else { format!(" (the emulator said: {said})") }));
                }
            }
            return Ok(json!({"serial": serial, "avd": avd}));
        }
    };
    // Already running: wait for it to finish booting if it hasn't.
    wait_boot_completed(tools, &adb, &serial, None)?;
    Ok(json!({"serial": serial, "avd": avd}))
}

fn wait_booted(tools: &Tools, adb: &Path, serial: &str, child: &mut std::process::Child) -> std::result::Result<(), String> {
    crate::progress::stage(&format!("waiting for {serial}"));
    let started = Instant::now();
    if let Err(e) = call(adb, &["-s", serial, "wait-for-device"], tools.boot_timeout) {
        if let Ok(Some(st)) = child.try_wait() {
            return Err(format!("the emulator exited ({st})"));
        }
        return Err(e);
    }
    let left = (tools.boot_timeout - started.elapsed().as_secs_f64()).max(1.0);
    wait_boot_completed(&Tools { boot_timeout: left, ..tools.clone() }, adb, serial, Some(child)).map_err(|e| e.message)
}

/// Waits for `sys.boot_completed` to be 1.
pub(crate) fn wait_boot_completed(tools: &Tools, adb: &Path, serial: &str, mut child: Option<&mut std::process::Child>) -> Result<()> {
    let end = Instant::now() + Duration::from_secs_f64(tools.boot_timeout);
    loop {
        let done = call(adb, &["-s", serial, "shell", "getprop", "sys.boot_completed"], tools.env.timeout).is_ok_and(|o| o.trim() == "1");
        if done {
            return Ok(());
        }
        if let Some(st) = child.as_mut().and_then(|c| c.try_wait().ok().flatten()) {
            return refuse(format!("the emulator exited ({st})"));
        }
        if Instant::now() >= end {
            return refuse(format!("{serial} wasn't booted after {} seconds", tools.boot_timeout.round()));
        }
        std::thread::sleep(tools.poll);
    }
}

pub(crate) fn stop_android(tools: &Tools, d: &Row) -> Result<Value> {
    let env = &tools.env;
    let avd = avd(env, d)?;
    let adb = adb_of(env)?;
    let Some(serial) = serial_of(env, &adb, &avd) else { return Ok(json!({"avd": avd})) };
    if let Err(e) = call(&adb, &["-s", &serial, "emu", "kill"], env.timeout) {
        return refuse(format!("Couldn't stop {}: {e}", d.st("name")));
    }
    // Gone from adb once it has saved its state and exited.
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end && crate::devboot::running_emulators(&call(&adb, &["devices"], env.timeout).unwrap_or_default()).contains(&serial) {
        std::thread::sleep(tools.poll);
    }
    Ok(json!({"serial": serial, "avd": avd}))
}

fn android_booted(tools: &Tools, d: &Row) -> Option<bool> {
    let env = &tools.env;
    let avd = device_doctor::avd_of(env, d)?;
    let adb = device_doctor::android_tools(env)?.adb?;
    Some(serial_of(env, &adb, &avd).is_some())
}

// ---- Custom: the owner's commands ----

/// The device's command filled for the task it's lent to (or for the device alone).
fn filled(app: &App, d: &Row, task: Option<&Row>, key: &str) -> Option<String> {
    let cmd = d.s(key).map(str::trim).filter(|c| !c.is_empty())?;
    let vars = match task {
        Some(t) => crate::devices::cmd_vars(app, t, d),
        None => ["device", "name", "kind", "target"].iter().map(|k| (k.to_string(), d.st(if *k == "device" { "name" } else { k }))).collect(),
    };
    Some(crate::steps::fill_shell(cmd, &vars))
}

fn cmd_env(d: &Row) -> Vec<(String, String)> {
    vec![
        ("TASKBOARD_DEVICE".into(), d.st("name")),
        ("TASKBOARD_DEVICE_TARGET".into(), d.st("target")),
        ("TASKBOARD_DEVICE_KIND".into(), d.st("kind")),
    ]
}

/// Runs the owner's start command. One that's still running after the boot time (it runs the device
/// in the foreground) is left running.
fn start_custom(app: &App, tools: &Tools, d: &Row, task: Option<&Row>) -> Result<Value> {
    let name = d.st("name");
    let Some(cmd) = filled(app, d, task, "start_cmd") else {
        return refuse(format!("{name} has no start command. Give it one with tb device set {name} --start \"…\"."));
    };
    let log = tools.log(&name);
    let mut child = spawn(Path::new("/bin/sh"), &["-c".into(), cmd.clone()], &log, &cmd_env(d)).or_else(|e| refuse(format!("{name}'s start command couldn't start: {e}")))?;
    let end = Instant::now() + Duration::from_secs_f64(tools.boot_timeout);
    loop {
        match child.try_wait() {
            Ok(Some(st)) if st.success() => return Ok(json!({"command": cmd})),
            Ok(Some(st)) => {
                let said = tail(&log);
                return refuse(format!("{name}'s start command failed ({st}){}", if said.is_empty() { String::new() } else { format!(": {said}") }));
            }
            Ok(None) if Instant::now() >= end => {
                reap(child);
                return Ok(json!({"command": cmd, "still_running": true, "log": log.display().to_string()}));
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(100).min(tools.poll)),
            Err(e) => return refuse(format!("{name}'s start command: {e}")),
        }
    }
}

fn stop_custom(app: &App, tools: &Tools, d: &Row, task: Option<&Row>) -> Result<Value> {
    let name = d.st("name");
    let Some(cmd) = filled(app, d, task, "stop_cmd") else {
        return refuse(format!("{name} has no stop command. Give it one with tb device set {name} --stop \"…\"."));
    };
    let o = run_with(Path::new("/bin/sh"), &["-c".into(), cmd.clone()], None, tools.boot_timeout, &cmd_env(d), None);
    match o {
        Ok(o) if o.code == Some(0) => Ok(json!({"command": cmd})),
        Ok(o) => refuse(format!("{name}'s stop command failed: {}", one_line(if o.stderr.trim().is_empty() { &o.stdout } else { &o.stderr }, 300))),
        Err(_) => refuse(format!("{name}'s stop command took over {} seconds", tools.boot_timeout.round())),
    }
}

// ---- Putting it together ----

fn record(app: &App, name: &str, booted: bool) -> Result<()> {
    app.db.x("UPDATE devices SET booted = ?, booted_at = ? WHERE name = ?", p![booted as i64, now_iso(), name])?;
    Ok(())
}

fn row(app: &App, name: &str) -> Result<Row> {
    match app.db.q1("SELECT * FROM devices WHERE name = ?", p![name])? {
        Some(d) => Ok(d),
        None => err(404, format!("There's no device called {name}. tb devices lists the pool.")),
    }
}

/// Boots a device through its adapter, for the task it's lent to (if any). A built-in boot keeps the
/// cap and runs the doctor first.
pub fn start_with(app: &App, tools: &Tools, d: &Row, task: Option<&Row>) -> Result<Value> {
    let name = d.st("name");
    let adapter = adapter_of(d);
    let opts = boot_opts(app, d, task);
    let mut out = match adapter {
        Adapter::Custom => start_custom(app, tools, d, task)?,
        builtin => {
            if let Some(why) = crate::devboot::boot_blocker(app, &name)? {
                return refuse(format!("Can't boot {name} now: {why}. It boots once another stops (tb device stop)."));
            }
            device_doctor::before_boot_with(app, &tools.env, d, opts.slim)?;
            crate::progress::stage(&format!("booting {name}"));
            let o = if builtin == Adapter::IosSimulator { boot_ios(app, tools, d, &opts)? } else { boot_android(app, tools, d, &opts)? };
            record(app, &name, true)?;
            o
        }
    };
    out["started"] = json!(true);
    Ok(out)
}

/// Shuts a device down through its adapter.
pub fn stop_with(app: &App, tools: &Tools, d: &Row, task: Option<&Row>) -> Result<Value> {
    let name = d.st("name");
    let mut out = match adapter_of(d) {
        Adapter::Custom => stop_custom(app, tools, d, task)?,
        Adapter::IosSimulator => stop_ios(tools, d)?,
        Adapter::AndroidEmulator => stop_android(tools, d)?,
    };
    if adapter_of(d).builtin() {
        record(app, &name, false)?;
    }
    out["stopped"] = json!(true);
    Ok(out)
}

/// The device's adapter and booted state (asked live for a built-in one, and written on its row when
/// it changed), who has it, and its boot options.
pub fn status_with(app: &App, tools: &Tools, d: &Row) -> Result<Value> {
    let name = d.st("name");
    let adapter = adapter_of(d);
    let live = match adapter {
        Adapter::IosSimulator => ios_booted(tools, d),
        Adapter::AndroidEmulator => android_booted(tools, d),
        Adapter::Custom => None,
    };
    if let Some(up) = live {
        if d.i("booted") != Some(up as i64) {
            record(app, &name, up)?;
        }
    }
    let d = row(app, &name)?;
    let holder = app.db.q1(
        &format!("SELECT l.task_id FROM device_loans l JOIN tasks t ON t.id = l.task_id WHERE l.device = ? AND l.released_at IS NULL AND {}", crate::devices::ACTIVE_SQL),
        p![name],
    )?;
    let task = holder.and_then(|h| h.i("task_id"));
    let r = crate::devslim::resolve_task(app, &d, task.and_then(|t| board::find_task(app, Some(t)).ok().flatten()).as_ref()).unwrap_or_default();
    Ok(json!({"name": name, "label": crate::devices::label(&d), "adapter": adapter.word(), "booted": crate::devboot::state_word(&d),
              "booted_at": d.v("booted_at"), "lent_to": task.map(|t| rf("task", t)), "slim": r.slim, "features": r.features,
              "needed": r.needed, "loan": r.loan, "slim_problem": r.problem}))
}

/// Puts a booted device's kept features to what its loan to `task` wants now (`tb device enable |
/// disable`, and the end of a loan that turned some on): an iOS simulator that only gains features
/// turns them on live (`simslim enable`); any other change takes the boot path again, which reboots
/// it cold when the change needs that. A device that's shut down is left alone: its next boot keeps
/// the new set. `{"booted", "slim", "changed", "rebooted"}`.
pub fn reslim_with(app: &App, tools: &Tools, d: &Row, task: Option<&Row>) -> Result<Value> {
    let adapter = adapter_of(d);
    let opts = boot_opts(app, d, task);
    let booted = match adapter {
        Adapter::IosSimulator => ios_booted(tools, d),
        Adapter::AndroidEmulator => android_booted(tools, d),
        Adapter::Custom => None,
    } == Some(true);
    let mut out = json!({"booted": booted, "slim": opts.slim, "changed": false, "rebooted": false});
    let applied = crate::devslim::applied_set(d);
    let same = match &applied {
        Some((f, _)) => opts.slim && *f == opts.features,
        None => !opts.slim,
    };
    if !booted || same {
        return Ok(out);
    }
    let rebooted = match adapter {
        Adapter::IosSimulator => {
            let (udid, _) = sim_of(&tools.env, d)?;
            if opts.slim && crate::devslim::ios_gain(app, tools, d, &udid, &opts)? {
                false
            } else {
                start_with(app, tools, d, task)?;
                // `simslim on` and `off` reboot it; a live slim (an older runtime) changes in place.
                !opts.slim || !applied.is_some_and(|(_, live)| live)
            }
        }
        Adapter::AndroidEmulator => {
            let cold = opts.slim && crate::devslim::android_cold(tools, d, &opts, &avd(&tools.env, d)?);
            start_with(app, tools, d, task)?;
            cold
        }
        Adapter::Custom => return Ok(out),
    };
    out["changed"] = json!(true);
    out["rebooted"] = json!(rebooted);
    Ok(out)
}

/// `POST /devices/power` (`tb device start | stop | restart | status [<name>]`): `{"action", "name"?,
/// "task"?, "by_session"?}`. With no name, the device lent to the caller's task. A task may start
/// and stop only the devices lent to it; status works for any device.
pub fn power(app: &App, body: &Value) -> Result<Value> {
    power_with(app, &Tools::real(app), body)
}

pub fn power_with(app: &App, tools: &Tools, body: &Value) -> Result<Value> {
    let action = body_str(body, "action").trim().to_lowercase();
    if !["start", "stop", "restart", "status"].contains(&action.as_str()) {
        return err(400, "Say start, stop, restart or status.");
    }
    let (task, lent, name) = target(app, body, &action)?;
    let tb = board::tb_cmd(app);
    let d = row(app, &name)?;
    if action == "status" {
        return status_with(app, tools, &d);
    }
    if let Some(t) = &task {
        if !lent.contains(&name) {
            return refuse(format!("{name} isn't lent to {}: a task starts and stops only its own devices. {tb} devices says who has it.", rf("task", t.id())));
        }
    }
    let mut out = match action.as_str() {
        "start" => start_with(app, tools, &d, task.as_ref())?,
        "stop" => stop_with(app, tools, &d, task.as_ref())?,
        _ => {
            stop_with(app, tools, &d, task.as_ref())?;
            start_with(app, tools, &row(app, &name)?, task.as_ref())?
        }
    };
    out["device"] = json!(name);
    out["adapter"] = json!(adapter_of(&d).word());
    out["action"] = json!(action);
    Ok(out)
}

/// The task a device request is for (`task`, else the caller's), the devices lent to it, and the
/// device named (`name`, else the one lent to it). `action` is the `tb device` word, for a refusal.
pub(crate) fn target(app: &App, body: &Value, action: &str) -> Result<(Option<Row>, Vec<String>, String)> {
    let task = match body_str(body, "task").trim() {
        "" => board::task_for_session(app, body["by_session"].as_str())?,
        r => match parse_ref_str(r, "task")? {
            Some(id) => Some(board::get_task(app, id)?),
            None => return err(400, format!("“{r}” isn't a task. Give one like T12.")),
        },
    };
    let lent = match &task {
        Some(t) => crate::devices::lent(app, t.id())?,
        None => vec![],
    };
    let tb = board::tb_cmd(app);
    let name = match body_str(body, "name").trim().to_lowercase() {
        n if !n.is_empty() => n,
        _ => match (&task, lent.as_slice()) {
            (None, _) => return err(400, format!("Name the device: {tb} device {action} NAME ({tb} devices lists them).")),
            (Some(t), []) => {
                return refuse(format!(
                    "{} has no device lent to it. Ask for one with {tb} task set {} --device tag:<tag> ({tb} devices lists the tags).",
                    rf("task", t.id()),
                    rf("task", t.id())
                ))
            }
            (_, [one]) => one.clone(),
            (_, many) => return refuse(format!("This task has {}: name one, like {tb} device {action} {}.", many.join(" and "), many[0])),
        },
    };
    Ok((task, lent, name))
}

/// A device's row by name, refused with the pool's command when there's none.
pub(crate) fn device_row(app: &App, name: &str) -> Result<Row> {
    row(app, name)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dev(v: Value) -> Row {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn a_device_s_own_start_command_wins_over_its_kind() {
        assert_eq!(adapter_of(&dev(json!({"name": "a", "kind": "ios", "target": "X"}))), Adapter::IosSimulator);
        assert_eq!(adapter_of(&dev(json!({"name": "b", "kind": "android"}))), Adapter::AndroidEmulator);
        assert_eq!(adapter_of(&dev(json!({"name": "c", "kind": "ios", "start_cmd": "boot-it"}))), Adapter::Custom);
        assert_eq!(adapter_of(&dev(json!({"name": "d", "kind": "ios", "start_cmd": "  "}))), Adapter::IosSimulator, "blank is none");
        assert_eq!(adapter_of(&dev(json!({"name": "e", "kind": "android_phone"}))), Adapter::Custom);
        assert_eq!(adapter_of(&dev(json!({"name": "f"}))), Adapter::Custom);
    }

    #[test]
    fn an_emulator_gets_its_own_port_or_the_first_free_one() {
        let taken = vec!["emulator-5554".to_string(), "emulator-5558".to_string()];
        assert_eq!(port_for(&dev(json!({"name": "a", "target": "emulator-5560"})), &taken), Some(5560));
        assert_eq!(port_for(&dev(json!({"name": "a", "target": "Pixel_7"})), &taken), Some(5556));
        assert_eq!(port_for(&dev(json!({"name": "a"})), &[]), Some(5554));
    }
}

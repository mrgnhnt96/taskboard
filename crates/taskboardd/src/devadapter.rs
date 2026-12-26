//! The board boots and shuts down pool devices itself (#1302): agents run `tb device start | stop |
//! restart | status [<name>]`, and the board runs the device's adapter.
//!
//! - `ios-simulator` (an iOS simulator with no start command of its own): `xcrun simctl boot <udid>`,
//!   Simulator.app opened on it, then `simctl bootstatus` until it's booted, and Simulator relaunched
//!   when it draws no window for it (`devfocus::ios_window`, #1360); `simctl shutdown` stops it.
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

use std::path::{Path, PathBuf};
use std::process::Stdio;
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
    /// What looks for a simulator's window and relaunches Simulator.
    pub windows: crate::devfocus::WindowTools,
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
            windows: crate::devfocus::WindowTools::real(),
            boot_timeout: app.cfg.devices.boot_timeout_secs,
            poll: Duration::from_secs(2),
            logs: app.cfg.data.join("devices"),
        }
    }

    /// The window tools as the built-in focus takes them.
    pub fn mac(&self) -> crate::devfocus::Mac {
        crate::devfocus::Mac {
            xcrun: self.env.xcrun.clone(),
            open: self.open.clone(),
            windows: self.windows.clone(),
            tick: self.poll.min(Duration::from_secs(1)),
            timeout: self.env.timeout,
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
    // Simulator can stay open drawing no windows at all (#1360): relaunch it then. Only a look, so the
    // boot stands when it can't tell (no Accessibility permission) or the window still won't show.
    let relaunched = matches!(crate::devfocus::ios_window(&tools.mac(), &name, &udid, false), Ok(crate::devfocus::Shown::Relaunched));
    Ok(json!({"udid": udid, "slim": opts.slim, "relaunched_simulator": relaunched}))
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
        None => refuse(format!("{0}'s AVD isn't on {1}. tb devices doctor {0} says which it looks for.", d.st("name"), crate::phone_net::HERE)),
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
    let mut cmd = crate::proc::command_with(prog, args);
    cmd.envs(env.iter().map(|(k, v)| (k, v))).stdin(Stdio::null()).stdout(out).stderr(errf);
    crate::proc::detach(&mut cmd).spawn()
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

// ---- Creating a device (on the owner's approval of `tb device request`) ----

/// A simulator or emulator the board makes for `tb device request`.
#[derive(Debug, Clone)]
pub struct NewDevice {
    pub kind: Kind,
    /// "iPhone 16", "Pixel 9": the device type. None: the newest iPhone, or the AVD's default.
    pub model: Option<String>,
    /// "18.2", "iOS 18.2", "35", "android-35". None: the newest installed.
    pub runtime: Option<String>,
}

/// What a create picked before it runs: the device type and runtime, by id and in words.
#[derive(Debug, Clone, PartialEq)]
pub struct Plan {
    pub kind: Kind,
    pub model_id: Option<String>,
    pub model: String,
    pub runtime_id: String,
    pub runtime: String,
}

/// How long making a simulator or an AVD may take.
const CREATE_TIMEOUT: f64 = 180.0;

/// "18.2" from "iOS 18.2", "35" from "android-35": the version a runtime word names.
fn version_word(s: &str) -> String {
    let low = s.trim().to_lowercase();
    let rest = ["ios", "android", "api"].iter().find_map(|p| low.strip_prefix(p)).unwrap_or(&low);
    rest.trim_start_matches(['-', ' ', '_']).replace('-', ".").to_string()
}

fn version_key(v: &str) -> Vec<u64> {
    v.split('.').map(|p| p.parse().unwrap_or(0)).collect()
}

/// The device type and runtime `n` asks for, from what's installed.
pub fn plan_with(tools: &Tools, n: &NewDevice) -> Result<Plan> {
    match n.kind {
        Kind::Ios => plan_sim(&tools.env, n),
        Kind::Android => plan_avd(&tools.env, n),
    }
}

fn plan_sim(env: &Env, n: &NewDevice) -> Result<Plan> {
    let mut runtimes: Vec<(String, String)> = device_doctor::ios_runtimes(env);
    runtimes.sort_by_key(|(_, name)| version_key(&version_word(name)));
    let names = || runtimes.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", ");
    let rt = match n.runtime.as_deref().map(str::trim).filter(|r| !r.is_empty()) {
        Some(want) => {
            let w = version_word(want);
            runtimes.iter().rev().find(|(id, name)| id == want || { let v = version_word(name); v == w || v.starts_with(&format!("{w}.")) })
        }
        None => runtimes.last(),
    };
    let Some((runtime_id, runtime)) = rt.cloned() else {
        return refuse(match &n.runtime {
            Some(want) if !runtimes.is_empty() => format!("There's no iOS {want} runtime on this Mac. Installed: {}.", names()),
            _ => "There's no iOS runtime on this Mac. Install one in Xcode → Settings → Components.".to_string(),
        });
    };
    let out = call(&env.xcrun, &["simctl", "list", "devicetypes", "--json"], env.timeout).or_else(|e| refuse(format!("Can't ask simctl for its device types: {e}")))?;
    let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
    let types: Vec<(String, String)> = v["devicetypes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|t| Some((t["identifier"].as_str()?.to_string(), t["name"].as_str()?.to_string())))
        .collect();
    let iphones = || types.iter().filter(|(_, n)| n.starts_with("iPhone")).map(|(_, n)| n.as_str()).collect::<Vec<_>>();
    let picked = match n.model.as_deref().map(str::trim).filter(|m| !m.is_empty()) {
        Some(want) => types.iter().find(|(id, name)| name.eq_ignore_ascii_case(want) || id == want),
        None => types.iter().rev().find(|(_, name)| name.starts_with("iPhone")),
    };
    let Some((model_id, model)) = picked.cloned() else {
        return refuse(match &n.model {
            Some(want) => format!("Xcode has no device type called “{want}”. iPhones it has: {}.", iphones().join(", ")),
            None => "Xcode lists no iPhone device types.".to_string(),
        });
    };
    Ok(Plan { kind: Kind::Ios, model_id: Some(model_id), model, runtime_id, runtime })
}

/// The ABI this Mac's emulator runs natively.
fn host_abi() -> &'static str {
    if std::env::consts::ARCH == "aarch64" { "arm64-v8a" } else { "x86_64" }
}

/// The installed system images: (api, tag, abi), from `<sdk>/system-images/android-<api>/<tag>/<abi>`.
fn system_images(sdk: &Path) -> Vec<(String, String, String)> {
    let dirs = |p: &Path| -> Vec<String> {
        let mut v: Vec<String> = std::fs::read_dir(p).into_iter().flatten().flatten().filter(|e| e.path().is_dir()).map(|e| e.file_name().to_string_lossy().to_string()).collect();
        v.sort();
        v
    };
    let root = sdk.join("system-images");
    let mut out = vec![];
    for api in dirs(&root) {
        let Some(level) = api.strip_prefix("android-") else { continue };
        for tag in dirs(&root.join(&api)) {
            for abi in dirs(&root.join(&api).join(&tag)) {
                out.push((level.to_string(), tag.clone(), abi));
            }
        }
    }
    out
}

/// "pixel_9" from "Pixel 9": avdmanager's id for a device profile.
fn profile_id(model: &str) -> String {
    model.trim().to_lowercase().split_whitespace().collect::<Vec<_>>().join("_")
}

fn plan_avd(env: &Env, n: &NewDevice) -> Result<Plan> {
    let Some(sdk) = device_doctor::android_sdk(env) else { return refuse(crate::phone_net::here("There's no Android SDK on this Mac. Install Android Studio, or set ANDROID_HOME.")) };
    let images = system_images(&sdk);
    let want = n.runtime.as_deref().map(version_word).filter(|w| !w.is_empty());
    let rank = |(api, tag, abi): &(String, String, String)| {
        let tag_rank = ["google_apis_playstore", "google_apis", "default"].iter().position(|t| t == tag).map_or(0, |i| 3 - i);
        (version_key(api), (abi == host_abi()) as u8, tag_rank)
    };
    let picked = images.iter().filter(|(api, _, _)| want.as_ref().is_none_or(|w| api == w)).max_by_key(|i| rank(i));
    let Some((api, tag, abi)) = picked.cloned() else {
        let have: Vec<String> = images.iter().map(|(a, _, _)| format!("android-{a}")).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
        return refuse(match (&n.runtime, have.is_empty()) {
            (_, true) => format!("There's no Android system image in {}. Install one: Android Studio → Settings → Android SDK → SDK Platforms.", sdk.display()),
            (Some(r), false) => format!("There's no Android {r} system image installed. Installed: {}.", have.join(", ")),
            (None, false) => "No Android system image fits.".to_string(),
        });
    };
    let model = n.model.as_deref().map(str::trim).filter(|m| !m.is_empty());
    Ok(Plan {
        kind: Kind::Android,
        model_id: model.map(profile_id),
        model: model.unwrap_or("the default device").to_string(),
        runtime_id: format!("system-images;android-{api};{tag};{abi}"),
        runtime: format!("Android {api} ({tag})"),
    })
}

/// Makes the simulator or AVD `plan` picked, called `name`: its target, a simulator's UDID or the
/// AVD's name.
pub fn create_with(tools: &Tools, plan: &Plan, name: &str) -> Result<String> {
    match plan.kind {
        Kind::Ios => {
            let model = plan.model_id.as_deref().unwrap_or_default();
            let out = call(&tools.env.xcrun, &["simctl", "create", name, model, &plan.runtime_id], CREATE_TIMEOUT)
                .or_else(|e| refuse(format!("simctl couldn't make {name}: {e}")))?;
            let udid = out.trim().lines().last().unwrap_or("").trim().to_string();
            if udid.is_empty() {
                return refuse(format!("simctl made {name} but didn't say its UDID."));
            }
            Ok(udid)
        }
        Kind::Android => {
            let Some(avdmanager) = device_doctor::android_tools(&tools.env).and_then(|t| t.avdmanager) else {
                return refuse("There's no avdmanager: Android Studio → Settings → Android SDK → SDK Tools → Android SDK Command-line Tools (latest).");
            };
            let mut args: Vec<String> = ["create", "avd", "-n", name, "-k", &plan.runtime_id].iter().map(|s| s.to_string()).collect();
            if let Some(id) = &plan.model_id {
                args.extend(["-d".to_string(), id.clone()]);
            }
            // avdmanager asks whether to make a custom hardware profile: no.
            match run_with(&avdmanager, &args, None, CREATE_TIMEOUT, &[], Some(b"no\n")) {
                Ok(o) if o.code == Some(0) => Ok(name.to_string()),
                Ok(o) => refuse(format!("avdmanager couldn't make {name}: {}", one_line(if o.stderr.trim().is_empty() { &o.stdout } else { &o.stderr }, 300))),
                Err(crate::proc::RunError::TimedOut) => refuse(format!("avdmanager took over {CREATE_TIMEOUT} seconds making {name}.")),
                Err(crate::proc::RunError::Spawn(e)) => refuse(format!("avdmanager couldn't start: {e}")),
            }
        }
    }
}

/// Deletes a simulator or AVD the board just made, when its check fails. Best effort.
pub fn discard_with(tools: &Tools, kind: Kind, target: &str) {
    match kind {
        Kind::Ios => {
            let _ = call(&tools.env.xcrun, &["simctl", "delete", target], tools.env.timeout);
        }
        Kind::Android => {
            if let Some(m) = device_doctor::android_tools(&tools.env).and_then(|t| t.avdmanager) {
                let _ = call(&m, &["delete", "avd", "-n", target], tools.env.timeout);
            }
        }
    }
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
    let mut child = spawn(&crate::proc::sh(), &["-c".into(), cmd.clone()], &log, &cmd_env(d)).or_else(|e| refuse(format!("{name}'s start command couldn't start: {e}")))?;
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
    let o = run_with(&crate::proc::sh(), &["-c".into(), cmd.clone()], None, tools.boot_timeout, &cmd_env(d), None);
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
/// and stop only the devices lent to it; status works for any device. A task's stop gives the device
/// back to the pool, and its start borrows again once it gave its devices back (`devreturn`).
pub fn power(app: &App, body: &Value) -> Result<Value> {
    power_with(app, &Tools::real(app), body)
}

pub fn power_with(app: &App, tools: &Tools, body: &Value) -> Result<Value> {
    let action = body_str(body, "action").trim().to_lowercase();
    if !["start", "stop", "restart", "status"].contains(&action.as_str()) {
        return err(400, "Say start, stop, restart or status.");
    }
    if action == "start" || action == "restart" {
        borrow_if_returned(app, body)?;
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
        "stop" => {
            // A phone with no stop command of its own goes back without one.
            let stops = adapter_of(&d).builtin() || filled(app, &d, task.as_ref(), "stop_cmd").is_some() || task.is_none();
            let mut out = if stops { stop_with(app, tools, &d, task.as_ref())? } else { json!({}) };
            if let Some(t) = &task {
                let back = app.db.tx(|| crate::devreturn::give_back(app, t, &name, "its task was done with it", None))?;
                out["returned"] = json!(back);
            }
            out
        }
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

/// The task a device request is for: `task`, else the caller's.
fn task_of(app: &App, body: &Value) -> Result<Option<Row>> {
    match body_str(body, "task").trim() {
        "" => board::task_for_session(app, body["by_session"].as_str()),
        r => match parse_ref_str(r, "task")? {
            Some(id) => Ok(Some(board::get_task(app, id)?)),
            None => err(400, format!("“{r}” isn't a task. Give one like T12.")),
        },
    }
}

/// A start from a task that gave its devices back: it asks for them again and borrows what's free,
/// or hears why none is.
fn borrow_if_returned(app: &App, body: &Value) -> Result<()> {
    let Some(t) = task_of(app, body)? else { return Ok(()) };
    if !crate::devreturn::gave_back(app, t.id())? {
        return Ok(());
    }
    let now = app.db.tx(|| crate::devreturn::borrow_again(app, &t))?;
    if now.is_empty() && !crate::devices::needs(app, &t)?.is_empty() {
        let tb = board::tb_cmd(app);
        let why = crate::devices::blocker(app, &t)?.unwrap_or_else(|| "none is free".into());
        return refuse(format!("{} gave its devices back, and there's none to borrow again yet: {why}. {tb} devices says who has them.", rf("task", t.id())));
    }
    Ok(())
}

/// The task a device request is for (`task`, else the caller's), the devices lent to it, and the
/// device named (`name`, else the one lent to it). `action` is the `tb device` word, for a refusal.
pub(crate) fn target(app: &App, body: &Value, action: &str) -> Result<(Option<Row>, Vec<String>, String)> {
    let task = task_of(app, body)?;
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

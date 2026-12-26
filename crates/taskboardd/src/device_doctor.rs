//! `tb devices doctor`: what the board needs on this Mac before it boots a simulator or an emulator,
//! each check ok or missing with how to fix it. The device adapters run the same check before every
//! boot (`before_boot`): a missing prerequisite refuses the boot with a plain message, and the board
//! raises one alert for each (keyed `device-doctor:<check>`, cleared once the check passes again).
//!
//! - iOS simulators: Xcode's `xcrun simctl`, an installed iOS runtime, and for a device, its simulator
//!   (its target UDID, else a simulator with its name) with that simulator's runtime installed.
//!   Simulator.app (in the selected Xcode) is reported but never stops a boot: `simctl boot` runs a
//!   simulator without it, only with no window to show, and some Xcodes (27.2) don't ship it there.
//! - Android emulators: the SDK (`$ANDROID_HOME`, `$ANDROID_SDK_ROOT`, else `SDK_IN_HOME`) with
//!   its emulator, adb and avdmanager, and for a device, its AVD (named by its target, else its name).
//! - Slim mode: simslim (iOS) and avdslim (Android), bundled in Taskboard.app/Contents/Resources/bin
//!   with `versions.json`; a dev build has no bundle and uses the ones on PATH. They're only needed in
//!   slim mode, so a missing one fails nothing else.
//!
//! Phones and other kinds boot with their own commands, so nothing here applies to them.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use serde::Serialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::proc::run_with;
use crate::util::*;

const XCODE_FIX: &str = "Install Xcode from the App Store (https://apps.apple.com/app/xcode/id497799835), open it once, then run: sudo xcode-select --switch /Applications/Xcode.app/Contents/Developer";
const RUNTIME_FIX: &str = "Install one: xcodebuild -downloadPlatform iOS (or Xcode → Settings → Components)";
const SDK_FIX: &str = "Install Android Studio (https://developer.android.com/studio) with its SDK, or set ANDROID_HOME to the SDK's folder";
const SIMSLIM_URL: &str = "https://github.com/MobAI-App/simslim/releases";
const AVDSLIM_URL: &str = "https://github.com/kdbhalala/avdslim/releases";

/// Where the doctor looks: the real Mac's (`Env::real`), or fake tools in a test.
#[derive(Debug, Clone)]
pub struct Env {
    pub xcrun: PathBuf,
    pub xcode_select: PathBuf,
    /// ANDROID_HOME, ANDROID_SDK_ROOT, ANDROID_AVD_HOME, ANDROID_USER_HOME, ANDROID_SDK_HOME as set.
    pub vars: HashMap<String, String>,
    pub home: Option<PathBuf>,
    /// The app bundle's Resources/bin, where releases put simslim and avdslim.
    pub bundle_bin: Option<PathBuf>,
    /// Where a dev build looks for them: PATH, then the usual install folders.
    pub path_dirs: Vec<PathBuf>,
    pub timeout: f64,
}

const ANDROID_VARS: &[&str] = &["ANDROID_HOME", "ANDROID_SDK_ROOT", "ANDROID_AVD_HOME", "ANDROID_USER_HOME", "ANDROID_SDK_HOME"];

impl Env {
    pub fn real() -> Env {
        let home = dirs::home_dir();
        let mut path_dirs: Vec<PathBuf> = std::env::var_os("PATH").map(|p| std::env::split_paths(&p).collect()).unwrap_or_default();
        let mut usual = vec![PathBuf::from("/opt/homebrew/bin"), PathBuf::from("/usr/local/bin")];
        if let Some(h) = &home {
            usual.insert(0, h.join(".local/bin"));
            usual.push(h.join(".cargo/bin"));
        }
        for d in usual {
            if !path_dirs.contains(&d) {
                path_dirs.push(d);
            }
        }
        Env {
            xcrun: PathBuf::from("/usr/bin/xcrun"),
            xcode_select: PathBuf::from("/usr/bin/xcode-select"),
            vars: ANDROID_VARS.iter().filter_map(|k| std::env::var(k).ok().filter(|v| !v.trim().is_empty()).map(|v| (k.to_string(), v))).collect(),
            home,
            bundle_bin: std::env::current_exe().ok().and_then(|e| e.parent().map(|d| d.join("../Resources/bin"))),
            path_dirs,
            timeout: 30.0,
        }
    }

    fn var(&self, k: &str) -> Option<&str> {
        self.vars.get(k).map(|v| v.trim()).filter(|v| !v.is_empty())
    }

    /// Runs a tool: its stdout when it exits 0.
    fn output(&self, program: &Path, args: &[&str]) -> Option<String> {
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        match run_with(program, &args, None, self.timeout, &[], None) {
            Ok(o) if o.code == Some(0) => Some(o.stdout),
            _ => None,
        }
    }
}

/// One prerequisite: `what` it is, whether it's there (`found`: where, or which version), and when it
/// isn't, how to fix it. A check that isn't `needed` (a slim tool outside slim mode, Simulator.app)
/// fails nothing; its `note` says why it isn't.
#[derive(Debug, Clone, Serialize, PartialEq)]
pub struct Check {
    pub id: String,
    pub what: String,
    pub ok: bool,
    pub found: String,
    pub fix: String,
    pub needed: bool,
    pub note: String,
}

impl Check {
    fn ok(id: impl Into<String>, what: impl Into<String>, found: impl Into<String>) -> Check {
        Check { id: id.into(), what: what.into(), ok: true, found: found.into(), fix: String::new(), needed: true, note: String::new() }
    }
    fn missing(id: impl Into<String>, what: impl Into<String>, fix: impl Into<String>) -> Check {
        Check { id: id.into(), what: what.into(), ok: false, found: String::new(), fix: fix.into(), needed: true, note: String::new() }
    }
    /// Not needed to boot, with why not.
    fn optional(mut self, note: impl Into<String>) -> Check {
        self.needed = false;
        self.note = note.into();
        self
    }
    /// Missing and needed: what stops a boot.
    pub fn fails(&self) -> bool {
        !self.ok && self.needed
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Kind {
    Ios,
    Android,
}

/// The kind the board boots itself, from a device's kind: an iOS simulator or an Android emulator.
pub fn kind_of(d: &Row) -> Option<Kind> {
    match crate::devices::kind_label(&d.st("kind")).as_str() {
        "iOS simulator" => Some(Kind::Ios),
        "Android emulator" => Some(Kind::Android),
        _ => None,
    }
}

fn kind_title(k: Kind) -> &'static str {
    match k {
        Kind::Ios => "iOS simulators",
        Kind::Android => "Android emulators",
    }
}

// ---- iOS ----

/// Xcode's developer folder, when `xcrun simctl` works there.
fn xcode_dir(env: &Env) -> Option<PathBuf> {
    env.output(&env.xcrun, &["simctl", "help"])?;
    let dir = env.output(&env.xcode_select, &["-p"]).map(|s| s.trim().to_string()).filter(|s| !s.is_empty());
    Some(dir.map(PathBuf::from).unwrap_or_default())
}

/// The installed, available iOS runtimes: (identifier, name).
pub fn ios_runtimes(env: &Env) -> Vec<(String, String)> {
    let Some(out) = env.output(&env.xcrun, &["simctl", "list", "runtimes", "--json"]) else { return vec![] };
    let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
    v["runtimes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|r| r["isAvailable"] != false)
        .filter(|r| r["platform"].as_str().map(|p| p == "iOS").unwrap_or_else(|| r["identifier"].as_str().unwrap_or("").contains(".iOS-")))
        .map(|r| (r["identifier"].as_str().unwrap_or("").to_string(), r["name"].as_str().unwrap_or("").to_string()))
        .collect()
}

/// "iOS 17.5" from "com.apple.CoreSimulator.SimRuntime.iOS-17-5".
fn runtime_words(id: &str) -> String {
    let last = id.rsplit('.').next().unwrap_or(id);
    match last.split_once('-') {
        Some((os, ver)) => format!("{os} {}", ver.replace('-', ".")),
        None => last.to_string(),
    }
}

/// Simulator.app, which only shows a booted simulator's window: `simctl boot` runs one without it.
fn simulator_app_check(dev: Option<&Path>) -> Check {
    let app = dev.map(|d| d.join("Applications/Simulator.app")).filter(|a| a.is_dir());
    match app {
        Some(a) => Check::ok("ios-simulator-app", "Simulator.app", a.display().to_string()),
        None => Check::missing("ios-simulator-app", "Simulator.app", XCODE_FIX).optional("simulators boot without it, with no window"),
    }
}

/// What every iOS simulator needs: simctl and an iOS runtime; Simulator.app is reported, not needed.
pub fn ios_checks(env: &Env) -> Vec<Check> {
    let Some(dev) = xcode_dir(env) else {
        return vec![
            Check::missing("ios-simctl", "Xcode's simctl", XCODE_FIX),
            simulator_app_check(None),
            Check::missing("ios-runtime", "An iOS runtime", XCODE_FIX),
        ];
    };
    let mut out = vec![Check::ok("ios-simctl", "Xcode's simctl", dev.display().to_string()), simulator_app_check(Some(&dev))];
    let runtimes = ios_runtimes(env);
    out.push(if runtimes.is_empty() {
        Check::missing("ios-runtime", "An iOS runtime", RUNTIME_FIX)
    } else {
        Check::ok("ios-runtime", "An iOS runtime", runtimes.iter().map(|(_, n)| n.as_str()).collect::<Vec<_>>().join(", "))
    });
    out
}

/// A device's simulator (its target UDID, else one with its name) and that simulator's runtime.
pub fn ios_device_checks(env: &Env, d: &Row) -> Vec<Check> {
    let name = d.st("name");
    let target = d.st("target").trim().to_string();
    let id = format!("ios-simulator:{name}");
    let what = format!("{name}'s simulator");
    let Some(out) = env.output(&env.xcrun, &["simctl", "list", "devices", "--json"]) else {
        return vec![Check::missing(id, what, XCODE_FIX)];
    };
    let v: Value = serde_json::from_str(&out).unwrap_or(Value::Null);
    let sims: Vec<(String, &Value)> = v["devices"].as_object().into_iter().flatten().flat_map(|(rt, l)| l.as_array().into_iter().flatten().map(move |s| (rt.clone(), s))).collect();
    let found = sims.iter().find(|(_, s)| {
        if target.is_empty() {
            s["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(&name))
        } else {
            s["udid"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(&target))
        }
    });
    let Some((runtime, sim)) = found else {
        let which = if target.is_empty() { format!("named {name}") } else { format!("with UDID {target}") };
        return vec![Check::missing(id, what, format!("There's no simulator {which} on this Mac. xcrun simctl list devices lists them; set one with tb device set {name} --target <UDID>"))];
    };
    let sim_name = sim["name"].as_str().unwrap_or("").to_string();
    let words = runtime_words(runtime);
    let mut checks = vec![Check::ok(id, what, format!("{sim_name}, {}", sim["udid"].as_str().unwrap_or("")))];
    let rid = format!("ios-runtime:{name}");
    let rwhat = format!("{name}'s runtime ({words})");
    let installed = ios_runtimes(env).iter().any(|(r, _)| r == runtime);
    checks.push(if sim["isAvailable"] != false && installed {
        Check::ok(rid, rwhat, words)
    } else {
        let ver = words.split_once(' ').map(|(_, v)| v).unwrap_or("");
        Check::missing(rid, rwhat, format!("Install it: xcodebuild -downloadPlatform iOS -buildVersion {ver} (or Xcode → Settings → Components)"))
    });
    checks
}

// ---- Android ----

/// The Android SDK's tools, as found: what an adapter runs.
#[derive(Debug, Clone, PartialEq)]
pub struct AndroidTools {
    pub sdk: PathBuf,
    pub emulator: Option<PathBuf>,
    pub adb: Option<PathBuf>,
    pub avdmanager: Option<PathBuf>,
}

/// Where Android Studio puts the SDK, in the home folder.
pub(crate) const SDK_IN_HOME: &str = if cfg!(windows) {
    "AppData/Local/Android/Sdk"
} else if cfg!(target_os = "linux") {
    "Android/Sdk"
} else {
    "Library/Android/sdk"
};

/// The SDK folder: `$ANDROID_HOME`, then `$ANDROID_SDK_ROOT`, then `SDK_IN_HOME`, the first that exists.
pub fn android_sdk(env: &Env) -> Option<PathBuf> {
    let mut tries: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(|k| env.var(k)).map(PathBuf::from).collect();
    if let Some(h) = &env.home {
        tries.push(h.join(SDK_IN_HOME));
    }
    tries.into_iter().find(|p| p.is_dir())
}

/// The program at `p`: on Windows `p.exe` or `p.bat` too, as the SDK's are there.
pub(crate) fn file(p: PathBuf) -> Option<PathBuf> {
    let named = if cfg!(windows) { vec![p.with_extension("exe"), p.with_extension("bat"), p] } else { vec![p] };
    named.into_iter().find(|p| p.is_file())
}

/// The SDK and its emulator, adb and avdmanager (cmdline-tools/latest, else any cmdline-tools
/// version, else the old tools/bin).
pub fn android_tools(env: &Env) -> Option<AndroidTools> {
    let sdk = android_sdk(env)?;
    let mut avdmanager = file(sdk.join("cmdline-tools/latest/bin/avdmanager"));
    if avdmanager.is_none() {
        let mut versions: Vec<PathBuf> = std::fs::read_dir(sdk.join("cmdline-tools")).into_iter().flatten().flatten().filter_map(|e| file(e.path().join("bin/avdmanager"))).collect();
        versions.sort();
        avdmanager = versions.pop().or_else(|| file(sdk.join("tools/bin/avdmanager")));
    }
    Some(AndroidTools { emulator: file(sdk.join("emulator/emulator")), adb: file(sdk.join("platform-tools/adb")), avdmanager, sdk })
}

/// What every Android emulator needs: the SDK with its emulator, adb and avdmanager.
pub fn android_checks(env: &Env) -> Vec<Check> {
    let Some(t) = android_tools(env) else {
        return ["android-sdk", "android-emulator", "android-adb", "android-avdmanager"]
            .iter()
            .zip(["The Android SDK", "The Android emulator", "adb", "avdmanager"])
            .map(|(id, what)| Check::missing(*id, what, SDK_FIX))
            .collect();
    };
    let sdkmanager = t.sdk.join(if cfg!(windows) { "cmdline-tools/latest/bin/sdkmanager.bat" } else { "cmdline-tools/latest/bin/sdkmanager" });
    let tool = |id: &str, what: &str, p: &Option<PathBuf>, package: &str, studio: &str| match p {
        Some(p) => Check::ok(id, what, p.display().to_string()),
        None => Check::missing(id, what, format!("Install it: {} \"{package}\" (or Android Studio → Settings → Android SDK → SDK Tools → {studio})", sdkmanager.display())),
    };
    vec![
        Check::ok("android-sdk", "The Android SDK", t.sdk.display().to_string()),
        tool("android-emulator", "The Android emulator", &t.emulator, "emulator", "Android Emulator"),
        tool("android-adb", "adb", &t.adb, "platform-tools", "Android SDK Platform-Tools"),
        match &t.avdmanager {
            Some(p) => Check::ok("android-avdmanager", "avdmanager", p.display().to_string()),
            None => Check::missing("android-avdmanager", "avdmanager", "Install it: Android Studio → Settings → Android SDK → SDK Tools → Android SDK Command-line Tools (latest)"),
        },
    ]
}

/// Where AVDs live: `$ANDROID_AVD_HOME`, `$ANDROID_USER_HOME/avd`, `$ANDROID_SDK_HOME/.android/avd`,
/// else ~/.android/avd.
pub(crate) fn avd_home(env: &Env) -> Option<PathBuf> {
    if let Some(d) = env.var("ANDROID_AVD_HOME") {
        return Some(PathBuf::from(d));
    }
    if let Some(d) = env.var("ANDROID_USER_HOME") {
        return Some(PathBuf::from(d).join("avd"));
    }
    if let Some(d) = env.var("ANDROID_SDK_HOME") {
        return Some(PathBuf::from(d).join(".android/avd"));
    }
    env.home.as_ref().map(|h| h.join(".android/avd"))
}

fn is_serial(target: &str) -> bool {
    target.strip_prefix("emulator-").is_some_and(|p| !p.is_empty() && p.chars().all(|c| c.is_ascii_digit()))
}

/// The AVD a device boots: its target when that names an AVD (not an `emulator-<port>` serial),
/// else its name. None when neither is an AVD on this Mac.
pub fn avd_of(env: &Env, d: &Row) -> Option<String> {
    let home = avd_home(env)?;
    let target = d.st("target").trim().to_string();
    let mut tries = vec![];
    if !target.is_empty() && !is_serial(&target) {
        tries.push(target);
    }
    tries.push(d.st("name"));
    tries.into_iter().find(|n| home.join(format!("{n}.ini")).is_file())
}

pub fn android_device_checks(env: &Env, d: &Row) -> Vec<Check> {
    let name = d.st("name");
    let (id, what) = (format!("android-avd:{name}"), format!("{name}'s AVD"));
    vec![match avd_of(env, d) {
        Some(avd) => Check::ok(id, what, avd),
        None => Check::missing(
            id,
            what,
            format!("No AVD on {} is called {name} or its target. Create one in Android Studio's Device Manager (or avdmanager create avd), then tb device set {name} --target <AVD name>", crate::phone_net::HERE),
        ),
    }]
}

// ---- Slim tools ----

/// A slim tool as found: where, which version (the bundle's versions.json, else its `--version`),
/// and whether it came with the app.
#[derive(Debug, Clone, PartialEq)]
pub struct SlimTool {
    pub path: PathBuf,
    pub version: Option<String>,
    pub bundled: bool,
}

pub fn slim_tool(env: &Env, tool: &str) -> Option<SlimTool> {
    if let Some(bin) = &env.bundle_bin {
        if let Some(path) = file(bin.join(tool)) {
            let versions: Value = std::fs::read_to_string(bin.join("versions.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null);
            let version = versions[tool]["version"].as_str().map(str::to_string);
            return Some(SlimTool { path, version, bundled: true });
        }
    }
    let path = env.path_dirs.iter().map(|d| d.join(tool)).find(|p| p.is_file())?;
    let version = env.output(&path, &["--version"]).and_then(|s| s.lines().next().map(|l| l.trim().to_string())).filter(|l| !l.is_empty());
    Some(SlimTool { path, version, bundled: false })
}

/// simslim for iOS, avdslim for Android; `needed` in slim mode.
pub fn slim_check(env: &Env, kind: Kind, needed: bool) -> Check {
    let (tool, url) = match kind {
        Kind::Ios => ("simslim", SIMSLIM_URL),
        Kind::Android => ("avdslim", AVDSLIM_URL),
    };
    let (id, what) = (format!("slim-{tool}"), format!("{tool} (slim mode)"));
    let mut c = match slim_tool(env, tool) {
        Some(t) => {
            let ver = t.version.unwrap_or_else(|| "version unknown".into());
            let from = if t.bundled { "bundled".to_string() } else { format!("on PATH: {}", t.path.display()) };
            Check::ok(id, what, format!("{ver}, {from}"))
        }
        None => Check::missing(id, what, format!("Reinstall Taskboard: each release bundles it. A dev build uses the one on PATH: {url}")),
    };
    if !needed {
        c = c.optional("only slim mode needs it");
    }
    c
}

// ---- Putting it together ----

pub fn kind_checks(env: &Env, kind: Kind) -> Vec<Check> {
    match kind {
        Kind::Ios => ios_checks(env),
        Kind::Android => android_checks(env),
    }
}

fn device_checks(env: &Env, kind: Kind, d: &Row) -> Vec<Check> {
    match kind {
        Kind::Ios => ios_device_checks(env, d),
        Kind::Android => android_device_checks(env, d),
    }
}

/// Everything booting `d` needs, `slim` for slim mode. Empty for a kind the board doesn't boot.
pub fn check_device(env: &Env, d: &Row, slim: bool) -> Vec<Check> {
    let Some(kind) = kind_of(d) else { return vec![] };
    let mut out = kind_checks(env, kind);
    out.extend(device_checks(env, kind, d));
    out.push(slim_check(env, kind, slim));
    out
}

/// "Can't boot sim-a: Simulator.app is missing (install Xcode …)." for the checks that fail.
pub fn refusal(dev: &str, checks: &[Check]) -> Option<String> {
    let failed: Vec<String> = checks.iter().filter(|c| c.fails()).map(|c| format!("{} is missing ({})", c.what, c.fix)).collect();
    (!failed.is_empty()).then(|| format!("Can't boot {dev}: {}. tb devices doctor {dev} checks it again.", failed.join("; ")))
}

const ALERT_PREFIX: &str = "device-doctor:";

/// Clears the alerts of the checks `done` says no longer stop a boot.
fn clear_passed(app: &App, checks: &[Check], done: impl Fn(&Check) -> bool) -> Result<()> {
    let up: Vec<String> = crate::dispatch::alerts(app).iter().filter_map(|a| a["key"].as_str().map(str::to_string)).filter(|k| k.starts_with(ALERT_PREFIX)).collect();
    for c in checks.iter().filter(|c| done(c)) {
        let key = format!("{ALERT_PREFIX}{}", c.id);
        if up.contains(&key) {
            crate::dispatch::clear_alert_key(app, &key)?;
        }
    }
    Ok(())
}

/// The check the adapters run before every boot of `d`: Ok when it may boot; otherwise a 409 saying
/// what's missing and how to fix it, with one alert raised for each missing prerequisite.
pub fn before_boot(app: &App, d: &Row, slim: bool) -> Result<()> {
    before_boot_with(app, &Env::real(), d, slim)
}

pub fn before_boot_with(app: &App, env: &Env, d: &Row, slim: bool) -> Result<()> {
    let checks = check_device(env, d, slim);
    // These checks are this boot's own (slim or not), so one that doesn't fail it is settled.
    clear_passed(app, &checks, |c| !c.fails())?;
    let dev = d.st("name");
    let Some(msg) = refusal(&dev, &checks) else { return Ok(()) };
    for c in checks.iter().filter(|c| c.fails()) {
        let text = format!("Can't boot {dev}: {} is missing. {}", c.what, c.fix);
        crate::dispatch::add_alert_keyed_with(app, &text, None, None, &format!("{ALERT_PREFIX}{}", c.id), json!({"title": format!("{} is missing", c.what), "detail": c.fix}))?;
    }
    err(409, msg)
}

fn group(title: String, checks: Vec<Check>) -> Value {
    json!({"title": title, "checks": checks})
}

/// The doctor's report: for one device (`name`), or every simulator and emulator kind in the pool
/// and each such device. `ok` is false when a needed check is missing.
pub fn report_with(app: &App, env: &Env, name: Option<&str>) -> Result<Value> {
    let devices = match name {
        Some(n) => {
            let n = n.trim().to_lowercase();
            match app.db.q1("SELECT * FROM devices WHERE name = ?", crate::p![n])? {
                Some(d) => vec![d],
                None => return err(404, format!("There's no device called {n}. tb devices lists the pool.")),
            }
        }
        None => crate::devices::pool(app)?,
    };
    let mut groups = vec![];
    let mut skipped = vec![];
    let mut all: Vec<Check> = vec![];
    for kind in [Kind::Ios, Kind::Android] {
        let mine: Vec<&Row> = devices.iter().filter(|d| kind_of(d) == Some(kind)).collect();
        if mine.is_empty() {
            continue;
        }
        let mut checks = kind_checks(env, kind);
        checks.push(slim_check(env, kind, false));
        all.extend(checks.iter().cloned());
        groups.push(group(kind_title(kind).to_string(), checks));
        for d in mine {
            let checks = device_checks(env, kind, d);
            all.extend(checks.iter().cloned());
            groups.push(group(crate::devices::label(d), checks));
        }
    }
    for d in devices.iter().filter(|d| kind_of(d).is_none()) {
        skipped.push(crate::devices::label(d));
    }
    // The report checks slim tools as not needed, so only a passing check clears its alert here.
    clear_passed(app, &all, |c| c.ok)?;
    Ok(json!({"ok": !all.iter().any(Check::fails), "groups": groups, "skipped": skipped}))
}

/// `/device-doctor[/<name>]`.
pub fn route(app: &App, method: &str, rest: &[&str]) -> Result<Value> {
    match (method, rest) {
        ("GET", []) => report_with(app, &Env::real(), None),
        ("GET", [name]) => report_with(app, &Env::real(), Some(name)),
        _ => err(404, "There's nothing at that address."),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn exe(path: &Path, body: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, format!("#!/bin/sh\n{body}\n")).unwrap();
        crate::proc::make_runnable(path).unwrap();
    }

    const RUNTIMES: &str = r#"{"runtimes": [{"identifier": "com.apple.CoreSimulator.SimRuntime.iOS-17-5", "name": "iOS 17.5", "platform": "iOS", "isAvailable": true},
        {"identifier": "com.apple.CoreSimulator.SimRuntime.watchOS-10-5", "name": "watchOS 10.5", "platform": "watchOS", "isAvailable": true}]}"#;
    const DEVICES: &str = r#"{"devices": {
        "com.apple.CoreSimulator.SimRuntime.iOS-17-5": [{"udid": "AAAA-1111", "name": "iPhone 15", "isAvailable": true}],
        "com.apple.CoreSimulator.SimRuntime.iOS-16-4": [{"udid": "BBBB-2222", "name": "sim-old", "isAvailable": false, "availabilityError": "runtime profile not found"}]}}"#;

    /// A fake Mac in `dir`: Xcode with simctl answering `runtimes` and `devices`, and nothing for Android.
    fn fake(dir: &Path, runtimes: &str) -> Env {
        let dev = dir.join("Xcode.app/Contents/Developer");
        std::fs::create_dir_all(dev.join("Applications/Simulator.app")).unwrap();
        std::fs::write(dir.join("runtimes.json"), runtimes).unwrap();
        std::fs::write(dir.join("devices.json"), DEVICES).unwrap();
        let d = crate::proc::sh_path(dir);
        exe(
            &dir.join("bin/xcrun"),
            &format!("case \"$*\" in\n  'simctl help') exit 0 ;;\n  'simctl list runtimes --json') cat {d}/runtimes.json ;;\n  'simctl list devices --json') cat {d}/devices.json ;;\n  *) exit 1 ;;\nesac"),
        );
        exe(&dir.join("bin/xcode-select"), &format!("echo {}", crate::proc::sh_path(&dev)));
        Env {
            xcrun: dir.join("bin/xcrun"),
            xcode_select: dir.join("bin/xcode-select"),
            vars: HashMap::new(),
            home: Some(dir.join("home")),
            bundle_bin: Some(dir.join("Taskboard.app/Contents/Resources/bin")),
            path_dirs: vec![dir.join("path")],
            timeout: 10.0,
        }
    }

    fn dev(name: &str, kind: &str, target: &str) -> Row {
        json!({"name": name, "kind": kind, "target": target}).as_object().unwrap().clone()
    }

    fn by_id<'a>(checks: &'a [Check], id: &str) -> &'a Check {
        checks.iter().find(|c| c.id == id).unwrap_or_else(|| panic!("no {id} in {checks:?}"))
    }

    #[test]
    fn ios_with_xcode_and_a_runtime_passes() {
        let tmp = tempfile::tempdir().unwrap();
        let env = fake(tmp.path(), RUNTIMES);
        let checks = check_device(&env, &dev("sim-a", "ios", "AAAA-1111"), false);
        assert!(checks.iter().all(|c| !c.fails()), "{checks:?}");
        assert!(by_id(&checks, "ios-simulator-app").found.replace('\\', "/").ends_with("Developer/Applications/Simulator.app"));
        assert_eq!(by_id(&checks, "ios-runtime").found, "iOS 17.5", "watchOS isn't an iOS runtime");
        assert_eq!(by_id(&checks, "ios-simulator:sim-a").found, "iPhone 15, AAAA-1111");
        assert_eq!(by_id(&checks, "ios-runtime:sim-a").found, "iOS 17.5");
        let slim = by_id(&checks, "slim-simslim");
        assert!(!slim.ok && !slim.needed, "simslim isn't there, but only slim mode needs it");
    }

    #[test]
    fn a_simulator_is_found_by_name_when_it_has_no_target() {
        let tmp = tempfile::tempdir().unwrap();
        let env = fake(tmp.path(), RUNTIMES);
        assert!(by_id(&ios_device_checks(&env, &dev("iphone 15", "ios", "")), "ios-simulator:iphone 15").ok);
        let gone = ios_device_checks(&env, &dev("sim-z", "ios", "ZZZZ"));
        assert!(gone[0].fails() && gone[0].fix.contains("tb device set sim-z --target"), "{gone:?}");
    }

    #[test]
    fn a_simulator_whose_runtime_is_gone_says_which_to_install() {
        let tmp = tempfile::tempdir().unwrap();
        let env = fake(tmp.path(), RUNTIMES);
        let c = ios_device_checks(&env, &dev("sim-old", "simulator", "BBBB-2222"));
        let rt = by_id(&c, "ios-runtime:sim-old");
        assert_eq!(rt.what, "sim-old's runtime (iOS 16.4)");
        assert!(rt.fails() && rt.fix.contains("xcodebuild -downloadPlatform iOS -buildVersion 16.4"), "{rt:?}");
    }

    #[test]
    fn no_xcode_fails_every_ios_check_with_the_install_link() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = fake(tmp.path(), RUNTIMES);
        env.xcrun = tmp.path().join("bin/missing-xcrun");
        let checks = ios_checks(&env);
        assert_eq!(checks.len(), 3);
        assert!(checks.iter().all(|c| !c.ok && c.fix.contains("apps.apple.com")), "{checks:?}");
        assert!(by_id(&checks, "ios-simctl").fails() && by_id(&checks, "ios-runtime").fails());
        assert!(!by_id(&checks, "ios-simulator-app").fails(), "simctl failing is what stops the boot, not Simulator.app");
    }

    #[test]
    fn no_runtime_says_how_to_download_one() {
        let tmp = tempfile::tempdir().unwrap();
        let env = fake(tmp.path(), r#"{"runtimes": []}"#);
        let rt = by_id(&ios_checks(&env), "ios-runtime").clone();
        assert!(rt.fails() && rt.fix.contains("xcodebuild -downloadPlatform iOS"));
    }

    fn android_sdk_at(sdk: &Path, with_adb: bool) {
        exe(&sdk.join("emulator/emulator"), "exit 0");
        if with_adb {
            exe(&sdk.join("platform-tools/adb"), "exit 0");
        }
        exe(&sdk.join("cmdline-tools/12.0/bin/avdmanager"), "exit 0");
    }

    #[test]
    fn android_finds_the_sdk_from_android_home_and_records_the_paths() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = fake(tmp.path(), RUNTIMES);
        let sdk = tmp.path().join("sdk");
        android_sdk_at(&sdk, true);
        env.vars.insert("ANDROID_HOME".into(), sdk.display().to_string());
        let t = android_tools(&env).unwrap();
        assert_eq!((t.emulator.unwrap(), t.adb.unwrap(), t.avdmanager.unwrap()), (sdk.join("emulator/emulator"), sdk.join("platform-tools/adb"), sdk.join("cmdline-tools/12.0/bin/avdmanager")));
        assert!(android_checks(&env).iter().all(|c| c.ok));
    }

    #[test]
    fn android_falls_back_to_the_usual_sdk_and_names_what_is_missing() {
        let tmp = tempfile::tempdir().unwrap();
        let mut env = fake(tmp.path(), RUNTIMES);
        env.vars.insert("ANDROID_HOME".into(), tmp.path().join("nowhere").display().to_string());
        let sdk = tmp.path().join("home").join(SDK_IN_HOME);
        android_sdk_at(&sdk, false);
        let checks = android_checks(&env);
        assert_eq!(by_id(&checks, "android-sdk").found, sdk.display().to_string());
        let adb = by_id(&checks, "android-adb");
        assert!(adb.fails() && adb.fix.contains(if cfg!(windows) { "sdkmanager.bat \"platform-tools\"" } else { "sdkmanager \"platform-tools\"" }), "{adb:?}");

        env.home = Some(tmp.path().join("nobody"));
        let none = android_checks(&env);
        assert!(none.iter().all(|c| c.fails() && c.fix.contains("developer.android.com/studio")), "{none:?}");
    }

    #[test]
    fn an_avd_is_named_by_the_target_or_the_device_name() {
        let tmp = tempfile::tempdir().unwrap();
        let env = fake(tmp.path(), RUNTIMES);
        let avds = tmp.path().join("home/.android/avd");
        std::fs::create_dir_all(&avds).unwrap();
        std::fs::write(avds.join("Pixel_7_API_34.ini"), "").unwrap();
        std::fs::write(avds.join("pixel-b.ini"), "").unwrap();
        assert_eq!(avd_of(&env, &dev("pixel-a", "android", "Pixel_7_API_34")).as_deref(), Some("Pixel_7_API_34"));
        assert_eq!(avd_of(&env, &dev("pixel-b", "android", "emulator-5554")).as_deref(), Some("pixel-b"), "a serial isn't an AVD name");
        let c = android_device_checks(&env, &dev("pixel-c", "android", ""));
        assert!(c[0].fails() && c[0].fix.contains("tb device set pixel-c --target"), "{c:?}");

        let mut env = env;
        env.vars.insert("ANDROID_AVD_HOME".into(), tmp.path().join("elsewhere").display().to_string());
        assert_eq!(avd_of(&env, &dev("pixel-b", "android", "")), None);
    }

    #[test]
    fn slim_tools_come_from_the_bundle_with_their_version_else_from_path() {
        let tmp = tempfile::tempdir().unwrap();
        let env = fake(tmp.path(), RUNTIMES);
        let bin = env.bundle_bin.clone().unwrap();
        exe(&bin.join("simslim"), "echo wrong");
        std::fs::write(bin.join("versions.json"), r#"{"simslim": {"version": "v0.15.0"}, "avdslim": {"version": "v1.2.0"}}"#).unwrap();
        exe(&tmp.path().join("path/avdslim"), "echo 'avdslim 1.3.0'");
        assert_eq!(slim_tool(&env, "simslim"), Some(SlimTool { path: bin.join("simslim"), version: Some("v0.15.0".into()), bundled: true }));
        let avd = slim_check(&env, Kind::Android, true);
        assert!(avd.ok && avd.needed && avd.found.starts_with("avdslim 1.3.0, on PATH: "), "{avd:?}");

        std::fs::remove_file(tmp.path().join("path/avdslim")).unwrap();
        let gone = slim_check(&env, Kind::Android, true);
        assert!(gone.fails() && gone.fix.contains(AVDSLIM_URL));
    }

    #[test]
    fn a_phone_needs_nothing_from_the_doctor() {
        let tmp = tempfile::tempdir().unwrap();
        assert!(check_device(&fake(tmp.path(), RUNTIMES), &dev("my-phone", "device", ""), true).is_empty());
    }

    fn board(dir: &Path) -> std::sync::Arc<App> {
        App::for_tests(crate::config::Config::for_tests(dir))
    }

    fn doctor_alerts(app: &App) -> Vec<String> {
        crate::dispatch::alerts(app).iter().filter_map(|a| a["key"].as_str()).filter(|k| k.starts_with(ALERT_PREFIX)).map(str::to_string).collect()
    }

    #[test]
    fn a_boot_refuses_plainly_and_raises_one_alert_per_missing_prerequisite() {
        let tmp = tempfile::tempdir().unwrap();
        let app = board(&tmp.path().join("data"));
        let mut env = fake(tmp.path(), r#"{"runtimes": []}"#);
        env.timeout = 10.0;
        let d = dev("pixel-a", "android", "");

        let e = before_boot_with(&app, &env, &d, true).unwrap_err();
        assert_eq!(e.status, 409);
        assert!(e.message.starts_with("Can't boot pixel-a: The Android SDK is missing (Install Android Studio"), "{}", e.message);
        assert!(e.message.contains("avdslim (slim mode) is missing"), "slim mode needs avdslim: {}", e.message);
        let mut keys = doctor_alerts(&app);
        keys.sort();
        assert_eq!(
            keys,
            ["android-adb", "android-avd:pixel-a", "android-avdmanager", "android-emulator", "android-sdk", "slim-avdslim"].map(|k| format!("{ALERT_PREFIX}{k}"))
        );

        // A second refused boot raises nothing new.
        let _ = before_boot_with(&app, &env, &d, true);
        assert_eq!(doctor_alerts(&app).len(), 6);

        // Once it's all there, the boot goes ahead and the alerts clear.
        let sdk = tmp.path().join("home").join(SDK_IN_HOME);
        android_sdk_at(&sdk, true);
        let avds = tmp.path().join("home/.android/avd");
        std::fs::create_dir_all(&avds).unwrap();
        std::fs::write(avds.join("pixel-a.ini"), "").unwrap();
        exe(&tmp.path().join("path/avdslim"), "echo 1.0");
        before_boot_with(&app, &env, &d, true).unwrap();
        assert!(doctor_alerts(&app).is_empty());
    }

    #[test]
    fn an_xcode_without_simulator_app_still_boots_and_clears_its_old_alert() {
        let tmp = tempfile::tempdir().unwrap();
        let app = board(&tmp.path().join("data"));
        let env = fake(tmp.path(), RUNTIMES);
        // Xcode 27.2 has no Developer/Applications/Simulator.app; simctl boots the simulator headless.
        std::fs::remove_dir_all(tmp.path().join("Xcode.app/Contents/Developer/Applications")).unwrap();
        let checks = ios_checks(&env);
        let sim_app = by_id(&checks, "ios-simulator-app");
        assert!(!sim_app.ok && !sim_app.needed && !sim_app.fails(), "{sim_app:?}");
        assert_eq!(sim_app.note, "simulators boot without it, with no window");

        // A board that refused a boot for it before still holds the alert; the next boot clears it.
        let key = format!("{ALERT_PREFIX}ios-simulator-app");
        crate::dispatch::add_alert_keyed_with(&app, "Can't boot sim-a: Simulator.app is missing.", None, None, &key, json!({})).unwrap();
        before_boot_with(&app, &env, &dev("sim-a", "ios", "AAAA-1111"), false).unwrap();
        assert!(doctor_alerts(&app).is_empty(), "{:?}", doctor_alerts(&app));
        app.db.insert("devices", crate::fields!["name" => "sim-a", "kind" => "ios", "target" => "AAAA-1111", "tags" => "[]"]).unwrap();
        assert_eq!(report_with(&app, &env, None).unwrap()["ok"], true);
    }

    #[test]
    fn outside_slim_mode_a_missing_slim_tool_doesnt_stop_a_boot() {
        let tmp = tempfile::tempdir().unwrap();
        let app = board(&tmp.path().join("data"));
        let env = fake(tmp.path(), RUNTIMES);
        before_boot_with(&app, &env, &dev("sim-a", "ios", "AAAA-1111"), false).unwrap();
        assert!(before_boot_with(&app, &env, &dev("sim-a", "ios", "AAAA-1111"), true).unwrap_err().message.contains("simslim (slim mode) is missing"));
    }

    #[test]
    fn the_report_covers_each_kind_in_the_pool_and_each_device() {
        let tmp = tempfile::tempdir().unwrap();
        let app = board(&tmp.path().join("data"));
        let env = fake(tmp.path(), RUNTIMES);
        for (name, kind, target) in [("sim-a", "ios", "AAAA-1111"), ("my-phone", "device", ""), ("sim-b", "ios", "")] {
            app.db.insert("devices", crate::fields!["name" => name, "kind" => kind, "target" => target, "tags" => "[]"]).unwrap();
        }
        let r = report_with(&app, &env, None).unwrap();
        let titles: Vec<&str> = r["groups"].as_array().unwrap().iter().map(|g| g["title"].as_str().unwrap()).collect();
        assert_eq!(titles, ["iOS simulators", "sim-a (iOS simulator, AAAA-1111)", "sim-b (iOS simulator)"]);
        assert_eq!(r["skipped"], json!(["my-phone (Phone or tablet)"]));
        assert_eq!(r["ok"], false, "sim-b has no simulator");

        let one = report_with(&app, &env, Some("sim-a")).unwrap();
        assert_eq!(one["ok"], true);
        assert_eq!(one["groups"].as_array().unwrap().len(), 2);
        assert_eq!(report_with(&app, &env, Some("nope")).unwrap_err().status, 404);
    }
}

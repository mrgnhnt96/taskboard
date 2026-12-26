//! Built-in focus for an iOS simulator or an Android emulator that has a target, used when neither the
//! device nor `[devices] focus` gives a command (the Python board needed no setup for these):
//!
//! - iOS: the target is a simulator UDID. Its name comes from `xcrun simctl list devices --json`, and the
//!   Simulator window whose title starts with "<name> – " is raised. With no such window, Simulator is
//!   opened on that UDID and the raise is tried again. A booted simulator that still has no window
//!   means Simulator is stuck drawing none (#1360): the board quits it (TERM, then KILL, when it
//!   ignores the quit), opens it again on the UDID and tries once more. Booted simulators keep running
//!   while Simulator is down. `tb device start` runs the same steps, only looking, after a boot.
//! - Android: the target is `emulator-<port>`, and the `qemu-system…` window whose title ends with
//!   ":<port>" is raised.
//!
//! Windows are raised through System Events, which needs the Accessibility permission.

use std::path::{Path, PathBuf};
use std::time::Duration;

use serde_json::Value;

use crate::proc::{run_with, RunError};

#[derive(Debug, PartialEq)]
pub enum Builtin {
    Ios,
    Android,
}

/// The built-in focus for a device's kind and target: an iOS simulator with a UDID, or an Android
/// emulator with an `emulator-<port>` target.
pub fn builtin_for(kind: &str, target: &str) -> Option<Builtin> {
    if target.trim().is_empty() {
        return None;
    }
    builtin_kind(kind)
}

/// Whether a kind is an iOS simulator or an Android emulator, whatever its target.
pub fn builtin_kind(kind: &str) -> Option<Builtin> {
    match crate::devices::kind_label(kind).as_str() {
        "iOS simulator" => Some(Builtin::Ios),
        "Android emulator" => Some(Builtin::Android),
        _ => None,
    }
}

/// The tools that look at and drive Mac apps: osascript (System Events and quitting Simulator), and
/// pgrep and pkill for a Simulator that won't quit. Tests point them at fakes.
#[derive(Debug, Clone)]
pub struct WindowTools {
    pub osascript: PathBuf,
    pub pgrep: PathBuf,
    pub pkill: PathBuf,
}

impl WindowTools {
    pub fn real() -> WindowTools {
        WindowTools::under(Path::new("/usr/bin"))
    }

    /// The three tools in one folder.
    pub fn under(dir: &Path) -> WindowTools {
        WindowTools { osascript: dir.join("osascript"), pgrep: dir.join("pgrep"), pkill: dir.join("pkill") }
    }
}

/// Everything a built-in focus runs.
#[derive(Debug, Clone)]
pub struct Mac {
    pub xcrun: PathBuf,
    pub open: PathBuf,
    pub windows: WindowTools,
    /// The pause between looks for a window, and while Simulator quits.
    pub tick: Duration,
    pub timeout: f64,
}

impl Mac {
    pub fn real(timeout: f64) -> Mac {
        Mac { xcrun: PathBuf::from("/usr/bin/xcrun"), open: PathBuf::from("/usr/bin/open"), windows: WindowTools::real(), tick: Duration::from_secs(1), timeout }
    }
}

/// Looks after Simulator opens on a UDID, and after it relaunches (it starts slower then).
const OPEN_TICKS: u32 = 5;
const RELAUNCH_TICKS: u32 = 15;
/// Looks while Simulator quits, after each of the quit, TERM and KILL.
const QUIT_TICKS: u32 = 5;

/// Raises the device's window. The error is a sentence for whoever asked.
pub fn focus(name: &str, kind: &str, target: &str, timeout: f64) -> Result<(), String> {
    focus_with(&Mac::real(timeout), name, kind, target)
}

pub fn focus_with(mac: &Mac, name: &str, kind: &str, target: &str) -> Result<(), String> {
    match builtin_for(kind, target) {
        Some(Builtin::Ios) => ios_window(mac, name, target.trim(), true).map(|_| ()),
        Some(Builtin::Android) => focus_android(mac, name, target.trim()),
        None => Err(format!("The board can't find a window for {name}.")),
    }
}

/// How a simulator's window came up.
#[derive(Debug, PartialEq)]
pub enum Shown {
    /// It was there.
    Already,
    /// Opening Simulator on the UDID brought it.
    Opened,
    /// Simulator drew none until the board relaunched it.
    Relaunched,
}

/// Makes sure Simulator shows the window of the simulator `udid`, raising it when `raise` (else only
/// looking): opens Simulator on the UDID when there's none, and relaunches Simulator when the
/// simulator is booted and still has none.
pub fn ios_window(mac: &Mac, name: &str, udid: &str, raise: bool) -> Result<Shown, String> {
    let Some((sim, _)) = sim_state(mac, udid) else { return Err(format!("{name}'s simulator isn't on this Mac.")) };
    let title = format!("starts with \"{}\"", quoted(&format!("{sim} – ")));
    let script = window_script("name is \"Simulator\"", &title, raise);
    if look(mac, name, &script)? {
        return Ok(Shown::Already);
    }
    open_on(mac, udid);
    if wait_for(mac, name, &script, OPEN_TICKS)? {
        return Ok(Shown::Opened);
    }
    if sim_state(mac, udid).is_none_or(|(_, state)| state != "Booted") {
        return Err(format!("{name} isn't booted, and Simulator didn't boot it. tb device start {name} boots it."));
    }
    crate::progress::stage(&format!("Simulator shows no window for {name}, so the board is relaunching Simulator"));
    relaunch(mac)?;
    open_on(mac, udid);
    if wait_for(mac, name, &script, RELAUNCH_TICKS)? {
        return Ok(Shown::Relaunched);
    }
    Err(format!("{name} is booted, but Simulator didn't open its window, even after the board relaunched Simulator."))
}

/// The simulator's name and state, asked of simctl.
fn sim_state(mac: &Mac, udid: &str) -> Option<(String, String)> {
    match run_with(&mac.xcrun, &args(&["simctl", "list", "devices", "--json"]), None, mac.timeout, &[], None) {
        Ok(o) if o.code == Some(0) => sim_entry(&o.stdout, udid),
        _ => None,
    }
}

fn open_on(mac: &Mac, udid: &str) {
    let _ = run_with(&mac.open, &args(&["-a", "Simulator", "--args", "-CurrentDeviceUDID", udid]), None, mac.timeout, &[], None);
}

/// Looks up to `ticks` times, a tick apart, for the window.
fn wait_for(mac: &Mac, name: &str, script: &str, ticks: u32) -> Result<bool, String> {
    for _ in 0..ticks {
        std::thread::sleep(mac.tick);
        if look(mac, name, script)? {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Quits Simulator, then TERMs and KILLs it when it won't go, and waits until it's gone.
fn relaunch(mac: &Mac) -> Result<(), String> {
    let w = &mac.windows;
    let quit = "if application \"Simulator\" is running then tell application \"Simulator\" to quit";
    let _ = run_with(&w.osascript, &args(&["-e", quit]), None, mac.timeout, &[], None);
    for signal in [None, Some("-TERM"), Some("-KILL")] {
        if let Some(sig) = signal {
            let _ = run_with(&w.pkill, &args(&[sig, "-x", "Simulator"]), None, mac.timeout, &[], None);
        }
        for _ in 0..QUIT_TICKS {
            if !simulator_running(mac) {
                return Ok(());
            }
            std::thread::sleep(mac.tick);
        }
    }
    if simulator_running(mac) {
        return Err("Simulator shows no windows and won't quit, even when killed, so the board can't relaunch it.".into());
    }
    Ok(())
}

fn simulator_running(mac: &Mac) -> bool {
    matches!(run_with(&mac.windows.pgrep, &args(&["-x", "Simulator"]), None, mac.timeout, &[], None), Ok(o) if o.code == Some(0))
}

fn focus_android(mac: &Mac, name: &str, target: &str) -> Result<(), String> {
    let Some(port) = emulator_port(target) else { return Err(format!("The board can't find a window for {name}.")) };
    let script = raise_script("name starts with \"qemu-system\"", &format!("ends with \":{port}\""));
    if look(mac, name, &script)? {
        return Ok(());
    }
    Err(format!("{name} isn't running."))
}

/// Runs a window script: true when it found (and raised) a window, false when it found none.
fn look(mac: &Mac, name: &str, script: &str) -> Result<bool, String> {
    let timeout = mac.timeout;
    match run_with(&mac.windows.osascript, &args(&["-e", script]), None, timeout, &[], None) {
        Ok(o) if o.code == Some(0) => Ok(o.stdout.trim() == "ok"),
        Ok(o) => Err(osascript_error(name, &o.stderr)),
        Err(RunError::TimedOut) => Err(format!("Raising {name}'s window took over {timeout} seconds.")),
        Err(RunError::Spawn(_)) if cfg!(target_os = "linux") => Err(format!("On Linux the board can't bring {name}'s window to the front: switch to it yourself.")),
        Err(RunError::Spawn(e)) => Err(format!("The board can't find a window for {name}: {e}.")),
    }
}

/// What a failed raise means: no Accessibility permission, or a window that couldn't be found.
pub fn osascript_error(name: &str, stderr: &str) -> String {
    let low = stderr.to_lowercase();
    if low.contains("assistive access") || low.contains("-1719") || low.contains("-25211") || low.contains("not allowed to send keystrokes") {
        return format!(
            "Taskboard needs the Accessibility permission to raise {name}'s window. Grant it in System Settings › Privacy & Security › Accessibility."
        );
    }
    let said = crate::util::one_line(stderr, 200);
    if said.is_empty() {
        format!("The board can't find a window for {name}.")
    } else {
        format!("The board can't find a window for {name}: {said}")
    }
}

/// An AppleScript that raises the first window, in the processes `procs` picks, whose name matches
/// `title` (both System Events conditions), and prints "ok", or "none" when there's no such window.
pub fn raise_script(procs: &str, title: &str) -> String {
    window_script(procs, title, true)
}

/// The same script, raising the window only when `raise`.
fn window_script(procs: &str, title: &str, raise: bool) -> String {
    let act = if raise { "perform action \"AXRaise\" of w\nset frontmost of p to true\n" } else { "" };
    format!(
        "tell application \"System Events\"\n\
         repeat with p in (every process whose {procs})\n\
         repeat with w in (windows of p)\n\
         if name of w {title} then\n\
         {act}\
         return \"ok\"\n\
         end if\n\
         end repeat\n\
         end repeat\n\
         end tell\n\
         return \"none\""
    )
}

/// A string as it goes between AppleScript quotes.
fn quoted(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

/// The simulator's name for a UDID, from `xcrun simctl list devices --json`.
pub fn sim_name(json: &str, udid: &str) -> Option<String> {
    sim_entry(json, udid).map(|(name, _)| name)
}

/// The simulator's name and state ("Booted", "Shutdown", …) for a UDID.
fn sim_entry(json: &str, udid: &str) -> Option<(String, String)> {
    let v: Value = serde_json::from_str(json).ok()?;
    let d = v["devices"].as_object()?.values().filter_map(|l| l.as_array()).flatten().find(|d| d["udid"].as_str().is_some_and(|u| u.eq_ignore_ascii_case(udid)))?;
    Some((d["name"].as_str()?.to_string(), d["state"].as_str().unwrap_or_default().to_string()))
}

/// The console port in an `emulator-<port>` target.
pub fn emulator_port(target: &str) -> Option<u16> {
    target.trim().strip_prefix("emulator-")?.parse().ok()
}

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_simulator_or_an_emulator_with_a_target_has_a_built_in_focus() {
        assert_eq!(builtin_for("ios", "A1B2-UDID"), Some(Builtin::Ios));
        assert_eq!(builtin_for("simulator", "A1B2-UDID"), Some(Builtin::Ios));
        assert_eq!(builtin_for("android", "emulator-5554"), Some(Builtin::Android));
        assert_eq!(builtin_for("android", ""), None, "no target, nothing to find");
        assert_eq!(builtin_for("device", "R58M"), None, "a real phone has no window to raise");
        assert_eq!(builtin_for("", "emulator-5554"), None);
    }

    #[test]
    fn it_finds_the_simulator_s_name_and_the_emulator_s_port() {
        let json = r#"{"devices": {"com.apple.CoreSimulator.SimRuntime.iOS-17-5": [
            {"udid": "AAAA", "name": "iPhone 15", "state": "Booted"},
            {"udid": "BBBB", "name": "iPad \"Air\"", "state": "Shutdown"}]}}"#;
        assert_eq!(sim_name(json, "aaaa").as_deref(), Some("iPhone 15"));
        assert_eq!(sim_name(json, "BBBB").as_deref(), Some("iPad \"Air\""));
        assert_eq!(sim_name(json, "CCCC"), None);
        assert_eq!(sim_name("not json", "AAAA"), None);
        assert_eq!(emulator_port("emulator-5554"), Some(5554));
        assert_eq!(emulator_port("R58M123"), None);
    }

    #[test]
    fn the_raise_script_matches_the_window_and_quotes_the_name() {
        let s = raise_script("name is \"Simulator\"", &format!("starts with \"{}\"", quoted("iPad \"Air\" – ")));
        assert!(s.contains("every process whose name is \"Simulator\""), "{s}");
        assert!(s.contains("if name of w starts with \"iPad \\\"Air\\\" – \" then"), "{s}");
        assert!(s.contains("perform action \"AXRaise\" of w"));
        assert!(s.ends_with("return \"none\""));
        let look = window_script("name is \"Simulator\"", "starts with \"iPhone 15 – \"", false);
        assert!(!look.contains("AXRaise") && !look.contains("frontmost"), "a look raises nothing: {look}");
        assert!(look.contains("return \"ok\""), "{look}");
    }

    #[test]
    fn a_missing_permission_says_where_to_grant_it() {
        let e = osascript_error("sim-a", "execution error: System Events got an error: osascript is not allowed assistive access. (-1719)");
        assert_eq!(e, "Taskboard needs the Accessibility permission to raise sim-a's window. Grant it in System Settings › Privacy & Security › Accessibility.");
        assert_eq!(osascript_error("sim-a", ""), "The board can't find a window for sim-a.");
        assert_eq!(osascript_error("sim-a", "boom"), "The board can't find a window for sim-a: boom");
    }
}

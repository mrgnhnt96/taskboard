//! When the Mac slept, so the board's waits and timeouts count only the time it was awake.
//!
//! Timestamps on the board are wall-clock times, and a closed lid doesn't stop the wall clock: after a
//! night asleep every job looks hours late, every alert overdue and every terminal idle for hours.
//! `Instant` does stop while the Mac sleeps, so a gap between how far the two clocks moved is time
//! spent asleep. The watcher notes each gap, and `awake_since` leaves them out.
//!
//! The owner can be away with the Mac awake (keep-awake holds it up for agents at night), so the
//! watcher also notes each stretch with no keyboard or mouse input for `AWAY_SECS`: `away_spans`
//! gives those with the sleeps, for the Days page's waits on the owner.
//!
//! It also notes when the owner was last in Midna or Taskboard (`seen_since`): keyboard or mouse input
//! while one of them is the front app. A design task whose terminal closed while they
//! were away starts again only after that (`design::awaits_owner`).

use std::cell::RefCell;
use std::sync::Arc;
use std::time::Instant;

use chrono::Utc;
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde_json::json;

use crate::app::App;
use crate::util::now_ts;

/// A gap shorter than this is a slow thread or a clock nudge, not sleep.
const MIN_SLEEP_SECS: f64 = 15.0;
/// How long a sleep is remembered: longer than any wait that measures with it.
const KEEP_SECS: f64 = 14.0 * 86400.0;
const SETTING: &str = "sleeps";
/// No input for this long and the owner is away, from their last input.
pub const AWAY_SECS: f64 = 15.0 * 60.0;
const AWAY_SETTING: &str = "aways";
const SEEN_SETTING: &str = "owner_seen";
/// How often the watcher asks macOS for the front app, while the owner's input goes on.
const FRONT_EVERY_SECS: f64 = 10.0;
/// The owner's own apps: Midna and Taskboard (and their dev builds).
const OWNER_APPS: &[&str] = &["com.mrgnhnt.midna", "com.mrgnhnt.taskboard"];

#[derive(Default)]
struct Logs {
    sleeps: Vec<(f64, f64)>,
    aways: Vec<(f64, f64)>,
    /// When the owner's current stretch away began, while it goes on.
    away_now: Option<f64>,
    /// Whether the owner's input can be read here, once the watcher has looked.
    reads_input: Option<bool>,
    /// When the owner was last in Midna or Taskboard.
    seen: Option<f64>,
}

static BOARD: Lazy<Mutex<Logs>> = Lazy::new(Default::default);

thread_local! {
    static OWN: RefCell<Option<Logs>> = const { RefCell::new(None) };
}

/// This thread keeps its own sleep and away logs from now on, empty to start, apart from the board's.
/// For tests: they share one process, and the sleeps one notes mustn't reach the tests beside it.
pub fn own_logs() {
    OWN.with(|o| *o.borrow_mut() = Some(Logs::default()));
}

/// This thread's own logs if it has them, else the board's.
fn logs<R>(f: impl FnOnce(&mut Logs) -> R) -> R {
    OWN.with(|o| match o.borrow_mut().as_mut() {
        Some(own) => f(own),
        None => f(&mut BOARD.lock()),
    })
}

/// Seconds the Mac slept between `from` and `to` (board timestamps).
pub fn slept_between(from: f64, to: f64) -> f64 {
    logs(|l| l.sleeps.iter().map(|&(a, b)| (b.min(to) - a.max(from)).max(0.0)).sum())
}

/// Seconds since `ts` that the Mac was awake.
pub fn awake_since(ts: f64) -> f64 {
    let now = now_ts();
    now - ts - slept_between(ts, now)
}

/// Remembers that the Mac slept from `from` to `to`, forgetting sleeps older than `KEEP_SECS`.
pub fn note_sleep(from: f64, to: f64) {
    logs(|l| {
        l.sleeps.push((from, to));
        l.sleeps.retain(|&(_, b)| b >= to - KEEP_SECS);
    })
}

pub fn forget_sleeps() {
    logs(|l| l.sleeps.clear())
}

/// Remembers that the owner was away (no input) from `from` to `to`.
pub fn note_away(from: f64, to: f64) {
    logs(|l| {
        l.aways.push((from, to));
        l.aways.retain(|&(_, b)| b >= to - KEEP_SECS);
    })
}

/// Marks the owner away since `from` until further notice, or back (`None`).
pub fn set_away_now(from: Option<f64>) {
    logs(|l| l.away_now = from)
}

/// When the owner's current stretch away began, while it goes on.
pub fn away_since() -> Option<f64> {
    logs(|l| l.away_now)
}

/// Notes whether a look at the owner's input got an answer. One answer is enough: Linux gives none
/// between two asks.
pub fn note_input_read(read: bool) {
    logs(|l| l.reads_input = Some(read || l.reads_input == Some(true)))
}

/// Whether nothing here can tell when the owner is away (a Linux desktop with no idle hint, say), so
/// `away_since` stays empty. False until the watcher has looked.
pub fn cant_tell_away() -> bool {
    logs(|l| l.reads_input == Some(false))
}

/// Remembers that the owner was in Midna or Taskboard at `at`.
pub fn note_seen(at: f64) {
    logs(|l| l.seen = Some(l.seen.map_or(at, |s| s.max(at))))
}

/// Whether the owner was in Midna or Taskboard after `ts`.
pub fn seen_since(ts: f64) -> bool {
    logs(|l| l.seen.is_some_and(|s| s > ts))
}

/// Whether `bundle` (`lsappinfo`'s line for the front app) is Midna or Taskboard.
fn owners_app(bundle: &str) -> bool {
    OWNER_APPS.iter().any(|id| bundle.contains(&format!("\"{id}\"")) || bundle.contains(&format!("\"{id}.")))
}

/// The front app's bundle id line, from `lsappinfo`.
#[cfg(target_os = "macos")]
fn front_app() -> Option<String> {
    let out = std::process::Command::new("/bin/sh").args(["-c", "lsappinfo info -only bundleid \"$(lsappinfo front)\""]).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).into_owned())
}

#[cfg(not(target_os = "macos"))]
fn front_app() -> Option<String> {
    None
}

/// Notes the owner seen when they gave input since the last look and Midna or Taskboard is in front.
fn check_seen(app: &App, last_look: &mut f64) {
    let now = now_ts();
    if now - *last_look < FRONT_EVERY_SECS {
        return;
    }
    let Some(idle) = idle_secs() else { return };
    if idle > now - *last_look {
        return;
    }
    *last_look = now;
    if front_app().is_some_and(|b| owners_app(&b)) {
        note_seen(now - idle);
        save_seen(app);
    }
}

fn save_seen(app: &App) {
    if let Some(at) = logs(|l| l.seen) {
        if let Err(e) = app.db.set_setting(SEEN_SETTING, Some(&at.to_string())) {
            app.info(format!("clock: couldn't save when the owner was last seen: {e}"));
        }
    }
}

pub fn forget_aways() {
    logs(|l| {
        l.aways.clear();
        l.away_now = None;
    })
}

/// Whether the owner came back since `ts`: a stretch away, or a sleep, ended after it.
pub fn back_since(ts: f64) -> bool {
    logs(|l| l.sleeps.iter().chain(l.aways.iter()).any(|&(_, b)| b > ts))
}

/// The stretches in `[from, to)` the owner was away or the Mac slept, clipped, merged and in order.
pub fn away_spans(from: f64, to: f64) -> Vec<(f64, f64)> {
    let all = logs(|l| {
        let mut all: Vec<(f64, f64)> = l.sleeps.iter().chain(l.aways.iter()).copied().collect();
        if let Some(a) = l.away_now {
            all.push((a, f64::INFINITY));
        }
        all
    });
    merge(all.into_iter().map(|(a, b)| (a.max(from), b.min(to))).filter(|(a, b)| b > a).collect())
}

/// Overlapping or touching stretches as one, in order.
pub fn merge(mut v: Vec<(f64, f64)>) -> Vec<(f64, f64)> {
    v.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    let mut out: Vec<(f64, f64)> = Vec::new();
    for (a, b) in v {
        match out.last_mut() {
            Some(last) if a <= last.1 => last.1 = last.1.max(b),
            _ => out.push((a, b)),
        }
    }
    out
}

fn load_log(app: &App, key: &str) -> Vec<(f64, f64)> {
    let saved = app.db.get_setting(key).ok().flatten().unwrap_or_default();
    serde_json::from_str(&saved).unwrap_or_default()
}

fn load(app: &App) {
    for (a, b) in load_log(app, SETTING) {
        note_sleep(a, b);
    }
    for (a, b) in load_log(app, AWAY_SETTING) {
        note_away(a, b);
    }
    if let Some(at) = app.db.get_setting(SEEN_SETTING).ok().flatten().and_then(|s| s.parse::<f64>().ok()) {
        note_seen(at);
    }
}

fn save(app: &App) {
    let list = logs(|l| json!(l.sleeps).to_string());
    if let Err(e) = app.db.set_setting(SETTING, Some(&list)) {
        app.info(format!("clock: couldn't save the sleep log: {e}"));
    }
}

fn save_aways(app: &App) {
    let list = logs(|l| json!(l.aways).to_string());
    if let Err(e) = app.db.set_setting(AWAY_SETTING, Some(&list)) {
        app.info(format!("clock: couldn't save the away log: {e}"));
    }
}

/// Seconds since the owner's last keyboard or mouse input.
#[cfg(target_os = "macos")]
fn idle_secs() -> Option<f64> {
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventSourceSecondsSinceLastEventType(state: i32, kind: u32) -> f64;
    }
    // kCGEventSourceStateCombinedSessionState, kCGAnyInputEventType.
    let s = unsafe { CGEventSourceSecondsSinceLastEventType(0, u32::MAX) };
    (s.is_finite() && s >= 0.0).then_some(s)
}

/// Milliseconds between the last input's tick count and the current one. Both are `u32` tick counts
/// that wrap every 49.7 days, so the difference wraps too.
#[cfg(any(windows, test))]
fn idle_ms(now_tick: u32, last_input_tick: u32) -> u32 {
    now_tick.wrapping_sub(last_input_tick)
}

/// Seconds since the owner's last keyboard or mouse input.
#[cfg(windows)]
fn idle_secs() -> Option<f64> {
    use windows_sys::Win32::System::SystemInformation::GetTickCount;
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetLastInputInfo, LASTINPUTINFO};
    let mut info = LASTINPUTINFO { cbSize: std::mem::size_of::<LASTINPUTINFO>() as u32, dwTime: 0 };
    if unsafe { GetLastInputInfo(&mut info) } == 0 {
        return None;
    }
    Some(idle_ms(unsafe { GetTickCount() }, info.dwTime) as f64 / 1000.0)
}

/// Seconds since the owner's last keyboard or mouse input.
#[cfg(target_os = "linux")]
fn idle_secs() -> Option<f64> {
    crate::idle_linux::secs()
}

#[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
fn idle_secs() -> Option<f64> {
    None
}

/// The next away state from the current one and `idle` seconds without input at `now`, and the
/// stretch away that just ended, if one did. Away starts and ends at the owner's last input.
fn away_step(away: Option<f64>, idle: f64, now: f64) -> (Option<f64>, Option<(f64, f64)>) {
    match away {
        None if idle >= AWAY_SECS => (Some(now - idle), None),
        Some(from) if idle < AWAY_SECS => (None, Some((from, now - idle))),
        _ => (away, None),
    }
}

/// Notes the start and end of each stretch away from the idle time now.
fn check_away(app: &App) {
    let idle = idle_secs();
    note_input_read(idle.is_some());
    let Some(idle) = idle else { return };
    let (next, ended) = away_step(logs(|l| l.away_now), idle, now_ts());
    set_away_now(next);
    if let Some((from, to)) = ended {
        note_away(from, to);
        save_aways(app);
    }
}

/// Watches for sleep until the board stops.
pub fn watch(app: Arc<App>) {
    load(&app);
    // Real time, not `now_ts`: the tests move the board's clock forward, and that isn't sleep.
    let real = || Utc::now().timestamp_millis() as f64 / 1000.0;
    let mut last_look = 0.0;
    while !app.stopping() {
        let (wall, mono) = (real(), Instant::now());
        app.sleep(2.0);
        let slept = (real() - wall) - mono.elapsed().as_secs_f64();
        if slept >= MIN_SLEEP_SECS {
            let now = now_ts();
            note_sleep(now - slept, now);
            save(&app);
            app.debug(format!("clock: the Mac slept for {} minutes", (slept / 60.0).round() as i64));
            app.wake_runner();
            app.phone_access.poke();
        }
        check_away(&app);
        check_seen(&app, &mut last_look);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn overlap_and_away_spans() {
        own_logs();
        note_sleep(100.0, 200.0);
        note_sleep(300.0, 350.0);
        assert_eq!(slept_between(0.0, 1000.0), 150.0);
        assert_eq!(slept_between(150.0, 320.0), 70.0);
        assert_eq!(slept_between(200.0, 300.0), 0.0);

        note_away(180.0, 250.0);
        assert_eq!(away_spans(0.0, 1000.0), vec![(100.0, 250.0), (300.0, 350.0)], "sleeps and aways merge");
        assert_eq!(away_spans(120.0, 320.0), vec![(120.0, 250.0), (300.0, 320.0)], "clipped to the range");
        set_away_now(Some(900.0));
        assert_eq!(away_spans(800.0, 1000.0), vec![(900.0, 1000.0)], "a stretch still going on runs to the end of the range");
        assert_eq!(away_spans(0.0, 850.0), vec![(100.0, 250.0), (300.0, 350.0)]);
        assert!(back_since(320.0), "a sleep ended after it");
        assert!(back_since(240.0), "an away ended after it");
        assert!(!back_since(400.0), "a stretch still going on isn't back yet");
    }

    #[test]
    fn away_starts_and_ends_at_the_last_input() {
        let (now, idle) = (10_000.0, AWAY_SECS + 60.0);
        assert_eq!(away_step(None, 60.0, now), (None, None), "a minute idle isn't away");
        assert_eq!(away_step(None, idle, now), (Some(now - idle), None));
        assert_eq!(away_step(Some(5_000.0), idle, now), (Some(5_000.0), None), "still away");
        assert_eq!(away_step(Some(5_000.0), 3.0, now), (None, Some((5_000.0, now - 3.0))), "back: it ends at the input");
    }

    #[test]
    fn seen_in_midna_or_taskboard() {
        own_logs();
        assert!(!seen_since(0.0));
        note_seen(500.0);
        note_seen(400.0);
        assert!(seen_since(450.0), "the latest sighting holds");
        assert!(!seen_since(500.0));
        assert!(owners_app("\"CFBundleIdentifier\"=\"com.mrgnhnt.midna\""));
        assert!(owners_app("\"CFBundleIdentifier\"=\"com.mrgnhnt.taskboard.dev\""));
        assert!(!owners_app("\"CFBundleIdentifier\"=\"com.apple.Safari\""));
        assert!(!owners_app("\"CFBundleIdentifier\"=\"com.mrgnhnt.midnaish\""));
    }

    #[test]
    fn tick_counts_difference_survives_a_wrap() {
        assert_eq!(idle_ms(5_000, 2_000), 3_000);
        assert_eq!(idle_ms(7, u32::MAX - 2), 10, "the counter wrapped between the input and now");
        assert_eq!(idle_ms(0, 0), 0);
    }

    #[test]
    fn merged_spans() {
        assert_eq!(merge(vec![(5.0, 8.0), (0.0, 2.0), (1.0, 3.0), (3.0, 4.0)]), vec![(0.0, 4.0), (5.0, 8.0)]);
    }
}

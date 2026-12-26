//! A task gives its devices back as soon as it's done with them, not when the task is done, so a task
//! that moved on to other work (a results page, a write-up) doesn't keep a simulator from the next one.
//!
//! - `tb device stop` from the task shuts the device down and gives it back to the pool at once.
//! - The board gives back a lent device its task hasn't worked for `[devices] return_after_mins`
//!   (default [`RETURN_AFTER_MINS`]; 0: never), parked or not, and shuts down a built-in one. Use is
//!   what the hook marks: a Bash call that works a device (`devguard::uses_device` in the CLI) stamps
//!   the task's loans (`used_at`) when it starts and ends. One still running holds them: a call whose
//!   window is open, or a process on the Mac that names the device or its target.
//!
//! A task that gave its devices back gains none from top-ups (`devices::top_up`) until it asks again:
//! `tb device start` borrows what it asks for once more (or says who has it), and so does a new start
//! or a change to its `--device`. The agent hears the board took one back in its next message, or at
//! its next prompt.

use serde_json::Value;

use crate::app::App;
use crate::devadapter::{self, Tools};
use crate::devices::ACTIVE_SQL;
use crate::util::*;
use crate::{board, deliver, p};

pub const SCHEMA: &str = r#"
-- A task that gave its devices back while it went on: it gains none until it asks again. `note`: what
-- its next prompt hears about one the board took back.
CREATE TABLE IF NOT EXISTS device_returns(task_id INTEGER PRIMARY KEY, at TEXT, note TEXT);
"#;

pub const ADDED: &[(&str, &str, &str)] = &[
    // When its task last worked the device (a Bash call the hook marked started or ended).
    ("device_loans", "used_at", "TEXT"),
    // 1: given back while its task went on (`tb device stop`, or unused too long), not at its end.
    ("device_loans", "returned", "INT"),
];

/// How long a lent device may go unused before the board gives it back.
pub const RETURN_AFTER_MINS: f64 = 10.0;

fn after_secs(app: &App) -> Option<f64> {
    let m = app.cfg.devices.return_after_mins.unwrap_or(RETURN_AFTER_MINS);
    (m > 0.0).then_some(m * 60.0)
}

/// A device call of terminal `sid` started or ended: its task's devices are in use now.
pub fn used(app: &App, sid: &str) -> Result<()> {
    let Some(t) = board::task_for_session(app, Some(sid))? else { return Ok(()) };
    app.db.x("UPDATE device_loans SET used_at = ? WHERE task_id = ? AND released_at IS NULL", p![now_iso(), t.id()])?;
    Ok(())
}

/// Whether task `task_id` gave its devices back and hasn't asked again.
pub fn gave_back(app: &App, task_id: i64) -> Result<bool> {
    Ok(app.db.count("SELECT COUNT(*) FROM device_returns WHERE task_id = ?", p![task_id])? > 0)
}

/// Task `task_id` asks for its devices again (a start, a new `--device`, `tb device start`).
pub fn asks_again(app: &App, task_id: i64) -> Result<()> {
    app.db.x("DELETE FROM device_returns WHERE task_id = ?", p![task_id])?;
    Ok(())
}

/// Ends task `t`'s loan of `name` while the task goes on, and keeps top-ups from lending it more.
/// Call inside a transaction.
pub fn give_back(app: &App, t: &Row, name: &str, why: &str, note: Option<&str>) -> Result<bool> {
    let now = now_iso();
    let n = app.db.x(
        "UPDATE device_loans SET released_at = ?, returned = 1 WHERE task_id = ? AND device = ? AND released_at IS NULL",
        p![now, t.id(), name],
    )?;
    if n == 0 {
        return Ok(false);
    }
    let kept = app.db.q1("SELECT note FROM device_returns WHERE task_id = ?", p![t.id()])?.and_then(|r| r.s("note").map(str::to_string));
    let note = match (kept, note) {
        (Some(k), Some(n)) if !k.is_empty() => Some(format!("{k}\n{n}")),
        (k, None) => k,
        (_, n) => n.map(str::to_string),
    };
    app.db.x(
        "INSERT INTO device_returns(task_id, at, note) VALUES(?, ?, ?) ON CONFLICT(task_id) DO UPDATE SET at = excluded.at, note = excluded.note",
        p![t.id(), now, note],
    )?;
    board::log_event(app, t.id(), board::BOARD, "note", &format!("Gave {name} back to the pool: {why}"))?;
    Ok(true)
}

/// `tb device start` by a task that has nothing lent: it asks for its devices again and borrows what's
/// free. The names it has now.
pub fn borrow_again(app: &App, t: &Row) -> Result<Vec<String>> {
    asks_again(app, t.id())?;
    crate::devices::relend_for(app, t)?;
    crate::devices::lent(app, t.id())
}

/// What a turn starting on task `t` hears about devices the board took back. Call inside a transaction.
pub fn on_turn(app: &App, t: &Row) -> Result<Option<String>> {
    let note = app.db.q1("SELECT note FROM device_returns WHERE task_id = ?", p![t.id()])?.and_then(|r| r.s("note").filter(|n| !n.is_empty()).map(str::to_string));
    if note.is_some() {
        app.db.x("UPDATE device_returns SET note = NULL WHERE task_id = ?", p![t.id()])?;
    }
    Ok(note)
}

/// Whether terminal `s` has a device call still running: its window open (a background one stays open
/// to the turn's end).
fn device_call_open(s: &Row) -> bool {
    let w: Value = s.s("turn_windows").and_then(|t| serde_json::from_str(t).ok()).unwrap_or(Value::Null);
    w["calls"].as_object().is_some_and(|o| o.values().flat_map(|l| l.as_array().into_iter().flatten()).any(|c| c["device"] == true && c["closed"] != true))
}

/// Whether a running process names device `d` or its target (`flutter run -d <udid>`, `adb -s
/// emulator-5554 logcat`), in `running`: this machine's process list, one command line each.
fn named_by_process(d: &Row, running: &str) -> bool {
    let words: Vec<String> = [d.s("target"), d.s("name")].into_iter().flatten().filter(|w| w.len() >= 4).map(str::to_string).collect();
    running.lines().filter(|l| !l.contains("taskboardd")).any(|l| words.iter().any(|w| l.contains(w.as_str())))
}

#[cfg(windows)]
fn process_list() -> String {
    let args = ["-NoProfile", "-NonInteractive", "-Command", "Get-CimInstance Win32_Process | ForEach-Object CommandLine"].map(String::from);
    crate::proc::run(std::path::Path::new("powershell.exe"), &args, None, 30.0).map(|o| o.stdout).unwrap_or_default()
}

#[cfg(not(windows))]
fn process_list() -> String {
    std::process::Command::new("ps").args(["-axww", "-o", "args="]).output().map(|o| String::from_utf8_lossy(&o.stdout).into_owned()).unwrap_or_default()
}

pub fn sweep_with(app: &App, tools: &Tools) -> Result<()> {
    sweep_using(app, tools, &process_list)
}

/// Gives back the devices lent to active tasks that haven't worked them for the set time. Outside a
/// transaction: shutting one down takes a while.
pub fn sweep_using(app: &App, tools: &Tools, running: &dyn Fn() -> String) -> Result<()> {
    let Some(after) = after_secs(app) else { return Ok(()) };
    let loans = app.db.q(
        &format!("SELECT l.* FROM device_loans l JOIN tasks t ON t.id = l.task_id WHERE l.released_at IS NULL AND {ACTIVE_SQL} ORDER BY l.id"),
        p![],
    )?;
    let mut ps: Option<String> = None;
    for l in loans {
        if app.stopping() {
            break;
        }
        let last = [l.s("used_at"), l.s("at"), l.s("parked_at")].into_iter().flatten().filter_map(parse_iso).fold(f64::MIN, f64::max);
        if last == f64::MIN || now_ts() - last < after {
            continue;
        }
        let Some(t) = board::find_task(app, l.i("task_id"))? else { continue };
        // A queued task is about to start on it.
        if t.s("status") == Some("queued") {
            continue;
        }
        if board::live_session(app, &t)?.is_some_and(|s| device_call_open(&s)) {
            continue;
        }
        let name = l.st("device");
        let Some(d) = app.db.q1("SELECT * FROM devices WHERE name = ?", p![name])? else { continue };
        let ps = ps.get_or_insert_with(running);
        if named_by_process(&d, ps) {
            app.db.x("UPDATE device_loans SET used_at = ? WHERE id = ?", p![now_iso(), l.id()])?;
            continue;
        }
        let builtin = devadapter::adapter_of(&d).builtin();
        if builtin && d.i("booted") != Some(0) {
            if let Err(e) = devadapter::stop_with(app, tools, &d, Some(&t)) {
                app.info(format!("devices: couldn't stop {name} to give it back from {}: {}", rf("task", t.id()), e.message));
            }
        }
        let mins = (after / 60.0).round() as i64;
        let tb = board::tb_cmd(app);
        let line = format!(
            "The board gave {name} back to the pool: this task hadn't used it for {mins} minutes. Need a device again? {tb} device start borrows one (or says who has it)."
        );
        app.db.tx(|| {
            let told = deliver::append_to_next(app, t.id(), &line)?;
            give_back(app, &t, &name, &format!("unused for {mins} minutes"), (!told).then_some(line.as_str()))?;
            board::bump_ctx(app, t.id())
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn row(v: Value) -> Row {
        v.as_object().unwrap().clone()
    }

    #[test]
    fn a_running_process_that_names_the_device_holds_it() {
        let d = row(json!({"name": "sim-a", "target": "1A2B-3C4D"}));
        assert!(named_by_process(&d, "/usr/bin/zsh\nflutter run -d 1A2B-3C4D\n"));
        assert!(named_by_process(&d, "adb -s sim-a logcat"));
        assert!(!named_by_process(&d, "/usr/bin/zsh\ncargo build\n"));
        assert!(!named_by_process(&row(json!({"name": "a"})), "a b c"), "too short a word to tell");
    }

    #[test]
    fn an_open_device_call_holds_it() {
        let open = row(json!({"turn_windows": jdumps(&json!({"calls": {"x": [{"device": true, "closed": false}]}}))}));
        let closed = row(json!({"turn_windows": jdumps(&json!({"calls": {"x": [{"device": true, "closed": true}, {"closed": false}]}}))}));
        assert!(device_call_open(&open));
        assert!(!device_call_open(&closed));
        assert!(!device_call_open(&row(json!({}))));
    }
}

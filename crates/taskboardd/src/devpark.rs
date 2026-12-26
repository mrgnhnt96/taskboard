//! A parked task's devices (#1302): while a task waits, the simulators and emulators lent to it are
//! shut down, and they boot again when it resumes, before its next prompt goes in.
//!
//! A task is parked when its terminal has sat idle at the end of a turn for [`PARK_AFTER_SECS`] and it
//! waits on one of these:
//! - a set time (`tb wait-until`) at least [`MIN_WAIT_SECS`] away;
//! - the owner: a question, a step only they can do, or a design to approve, not answered yet;
//! - the Mac: Midna's busy gate held its work (memory short or CPU busy) and it ended its turn on
//!   `midna system wait` in the background (`sessions.midna_wait`, read from its transcript at the
//!   turn's end).
//!
//! Its booted simulators and emulators (the built-in adapters) are stopped through `tb device stop`'s
//! path and stay lent; a shut-down device frees its booted slot (`devboot`). It's resumed once none
//! of those hold, or once the board has a message to deliver to it, or [`LEAD_SECS`] before a set
//! time comes. Then the board boots its devices again through `tb device start`'s path, within the
//! cap: past it, a device waits in the device queue, first parked first, and the task's messages
//! wait with it. Messages for a task whose device is still down wait (`holds`), so its prompt goes
//! in once the device is up. The agent is told in that message, in its next prompt's context, or,
//! when its turn started before the device was up, in a message once it is.

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use crate::app::App;
use crate::devadapter::{self, Tools};
use crate::devices::ACTIVE_SQL;
use crate::util::*;
use crate::{board, deliver, p};

pub const ADDED: &[(&str, &str, &str)] = &[
    // When the board shut the loan's device down because its task was parked; NULL while it isn't.
    ("device_loans", "parked_at", "TEXT"),
    // When the agent was told, at a turn's start, that its device is down and booting again.
    ("device_loans", "park_told", "TEXT"),
    // What the agent hears at its next prompt: its device was down and is booted again.
    ("device_loans", "park_note", "TEXT"),
    // Why its device hasn't booted again yet (the cap, or the boot's failure), as last logged.
    ("device_loans", "park_wait", "TEXT"),
    // Its last turn ended on a background `midna system wait`: Midna's busy gate holds its work.
    ("sessions", "midna_wait", "INT"),
];

/// How long a terminal sits idle at a parked task's turn end before its devices stop.
pub const PARK_AFTER_SECS: f64 = 120.0;
/// A wait until a set time shorter than this keeps its devices: booting again would take most of it.
pub const MIN_WAIT_SECS: f64 = 15.0 * 60.0;
/// How long before a set time comes its devices boot again, so they're up when its turn starts.
pub const LEAD_SECS: f64 = 180.0;
/// How long after a stop or boot fails before the board tries it again.
const RETRY_SECS: f64 = 300.0;
/// What the owner's needs reasons that park a task are, besides a set time and the Mac.
const OWNER_REASONS: &[&str] = &["question", crate::human::NEEDS, crate::design::REASON];

/// The deliver purpose of the word that a device is booted again.
pub const BACK: &str = "device_back";

static RUNNING: AtomicBool = AtomicBool::new(false);
static FAILED: Mutex<Option<HashMap<i64, Instant>>> = Mutex::new(None);

/// Why task `t` is parked, from its terminal `s`, and how long its set time has left (if that's why).
pub fn parked_why(app: &App, t: &Row, s: &Row) -> Option<(String, Option<f64>)> {
    if t.b("lost") || s.s("status") != Some("idle") || age_secs(s.s("status_at")).is_none_or(|a| a < PARK_AFTER_SECS) {
        return None;
    }
    if crate::wait_until::waiting(t) {
        let at = t.st("waiting_until");
        let left = parse_iso(&at).map(|ts| ts - now_ts()).unwrap_or(0.0);
        return (left > LEAD_SECS).then(|| (format!("it waits until {}", crate::wait_until::say(&at)), Some(left)));
    }
    let reason = t.st("needs_reason");
    if t.s("status") == Some("needs") && OWNER_REASONS.contains(&reason.as_str()) && !has(t.s("answered_at")) {
        return Some((format!("it waits on {}", app.cfg.owner), None));
    }
    if t.s("status") == Some("working") && s.i("midna_wait").unwrap_or(0) > 0 {
        return Some((crate::phone_net::here("Midna holds its work while the Mac is busy"), None));
    }
    None
}

/// Whether the board holds task `task_id`'s messages: a device of its is down because it was parked.
pub fn holds(app: &App, task_id: i64) -> Result<bool> {
    Ok(app.db.count("SELECT COUNT(*) FROM device_loans WHERE task_id = ? AND released_at IS NULL AND parked_at IS NOT NULL", p![task_id])? > 0)
}

fn failed_lately(loan: i64) -> bool {
    let g = FAILED.lock().unwrap_or_else(|e| e.into_inner());
    g.as_ref().and_then(|m| m.get(&loan)).is_some_and(|at| at.elapsed() < Duration::from_secs_f64(RETRY_SECS))
}

fn note_failure(loan: i64, failed: bool) {
    let mut g = FAILED.lock().unwrap_or_else(|e| e.into_inner());
    let m = g.get_or_insert_with(HashMap::new);
    if failed {
        m.insert(loan, Instant::now());
    } else {
        m.remove(&loan);
    }
}

/// Sweeps on a thread of its own, so a boot (a minute or more) doesn't hold up the runner; none while
/// the last one is still going.
pub fn start(app: &Arc<App>) {
    if RUNNING.swap(true, Ordering::SeqCst) {
        return;
    }
    struct Done;
    impl Drop for Done {
        fn drop(&mut self) {
            RUNNING.store(false, Ordering::SeqCst);
        }
    }
    let app = Arc::clone(app);
    std::thread::spawn(move || {
        let _done = Done;
        if let Err(e) = sweep(&app) {
            app.info(format!("parked devices sweep failed: {e}"));
        }
    });
}

pub fn sweep(app: &App) -> Result<()> {
    sweep_with(app, &Tools::real(app))
}

/// Stops the devices of tasks that parked, then boots those of tasks that resumed, first parked first,
/// so a slot one frees can go to the next. Outside a transaction: simctl, the emulator and adb take a while.
pub fn sweep_with(app: &App, tools: &Tools) -> Result<()> {
    // Devices their tasks stopped using go back to the pool first, so none is parked only to come back.
    crate::devreturn::sweep_with(app, tools)?;
    let loans = app.db.q(
        &format!("SELECT l.* FROM device_loans l JOIN tasks t ON t.id = l.task_id WHERE l.released_at IS NULL AND {ACTIVE_SQL} ORDER BY l.parked_at IS NOT NULL, l.parked_at, l.id"),
        p![],
    )?;
    for l in loans {
        if app.stopping() {
            break;
        }
        let Some(d) = app.db.q1("SELECT * FROM devices WHERE name = ?", p![l.st("device")])? else { continue };
        if !devadapter::adapter_of(&d).builtin() || failed_lately(l.id()) {
            continue;
        }
        let Some(t) = board::find_task(app, l.i("task_id"))? else { continue };
        // A task with no terminal neither parks nor resumes: its next terminal resumes it.
        let Some(s) = board::live_session(app, &t)? else { continue };
        let why = parked_why(app, &t, &s);
        if has(l.s("parked_at")) {
            if why.is_none() || deliver::due_for(app, t.id())? {
                resume(app, tools, &l, &d, &t)?;
            }
        } else if let Some((why, left)) = why {
            if d.i("booted") == Some(1) && left.is_none_or(|l| l >= MIN_WAIT_SECS) {
                park(app, tools, &l, &d, &t, &why)?;
            }
        }
    }
    // Loans that ended with features turned on for them: those devices go back to their set.
    crate::devfeatures::revert_with(app, tools)
}

fn park(app: &App, tools: &Tools, l: &Row, d: &Row, t: &Row, why: &str) -> Result<()> {
    let name = d.st("name");
    match devadapter::stop_with(app, tools, d, Some(t)) {
        Ok(_) => {
            note_failure(l.id(), false);
            app.db.tx(|| {
                app.db.x("UPDATE device_loans SET parked_at = ?, park_told = NULL, park_note = NULL, park_wait = NULL WHERE id = ?", p![now_iso(), l.id()])?;
                board::log_event(app, t.id(), board::BOARD, "note", &format!("Shut {name} down while {why}; it boots again when {} resumes", rf("task", t.id())))
            })?;
        }
        Err(e) => {
            note_failure(l.id(), true);
            app.info(format!("devices: couldn't stop {name} while {} is parked: {}", rf("task", t.id()), e.message));
        }
    }
    Ok(())
}

fn resume(app: &App, tools: &Tools, l: &Row, d: &Row, t: &Row) -> Result<()> {
    let name = d.st("name");
    // Booted already (its agent started it, or someone else did): nothing to boot.
    if d.i("booted") != Some(1) {
        let waits = match crate::devboot::boot_blocker(app, &name)? {
            Some(cap) => Some(format!("{cap}, so it waits in the device queue")),
            None => match devadapter::start_with(app, tools, d, Some(t)) {
                Ok(_) => None,
                Err(e) => {
                    note_failure(l.id(), true);
                    Some(e.message)
                }
            },
        };
        if let Some(w) = waits {
            if l.s("park_wait") != Some(w.as_str()) {
                app.db.tx(|| {
                    app.db.x("UPDATE device_loans SET park_wait = ? WHERE id = ?", p![w.clone(), l.id()])?;
                    board::log_event(app, t.id(), board::BOARD, "note", &format!("{name} hasn't booted again yet: {w}"))
                })?;
            }
            return Ok(());
        }
    }
    note_failure(l.id(), false);
    app.db.tx(|| {
        let l = app.db.q1("SELECT * FROM device_loans WHERE id = ?", p![l.id()])?.unwrap_or_else(|| l.clone());
        let mut note = None;
        if has(l.s("park_told")) {
            deliver::add(app, BACK, &format!("[task-board:{}] {name} is booted again.", rf("task", t.id())), t.id(), None, None)?;
        } else {
            let line = back_text(&name);
            if !deliver::append_to_next(app, t.id(), &line)? {
                note = Some(line);
            }
        }
        app.db.x("UPDATE device_loans SET parked_at = NULL, park_told = NULL, park_wait = NULL, park_note = ? WHERE id = ?", p![note, l.id()])?;
        board::log_event(app, t.id(), board::BOARD, "note", &format!("Booted {name} again: {} resumed", rf("task", t.id())))
    })?;
    Ok(())
}

fn back_text(name: &str) -> String {
    format!("{name} was shut down while this task waited, and the board booted it again.")
}

/// What a turn starting on task `t` is told about its devices: a note that one is booted again, or
/// that one is down and booting. Call inside a transaction.
pub fn on_turn(app: &App, t: &Row) -> Result<Option<String>> {
    let mut lines = vec![];
    let loans = app.db.q("SELECT * FROM device_loans WHERE task_id = ? AND released_at IS NULL ORDER BY id", p![t.id()])?;
    let down: Vec<String> = loans.iter().filter(|l| has(l.s("parked_at"))).map(|l| l.st("device")).collect();
    for l in &loans {
        if let Some(n) = l.s("park_note").filter(|n| !n.is_empty()) {
            lines.push(n.to_string());
        }
    }
    app.db.x("UPDATE device_loans SET park_note = NULL WHERE task_id = ? AND released_at IS NULL", p![t.id()])?;
    if !down.is_empty() {
        let (it, was) = if down.len() == 1 { ("it", "was") } else { ("them", "were") };
        lines.push(format!(
            "{} {was} shut down while this task waited. The board is booting {it} again and tells you once {}; until then {} device status says how {} doing.",
            down.join(" and "),
            if down.len() == 1 { "it's up" } else { "they're up" },
            board::tb_cmd(app),
            if down.len() == 1 { "it's" } else { "they're" },
        ));
        app.db.x(
            "UPDATE device_loans SET park_told = ? WHERE task_id = ? AND released_at IS NULL AND parked_at IS NOT NULL AND park_told IS NULL",
            p![now_iso(), t.id()],
        )?;
    }
    Ok((!lines.is_empty()).then(|| lines.join("\n")))
}

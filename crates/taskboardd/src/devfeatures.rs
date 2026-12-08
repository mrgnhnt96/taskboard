//! The features a task's devices need (#1302), kept on top of slim mode's global, project and device
//! settings (`devslim`):
//! - a task or a goal names them (`tb task new|set --feature android-auto`, `tb goal devices G3
//!   --feature …`): each device lent to the task boots with them kept, its goal's and its own added up;
//! - an agent turns one on for its loan alone (`tb device enable <feature>[,…] [<name>]`) and off again
//!   (`tb device disable`). A booted device changes at once, rebooting cold when the change needs it.
//!   When the loan ends, the board puts the device back to its configured set (`revert_with`, on the
//!   devices thread).

use serde_json::{json, Value};

use crate::app::App;
use crate::devadapter::{self, Tools};
use crate::device_doctor;
use crate::devslim;
use crate::util::*;
use crate::{board, p};

/// What a task (T12) or a goal (G3) needs its devices to keep in slim mode: `["android-auto"]`.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS device_features(owner TEXT PRIMARY KEY, features TEXT NOT NULL);";

pub const ADDED: &[(&str, &str, &str)] = &[
    // The features turned on for this loan alone (`tb device enable`): a JSON list, NULL for none. On a
    // released loan, the ones the board hasn't turned back off yet.
    ("device_loans", "features", "TEXT"),
];

fn list_of(v: &Value) -> Vec<String> {
    v.as_str().and_then(|s| serde_json::from_str::<Vec<String>>(s).ok()).unwrap_or_default()
}

fn read(app: &App, owner: &str) -> Result<Vec<String>> {
    Ok(list_of(&app.db.val("SELECT features FROM device_features WHERE owner = ?", p![owner])?))
}

fn add_new(out: &mut Vec<String>, more: Vec<String>) {
    for f in more {
        if !out.contains(&f) {
            out.push(f);
        }
    }
}

/// The features task `t` needs its devices to keep: its goal's, then its own.
pub fn needed(app: &App, t: &Row) -> Result<Vec<String>> {
    let mut out = match t.i("goal_id") {
        Some(g) => read(app, &rf("goal", g))?,
        None => vec![],
    };
    add_new(&mut out, read(app, &rf("task", t.id()))?);
    Ok(out)
}

/// The features a goal's tasks need their devices to keep.
pub fn of_goal(app: &App, goal_id: i64) -> Result<Vec<String>> {
    read(app, &rf("goal", goal_id))
}

/// The features turned on for task `task_id`'s loan of `device` alone.
pub fn on_loan(app: &App, device: &str, task_id: i64) -> Result<Vec<String>> {
    Ok(list_of(&app.db.val(
        "SELECT features FROM device_loans WHERE device = ? AND task_id = ? AND released_at IS NULL ORDER BY id DESC LIMIT 1",
        p![device, task_id],
    )?))
}

/// Names a task or goal gives, checked: each must be a feature slim mode knows (on either kind; on
/// a device of the other kind it means nothing and is left out).
fn clean(names: &[String]) -> Result<Vec<String>> {
    let mut out = vec![];
    for n in names {
        let c = devslim::clean_name(n, None).or_else(|e| err(400, e))?;
        add_new(&mut out, vec![c]);
    }
    Ok(out)
}

/// Sets a task's or goal's features from `body.features` (a list or a comma list; `none` or an
/// empty list clears them). True when they changed. They count from each device's next boot.
pub fn take(app: &App, kind: &str, id: i64, body: &Value, who: &str) -> Result<bool> {
    let Some(given) = body.get("features").filter(|v| !v.is_null()) else { return Ok(false) };
    let names = devslim::keep_arg(given);
    let new = match names.as_slice() {
        [w] if w.eq_ignore_ascii_case("none") => vec![],
        n => clean(n)?,
    };
    let owner = rf(kind, id);
    if new == read(app, &owner)? {
        return Ok(false);
    }
    if new.is_empty() {
        app.db.x("DELETE FROM device_features WHERE owner = ?", p![owner])?;
    } else {
        app.db.x(
            "INSERT INTO device_features(owner, features) VALUES(?, ?) ON CONFLICT(owner) DO UPDATE SET features = excluded.features",
            p![owner, jdumps(&json!(new))],
        )?;
    }
    if kind == "task" {
        let text = if new.is_empty() { "Its devices need no features".to_string() } else { format!("Its devices keep {}", new.join(", ")) };
        board::log_event(app, id, who, "note", &text)?;
        board::bump_ctx(app, id)?;
    } else {
        for t in board::goal_tasks(app, id)? {
            board::bump_ctx(app, t.id())?;
        }
    }
    Ok(true)
}

/// `POST /goals/:id/devices/features` (`tb goal devices G3 --feature android-auto`): `{"features"}`.
pub fn set_goal(app: &App, goal_id: i64, body: &Value) -> Result<Value> {
    board::get_goal(app, goal_id)?;
    if body.get("features").is_none_or(Value::is_null) {
        return err(400, "Name the features its tasks' devices need, or none.");
    }
    take(app, "goal", goal_id, body, &board::caller(app, body, board::OWNER))?;
    Ok(json!({"goal": rf("goal", goal_id), "features": of_goal(app, goal_id)?}))
}

/// The loan features of a task's devices before a fresh lend, so a device lent to it again keeps them.
pub fn carried(app: &App, task_id: i64) -> Result<Vec<(String, String)>> {
    Ok(app
        .db
        .q("SELECT device, features FROM device_loans WHERE task_id = ? AND released_at IS NULL AND features IS NOT NULL", p![task_id])?
        .iter()
        .map(|r| (r.st("device"), r.st("features")))
        .collect())
}

/// Puts carried loan features on the task's new loans of the same devices; the old loans hand them
/// over, so the loan's end doesn't turn them off.
pub fn carry(app: &App, task_id: i64, carried: &[(String, String)]) -> Result<()> {
    for (device, features) in carried {
        let n = app.db.changed(
            "UPDATE device_loans SET features = ? WHERE task_id = ? AND device = ? AND released_at IS NULL",
            p![features.clone(), task_id, device.clone()],
        )?;
        if n > 0 {
            app.db.x(
                "UPDATE device_loans SET features = NULL WHERE task_id = ? AND device = ? AND released_at IS NOT NULL AND features IS NOT NULL",
                p![task_id, device.clone()],
            )?;
        }
    }
    Ok(())
}

/// `POST /devices/features` (`tb device enable | disable <feature>[,…] [<name>]`): `{"action":
/// enable | disable, "features", "name"?, "task"?, "by_session"?}`. Turns features on (or back off)
/// for the caller's loan of the device alone, and on the device now when it's booted.
pub fn loan(app: &App, body: &Value) -> Result<Value> {
    loan_with(app, &Tools::real(app), body)
}

pub fn loan_with(app: &App, tools: &Tools, body: &Value) -> Result<Value> {
    let action = body_str(body, "action").trim().to_lowercase();
    if !["enable", "disable"].contains(&action.as_str()) {
        return err(400, "Say enable or disable.");
    }
    let tb = board::tb_cmd(app);
    let (task, lent, name) = devadapter::target(app, body, &action)?;
    let Some(t) = task else {
        return err(400, format!("{tb} device {action} works on a task's loan: run it from the task's terminal, or give --task T<n>."));
    };
    if !lent.contains(&name) {
        return err(409, format!("{name} isn't lent to {}: a task changes only its own devices. {tb} devices says who has it.", rf("task", t.id())));
    }
    let d = devadapter::device_row(app, &name)?;
    let Some(kind) = device_doctor::kind_of(&d).filter(|_| devadapter::adapter_of(&d).builtin()) else {
        return err(409, format!("{name} isn't a simulator or emulator the board boots, so it has no slim features: they're all on."));
    };
    let names = devslim::keep_arg(&body["features"]);
    if names.is_empty() {
        return err(400, format!("Name the features: {tb} device {action} <feature>[,…]. Features: {}.", devslim::feature_names(Some(kind))));
    }
    let names = devslim::check_for(&names, kind)?;
    let had = on_loan(app, &name, t.id())?;
    let mut now = had.clone();
    if action == "enable" {
        add_new(&mut now, names.clone());
    } else {
        now.retain(|f| !names.contains(f));
    }
    if now != had {
        app.db.tx(|| {
            let v = (!now.is_empty()).then(|| jdumps(&json!(now)));
            app.db.x("UPDATE device_loans SET features = ? WHERE device = ? AND task_id = ? AND released_at IS NULL", p![v, name.clone(), t.id()])?;
            let verb = if action == "enable" { "Turned on" } else { "Turned back off" };
            board::log_event(app, t.id(), &board::caller(app, body, board::BOARD), "note", &format!("{verb} {} on {name} for this loan", names.join(", ")))
        })?;
    }
    // Outside a transaction: simslim and avdslim take a while.
    let changed = devadapter::reslim_with(app, tools, &devadapter::device_row(app, &name)?, Some(&t))?;
    let r = devslim::resolve_task(app, &d, Some(&t)).unwrap_or_default();
    let list = names.join(", ");
    let said = if action == "enable" {
        if !r.slim {
            format!("{name} doesn't boot slim, so {list} is on already. It stays kept for this loan if slim mode comes on.")
        } else if changed["changed"] == true {
            match changed["rebooted"] == true {
                true => format!("Turned {list} on for this loan: {name} rebooted cold to change it, and it's booted again."),
                false => format!("Turned {list} on for this loan on {name}, without a reboot."),
            }
        } else if changed["booted"] == true || now == had {
            format!("{name} keeps {list} already.")
        } else {
            format!("{name} keeps {list} for this loan from its next boot ({tb} device start).")
        }
    } else {
        let still: Vec<&String> = names.iter().filter(|f| r.features.contains(f)).collect();
        let mut s = if !r.slim {
            format!("{name} doesn't boot slim, so every feature stays on.")
        } else if changed["changed"] == true {
            match changed["rebooted"] == true {
                true => format!("Turned {list} back off: {name} rebooted cold to change it, and it's booted again."),
                false => format!("Turned {list} back off on {name}, without a reboot."),
            }
        } else if now == had {
            format!("{list} wasn't turned on for this loan.")
        } else {
            format!("{name} boots without {list} from its next boot.")
        };
        if r.slim && !still.is_empty() {
            s += &format!(
                " {} stays on: the task, its goal, the project or the device's settings keep it.",
                still.iter().map(|s| s.as_str()).collect::<Vec<_>>().join(", ")
            );
        }
        s
    };
    Ok(json!({"device": name, "action": action, "loan": r.loan, "features": r.features, "slim": r.slim,
              "booted": changed["booted"], "changed": changed["changed"], "rebooted": changed["rebooted"], "said": said}))
}

/// After loans end: each device a loan turned features on for goes back to its configured set (with
/// what a task it's lent to now needs). A shut-down device boots with that set next time anyway. Runs
/// on the devices thread, outside a transaction.
pub fn revert_with(app: &App, tools: &Tools) -> Result<()> {
    let loans = app.db.q("SELECT * FROM device_loans WHERE released_at IS NOT NULL AND features IS NOT NULL ORDER BY id", p![])?;
    for l in loans {
        if app.stopping() {
            break;
        }
        let name = l.st("device");
        let gone = app.db.tx(|| {
            app.db.x("UPDATE device_loans SET features = NULL WHERE id = ?", p![l.id()])?;
            app.db.q1("SELECT * FROM devices WHERE name = ?", p![name.clone()])
        })?;
        let Some(d) = gone else { continue };
        let holder = app.db.q1(
            &format!(
                "SELECT t.* FROM device_loans l JOIN tasks t ON t.id = l.task_id WHERE l.device = ? AND l.released_at IS NULL AND {}",
                crate::devices::ACTIVE_SQL
            ),
            p![name.clone()],
        )?;
        let task = l.i("task_id").unwrap_or(0);
        let features = list_of(&l.v("features")).join(", ");
        match devadapter::reslim_with(app, tools, &d, holder.as_ref()) {
            Ok(v) if v["changed"] == true => {
                let how = if v["rebooted"] == true { " (it rebooted cold)" } else { "" };
                app.db.tx(|| board::log_event(app, task, board::BOARD, "note", &format!("Turned {features} back off on {name}: its loan ended{how}")))?;
            }
            Ok(_) => {}
            // Its next boot goes back to the configured set anyway.
            Err(e) => app.info(format!("devices: couldn't turn {features} back off on {name} after its loan: {}", e.message)),
        }
    }
    Ok(())
}

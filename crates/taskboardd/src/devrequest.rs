//! `tb device request`: a task asks for a new simulator or emulator instead of making one itself
//! (the hook refuses that). The ask waits in Needs you; on the owner's approval the board makes the
//! device through the adapters' create step, checks it with the doctor, adds it to the pool (the
//! built-in adapter boots it) and lends it to the task. Asks are kept in a board setting.

use serde_json::{json, Value};

use crate::app::App;
use crate::devadapter::{self, NewDevice, Plan, Tools};
use crate::device_doctor::{self, Kind};
use crate::util::*;
use crate::{board, p};

const KEY: &str = "device_requests";
const NEXT: &str = "device_requests_next";
const ALERT: &str = "device-ask:";
/// The purpose of the message that tells the asking task the owner's answer.
pub const ANSWERED: &str = "device_request";

fn alert_key(n: i64) -> String {
    format!("{ALERT}{n}")
}

fn rref(n: i64) -> String {
    format!("R{n}")
}

fn open(app: &App) -> Result<Vec<Value>> {
    Ok(jloads_arr(app.db.get_setting(KEY)?.as_deref()))
}

fn keep(app: &App, rows: &[Value]) -> Result<()> {
    app.db.set_setting(KEY, if rows.is_empty() { None } else { Some(jdumps(&json!(rows))) }.as_deref())
}

fn kind_word(k: Kind) -> &'static str {
    match k {
        Kind::Ios => "ios",
        Kind::Android => "android",
    }
}

fn kind_of_word(s: &str) -> Option<Kind> {
    match s.trim().to_lowercase().as_str() {
        "ios" | "iphone" | "simulator" => Some(Kind::Ios),
        "android" | "emulator" => Some(Kind::Android),
        _ => None,
    }
}

fn kind_title(k: Kind) -> &'static str {
    match k {
        Kind::Ios => "iOS simulator",
        Kind::Android => "Android emulator",
    }
}

/// "a new iOS simulator (iPhone 16, iOS 18.2)".
fn asked_for(r: &Value) -> String {
    let k = kind_of_word(r["kind"].as_str().unwrap_or("")).map(kind_title).unwrap_or("device");
    let extra: Vec<&str> = [r["model"].as_str(), r["runtime"].as_str()].into_iter().flatten().filter(|s| !s.is_empty()).collect();
    if extra.is_empty() {
        format!("a new {k}")
    } else {
        format!("a new {k} ({})", extra.join(", "))
    }
}

/// "R3" or "3": the ask's number.
fn number(s: &str) -> Result<i64> {
    let t = s.trim();
    t.strip_prefix(['R', 'r']).unwrap_or(t).parse().or_else(|_| err(400, format!("“{t}” isn't a device request. Give one like R3.")))
}

fn find(app: &App, n: i64) -> Result<Value> {
    match open(app)?.into_iter().find(|r| r["n"] == n) {
        Some(r) => Ok(r),
        None => err(404, format!("There's no open device request {}: it was answered already, or never made.", rref(n))),
    }
}

fn drop_ask(app: &App, n: i64) -> Result<()> {
    let rows: Vec<Value> = open(app)?.into_iter().filter(|r| r["n"] != n).collect();
    keep(app, &rows)?;
    crate::dispatch::clear_alert_key(app, &alert_key(n))
}

/// The task a call is for: the body's `task`, else the calling terminal's.
fn task_of(app: &App, body: &Value) -> Result<Option<Row>> {
    match body_str(body, "task").trim() {
        "" => board::task_for_session(app, body["by_session"].as_str()),
        r => match parse_ref_str(r, "task")? {
            Some(id) => Ok(Some(board::get_task(app, id)?)),
            None => err(400, format!("“{r}” isn't a task. Give one like T12.")),
        },
    }
}

/// Approving or turning down an ask is the owner's: refused from a task's terminal, so a task can't
/// answer its own.
fn owner_only(app: &App, body: &Value, verb: &str) -> Result<()> {
    if let Some(t) = board::task_for_session(app, body["by_session"].as_str())? {
        return err(
            403,
            format!("Only the owner {verb}s a device request, from Needs you; {} can't answer it from its terminal.", rf("task", t.id())),
        );
    }
    Ok(())
}

/// `POST /devices/requests {kind, model?, runtime?, why?, task?}`: the task asks the owner for a new
/// simulator or emulator. One open ask per task and kind.
pub fn request(app: &App, body: &Value) -> Result<Value> {
    let tb = board::tb_cmd(app);
    let Some(kind) = kind_of_word(&body_str(body, "kind")) else {
        let kinds = if app.cfg.devices.apple { "--kind ios (a simulator) or --kind android (an emulator)" } else { "--kind android (an emulator)" };
        return err(400, format!("Say which kind: {tb} device request {kinds}."));
    };
    crate::devices::check_kind(app, kind_word(kind))?;
    let Some(t) = task_of(app, body)? else {
        return err(400, format!("A device request is for a task: run it in the task's terminal, or name it with {tb} device request --task T12."));
    };
    let tref = rf("task", t.id());
    let model = one_line(&body_str(body, "model"), 60);
    let runtime = one_line(&body_str(body, "runtime"), 40);
    let why = one_line(&body_str(body, "why"), 300);
    app.db.tx(|| {
        let rows = open(app)?;
        if let Some(r) = rows.iter().find(|r| r["task"] == t.id() && r["kind"] == kind_word(kind)) {
            return err(409, format!("{tref} already asked for {} ({}); the owner hasn't answered yet.", asked_for(r), rref(r["n"].as_i64().unwrap_or(0))));
        }
        let n = app.db.get_setting(NEXT)?.and_then(|s| s.parse::<i64>().ok()).unwrap_or(1);
        app.db.set_setting(NEXT, Some(&(n + 1).to_string()))?;
        let nonempty = |s: &str| if s.is_empty() { Value::Null } else { json!(s) };
        let r = json!({"n": n, "task": t.id(), "kind": kind_word(kind), "model": nonempty(&model), "runtime": nonempty(&runtime), "why": nonempty(&why), "at": now_iso()});
        let mut rows = rows;
        rows.push(r.clone());
        keep(app, &rows)?;
        let what = asked_for(&r);
        let because = if why.is_empty() { String::new() } else { format!(": {why}") };
        let text = format!(
            "{tref} asks for {what}{because}. Approve it and the board makes it, checks it and lends it to {tref}; turn it down and {tref} carries on without."
        );
        let action = |label: &str, verb: &str, what_it_does: &str| {
            let command = format!("{tb} device {verb} {}", rref(n));
            crate::dispatch::AlertAction { label: label.into(), prompt: format!("Run `{command}` to {what_it_does}."), command }.json()
        };
        let fields = json!({
            "title": format!("{tref} asks for {what}"),
            "detail": if why.is_empty() { t.st("title") } else { why.clone() },
            "project": t.v("project"),
            "task": tref,
            "actions": [
                action("Approve", "approve", &format!("make {what} and lend it to {tref}")),
                action("Turn down", "reject", &format!("turn down {tref}'s ask for {what}")),
            ],
        });
        crate::dispatch::add_alert_keyed_with(app, &text, None, t.i("goal_id"), &alert_key(n), fields)?;
        board::log_event(app, t.id(), &board::caller(app, body, board::BOARD), "note", &format!("Asked the owner for {what} ({})", rref(n)))?;
        Ok(json!({"request": rref(n), "n": n, "task": tref, "kind": kind_word(kind), "what": what, "text": text}))
    })
}

/// `GET /devices/requests`: the asks waiting for the owner.
pub fn list(app: &App) -> Result<Value> {
    let rows: Vec<Value> = open(app)?
        .into_iter()
        .map(|mut r| {
            let n = r["n"].as_i64().unwrap_or(0);
            r["request"] = json!(rref(n));
            r["task"] = json!(rf("task", r["task"].as_i64().unwrap_or(0)));
            r["what"] = json!(asked_for(&r));
            r
        })
        .collect();
    Ok(json!({"requests": rows}))
}

/// A free device name for `base`: `iphone-16`, then `iphone-16-2`, …
fn free_name(app: &App, base: &str) -> Result<String> {
    let slug: String = base.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let slug = slug.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    let slug = if slug.is_empty() { "device".to_string() } else { slug.chars().take(50).collect() };
    for i in 1.. {
        let name = if i == 1 { slug.clone() } else { format!("{slug}-{i}") };
        if app.db.q1("SELECT id FROM devices WHERE name = ?", p![name])?.is_none() && !["power", "max-booted", "slim", "keep", "features", "requests"].contains(&name.as_str()) {
            return Ok(name);
        }
    }
    unreachable!()
}

/// What a new device is called: its model (`iphone-16`), else its Android version (`android-35`).
fn name_base(plan: &Plan, r: &Value) -> String {
    match (plan.kind, r["model"].as_str().filter(|m| !m.trim().is_empty())) {
        (Kind::Ios, _) => plan.model.clone(),
        (Kind::Android, Some(m)) => m.to_string(),
        (Kind::Android, None) => plan.runtime_id.split(';').nth(1).unwrap_or("android").to_string(),
    }
}

/// The tag the device's model gives it: `iphone-16`, `pixel-9`.
fn model_tag(plan: &Plan, r: &Value) -> Option<String> {
    let model = match plan.kind {
        Kind::Ios => plan.model.clone(),
        Kind::Android => r["model"].as_str()?.to_string(),
    };
    let t: String = model.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() || c == '.' { c } else { '-' }).collect();
    let t = t.split('-').filter(|s| !s.is_empty()).collect::<Vec<_>>().join("-");
    (!t.is_empty()).then_some(t)
}

/// `POST /devices/requests/:n/approve`: the owner's yes. Makes the device, checks it, adds it to the
/// pool and lends it to the task that asked.
pub fn approve(app: &App, n: &str, body: &Value) -> Result<Value> {
    approve_with(app, &Tools::real(app), n, body)
}

pub fn approve_with(app: &App, tools: &Tools, n: &str, body: &Value) -> Result<Value> {
    let n = number(n)?;
    owner_only(app, body, "approve")?;
    let r = find(app, n)?;
    let Some(kind) = kind_of_word(r["kind"].as_str().unwrap_or("")) else { return err(409, format!("{} names no kind.", rref(n))) };
    let task_id = r["task"].as_i64().unwrap_or(0);
    let tref = rf("task", task_id);
    let tb = board::tb_cmd(app);
    let failed: Vec<String> =
        device_doctor::kind_checks(&tools.env, kind).iter().filter(|c| c.fails()).map(|c| format!("{} is missing ({})", c.what, c.fix)).collect();
    if !failed.is_empty() {
        return err(409, format!("Can't make {} yet: {}. {tb} devices doctor checks again; the ask stays open.", asked_for(&r), failed.join("; ")));
    }
    let new = NewDevice { kind, model: r["model"].as_str().map(str::to_string), runtime: r["runtime"].as_str().map(str::to_string) };
    let plan = devadapter::plan_with(tools, &new)?;
    let name = free_name(app, &name_base(&plan, &r))?;
    let target = devadapter::create_with(tools, &plan, &name)?;
    let mut tags = vec![kind_word(kind).to_string()];
    tags.extend(model_tag(&plan, &r).filter(|t| t != kind_word(kind)));
    let note = format!("Made for {tref}: {}, {}", plan.model, plan.runtime);
    let added = app.db.tx(|| crate::devices::add(app, &json!({"name": name, "tags": tags, "kind": kind_word(kind), "target": target, "note": note})));
    if let Err(e) = added {
        devadapter::discard_with(tools, kind, &target);
        return Err(e);
    }
    let d = app.db.q1("SELECT * FROM devices WHERE name = ?", p![name])?.unwrap_or_default();
    let checks = device_doctor::check_device(&tools.env, &d, false);
    if let Some(why) = device_doctor::refusal(&name, &checks) {
        app.db.x("DELETE FROM devices WHERE name = ?", p![name])?;
        devadapter::discard_with(tools, kind, &target);
        return err(409, format!("Made {name} but its check failed, so it's gone again: {why} The ask stays open."));
    }
    let who = board::caller(app, body, board::OWNER);
    let lent = app.db.tx(|| {
        drop_ask(app, n)?;
        let t = board::find_task(app, Some(task_id))?;
        let lent = match &t {
            Some(t) if t.s("status") != Some("done") => crate::devices::lend_new(app, t, &name, &who)?,
            _ => false,
        };
        if let Some(t) = &t {
            let how = if lent { "lent it" } else { "lends it once it can" };
            board::log_event(app, t.id(), &who, "note", &format!("The owner approved {}: the board made {name} ({}, {}) and {how}", rref(n), plan.model, plan.runtime))?;
        }
        Ok(lent)
    })?;
    if let Some(t) = board::find_task(app, Some(task_id))?.filter(|t| t.s("status") != Some("done")) {
        let text = if lent {
            format!(
                "The owner approved your device request {}: the board made {name} ({}, {}) and lent it to {tref}. Boot it with {tb} device start {name}.",
                rref(n),
                plan.model,
                plan.runtime
            )
        } else {
            format!(
                "The owner approved your device request {}: the board made {name} ({}, {}) for {tref}. It's lent once it can be (the task is running and there's room under the cap on booted devices); {tb} device status {name} says when.",
                rref(n),
                plan.model,
                plan.runtime
            )
        };
        crate::deliver::add(app, ANSWERED, &text, t.id(), None, None)?;
    }
    Ok(json!({"request": rref(n), "device": name, "target": target, "model": plan.model, "runtime": plan.runtime, "task": tref, "lent": lent}))
}

/// `POST /devices/requests/:n/reject`: the owner's no. The task is told and carries on without.
pub fn reject(app: &App, n: &str, body: &Value) -> Result<Value> {
    let n = number(n)?;
    owner_only(app, body, "turn")?;
    let r = find(app, n)?;
    let task_id = r["task"].as_i64().unwrap_or(0);
    let tref = rf("task", task_id);
    let tb = board::tb_cmd(app);
    let who = board::caller(app, body, board::OWNER);
    app.db.tx(|| {
        drop_ask(app, n)?;
        if let Some(t) = board::find_task(app, Some(task_id))? {
            board::log_event(app, t.id(), &who, "note", &format!("The owner turned down {} for {}", rref(n), asked_for(&r)))?;
            if t.s("status") != Some("done") {
                let text = format!(
                    "The owner turned down your device request {} for {}. Carry on without it, or borrow one from the pool: {tb} task set {tref} --device tag:<tag> ({tb} devices lists the tags).",
                    rref(n),
                    asked_for(&r)
                );
                crate::deliver::add(app, ANSWERED, &text, t.id(), None, None)?;
            }
        }
        Ok(json!({"request": rref(n), "task": tref, "rejected": true}))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_what_was_asked_for() {
        assert_eq!(asked_for(&json!({"kind": "ios", "model": "iPhone 16", "runtime": "18.2"})), "a new iOS simulator (iPhone 16, 18.2)");
        assert_eq!(asked_for(&json!({"kind": "android", "model": null})), "a new Android emulator");
    }

    #[test]
    fn reads_a_request_number() {
        assert_eq!(number("R3").unwrap(), 3);
        assert_eq!(number("r12").unwrap(), 12);
        assert_eq!(number("7").unwrap(), 7);
        assert!(number("T3").is_err());
    }
}

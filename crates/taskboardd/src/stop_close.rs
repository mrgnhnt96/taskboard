//! A stop's close job (`tb stop`, or Stop in the apps). Midna asks the owner before it kills a working
//! agent (`agents.may_force_close`), which can take hours, so the job stays running with the ask in its
//! `target` until they answer. The phone's rows say so (`stop`), and say when a stop didn't happen.

use std::collections::HashSet;

use serde_json::{json, Value};

use crate::api::STOP_CLOSE;
use crate::app::App;
use crate::midna::{self, MResult, MidnaError, NoWait};
use crate::phone_net::here;
use crate::util::*;
use crate::{board, jobs, p};

/// How long the phone shows a stop that didn't happen.
const FAILED_SHOWN_SECS: f64 = 3600.0;

const RESTARTED: &str = "Midna restarted before it was answered";

pub fn is(j: &Row) -> bool {
    j.s("kind") == Some("close") && j.s("purpose") == Some(STOP_CLOSE)
}

fn ask_of(j: &Row) -> Option<String> {
    board::job_target(j).get("ask").and_then(Value::as_str).map(str::to_string)
}

/// Whether Midna is asking the owner about stop job `j`.
pub fn asking(j: &Row) -> bool {
    is(j) && ask_of(j).is_some()
}

/// Closes the terminal unforced, and with force only when Midna says it's busy: an idle one needs no ask.
fn close(app: &App, sid: &str, cwd: Option<&str>) -> MResult<NoWait> {
    let send = |force| midna::call_no_wait(app, "session.close", midna::close_params(sid, cwd, force));
    match send(false) {
        Err(MidnaError::Refused(m)) if busy(&m) => send(true),
        r => r,
    }
}

fn busy(why: &str) -> bool {
    why.contains("pass force")
}

pub fn run(app: &App, j: &Row) {
    let sid = board::job_args(j).st("session");
    let cwd = midna::cwd_of(app, &sid);
    match close(app, &sid, cwd.as_deref()) {
        Ok(NoWait::Done(_)) => finish(app, j, Ok(())),
        Ok(NoWait::Asking(ask)) => {
            if let Err(e) = wait_on(app, j, &ask) {
                app.info(format!("job {}: keeping Midna's ask failed: {}", rf("job", j.id()), e.message));
            }
        }
        Err(MidnaError::Down(e)) => midna::put_back(app, j, &e),
        Err(MidnaError::Refused(e)) => finish(app, j, Err(e)),
    }
}

fn wait_on(app: &App, j: &Row, ask: &str) -> Result<()> {
    midna::set_target(app, j.id(), "ask", json!(ask))?;
    app.info(format!("job {} close waits on the owner's answer in Midna", rf("job", j.id())));
    if let Some(t) = j.i("task_id") {
        app.db.tx(|| board::log_event(app, t, board::MIDNA, "midna", "Midna is asking whether to close its terminal"))?;
    }
    Ok(())
}

fn finish(app: &App, j: &Row, r: std::result::Result<(), String>) {
    let sid = board::job_args(j).st("session");
    // Midna takes an ask back when its terminal closes some other way.
    let why = r.err().filter(|w| !jobs::midna_lost(w, &sid) && !w.contains(&format!("terminal {sid} closed")));
    let ok = why.is_none();
    let said = if ok { format!("Closed {sid}") } else { String::new() };
    if let Err(e) = app.db.tx(|| jobs::result(app, j.id(), ok, &said, why.as_deref().unwrap_or(""), !ok as i64)) {
        app.info(format!("job {}: recording its result failed: {}", rf("job", j.id()), e.message));
    }
    if ok {
        crate::api::after_stop_close(app, j);
    }
    app.wake_runner();
}

/// Looks at each stop Midna is asking about. `sessions` is Midna's list of terminals just now.
pub fn poll(app: &App, sessions: &[Value]) {
    let waiting = app.db.q("SELECT * FROM jobs WHERE state = 'running' AND kind = 'close' AND purpose = ? ORDER BY id", p![STOP_CLOSE]);
    for j in waiting.unwrap_or_default() {
        let Some(ask) = ask_of(&j) else { continue };
        let sid = board::job_args(&j).st("session");
        let Some(s) = sessions.iter().find(|s| s["id"] == json!(sid)) else {
            finish(app, &j, Ok(()));
            continue;
        };
        match midna::call(app, "needs_you.get", json!({"id": ask})) {
            Ok(a) if a["state"] == "open" => {
                if s["status"]["state"] == "idle" {
                    close_idle(app, &j, &sid, s["cwd"].as_str());
                }
            }
            Ok(a) => match answer(&a) {
                Some(r) => finish(app, &j, r),
                None => {}
            },
            Err(MidnaError::Refused(m)) if m.contains("no needs-you item") => finish(app, &j, Err(RESTARTED.into())),
            Err(_) => {}
        }
    }
}

/// How an answered ask ended. None while Midna still finishes the approved close.
fn answer(a: &Value) -> Option<std::result::Result<(), String>> {
    if let Some(m) = a["error"]["message"].as_str() {
        return Some(Err(m.to_string()));
    }
    if !a["result"].is_null() {
        return Some(Ok(()));
    }
    match (a["state"].as_str(), a["resolution"]["kind"].as_str()) {
        (Some("resolved"), Some("approve")) => None,
        (Some("resolved"), _) => Some(Err("denied by the human".into())),
        _ => Some(Err("no answer".into())),
    }
}

/// The agent finished its turn while Midna was asking: closing it kills nothing now, so it needs no ask.
/// Midna can still ask first about an idle one, which is tried once, or refuse one that's busy again.
fn close_idle(app: &App, j: &Row, sid: &str, cwd: Option<&str>) {
    if board::job_target(j).contains_key("asked_idle") {
        return;
    }
    match midna::call_no_wait(app, "session.close", midna::close_params(sid, cwd, false)) {
        Ok(NoWait::Done(_)) => finish(app, j, Ok(())),
        Ok(NoWait::Asking(_)) => _ = midna::set_target(app, j.id(), "asked_idle", json!(true)),
        Err(_) => {}
    }
}

/// Where a stop of a task that hasn't happened stands.
enum Stop {
    Asking,
    Failed(String),
}

/// Task `t`'s last stop, while the terminal it was to close is still the task's.
fn last(app: &App, t: &Row) -> Result<Option<Stop>> {
    if t.s("status") == Some("done") && !t.b("failed") {
        return Ok(None);
    }
    let Some(s) = board::live_session(app, t)? else { return Ok(None) };
    let j = app.db.q1(
        "SELECT * FROM jobs WHERE task_id = ? AND kind = 'close' AND purpose = ? AND json_extract(args, '$.session') = ? ORDER BY id DESC LIMIT 1",
        p![t.id(), STOP_CLOSE, s.st("id")],
    )?;
    let Some(j) = j else { return Ok(None) };
    Ok(match j.s("state") {
        Some("running") if asking(&j) => Some(Stop::Asking),
        Some("failed" | "expired") if age_secs(j.s("updated_at")).is_some_and(|a| a <= FAILED_SHOWN_SECS) => {
            Some(Stop::Failed(reason(jloads_obj(j.s("result")).s("stderr").unwrap_or(""))))
        }
        _ => None,
    })
}

/// Why a stop didn't happen, for the owner. Midna's own words name a command and the terminal's id.
fn reason(why: &str) -> String {
    here(match why {
        _ if why.contains("denied by rule") => "A rule in Midna keeps its terminal open",
        _ if why.contains("denied by") => "You said no in Midna",
        _ if why.contains("no answer") || why.contains("withdrawn") => "Midna asked on your Mac and got no answer",
        _ if why == RESTARTED => "Midna restarted before you answered it",
        _ if why.is_empty() || why.contains("didn't answer") => "Midna didn't answer",
        _ => "Midna couldn't close its terminal",
    })
}

fn shown(asking: bool, words: String) -> Value {
    json!({"asking": asking, "words": here(&words)})
}

/// A `task_row`'s `stop`.
pub fn of_task(app: &App, t: &Row) -> Result<Value> {
    Ok(match last(app, t)? {
        None => Value::Null,
        Some(Stop::Asking) => shown(true, "Midna is asking on your Mac whether to close its terminal. It keeps working until you approve there.".into()),
        Some(Stop::Failed(why)) => shown(false, format!("Not stopped. {why}.")),
    })
}

/// A `goal_row`'s `stop`: its tasks' together, the ones Midna is asking about first.
pub fn of_goal(app: &App, goal: i64) -> Result<Value> {
    let (mut asking, mut failed) = (0, vec![]);
    for t in app.db.q("SELECT * FROM tasks WHERE goal_id = ? AND session_id IS NOT NULL AND status != 'done'", p![goal])? {
        match last(app, &t)? {
            Some(Stop::Asking) => asking += 1,
            Some(Stop::Failed(why)) => failed.push(why),
            None => {}
        }
    }
    Ok(match (asking, failed.len()) {
        (0, 0) => Value::Null,
        (0, n) => {
            let whys: HashSet<_> = failed.iter().collect();
            let why = if whys.len() == 1 { format!(" {}.", failed[0]) } else { String::new() };
            shown(false, format!("{n} task{} not stopped.{why}", if n == 1 { "" } else { "s" }))
        }
        (1, _) => shown(true, "Midna is asking on your Mac whether to close 1 terminal. Its agent keeps working until you approve there.".into()),
        (n, _) => shown(true, format!("Midna is asking on your Mac whether to close {n} terminals. Their agents keep working until you approve there.")),
    })
}

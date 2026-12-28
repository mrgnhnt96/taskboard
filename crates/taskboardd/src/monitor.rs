//! What a Midna monitor tab should do with a terminal (`tb monitor advise <midna session | T<n>>`):
//! the rules in the task-board skill's `monitor.md`. The board already moves most task terminals along
//! by itself (it screens questions, brings waits back, closes idle terminals, nudges a stopped turn), so
//! a monitor acting on its own there works against it. This maps the terminal to its task and says the
//! one thing a monitor may do: leave it, nudge it with the words given, approve a prompt, close an idle
//! tab whose task is handed in and whose PR only waits on review or CI, or use its own judgment: on a
//! tab that isn't a task's, and on a task tab's permission prompt the board didn't approve, which the
//! monitor answers in the owner's place. A tab still at work keeps its close to the board's idle close.
//! It only reads, but for one mark: a monitor told to leave a permission prompt the board is still
//! reading is noted on the prompt, so the verdict, once it lands, brings that monitor back.

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::{board, code_review, midna, p, prflow, wait_until, waitsfor};

static TASK_REF: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[TtHh]\d+$").unwrap());

/// How far back a repeat of the same API error makes it the owner's rather than a monitor's nudge.
const API_REPEAT_SECS: f64 = 30.0 * 60.0;

/// What a monitor does with the terminal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    Leave,
    Nudge,
    Approve,
    /// An idle tab nothing needs any more: its task is handed in and its PR waits on review or CI.
    Close,
    /// Not a task tab: the monitor's own rules decide.
    Own,
}

impl Action {
    pub fn word(self) -> &'static str {
        match self {
            Action::Leave => "leave",
            Action::Nudge => "nudge",
            Action::Approve => "approve",
            Action::Close => "close",
            Action::Own => "own judgment",
        }
    }
}

/// The state a task terminal is in and what the rules give for it.
#[derive(Debug, Clone, PartialEq)]
pub struct Advice {
    pub state: &'static str,
    pub action: Action,
    pub why: String,
    /// The words to send, for a nudge.
    pub text: Option<String>,
    /// The permission prompt the verdict was given on, which the screen must still show to approve it.
    pub prompt: Option<String>,
}

fn leave(state: &'static str, why: impl Into<String>) -> Advice {
    Advice { state, action: Action::Leave, why: why.into(), text: None, prompt: None }
}

/// The advice for monitor target `target`: a Midna session id, a task ref (`T12`), or the id of the
/// Midna item a note named (`n_…`): a permission prompt's is its terminal's advice, an approval's is
/// about the approval itself. `by` is the monitor's own terminal (empty when it didn't say).
pub fn advise(app: &App, target: &str, by: &str) -> Result<Value> {
    let target = target.trim();
    if target.is_empty() {
        return err(400, "Say which terminal or item: tb monitor advise <midna session id | T<n> | n_id>.");
    }
    if target.starts_with("n_") {
        return advise_item(app, target, by);
    }
    let (task, sid) = if TASK_REF.is_match(target) {
        let t = board::get_task(app, parse_ref_str(target, "task")?.unwrap_or(0))?;
        let sid = midna::tab_terminal(app, &t)?;
        (Some(t), sid)
    } else {
        (task_of_terminal(app, target)?, Some(target.to_string()))
    };
    let session = board::get_session(app, sid.as_deref())?;
    let advice = match &task {
        Some(t) => {
            let advice = for_task(app, t, session.as_ref())?;
            match sid.as_deref() {
                // Left while the board reads the prompt: marked so the verdict brings this monitor back,
                // unless the verdict landed meanwhile, which then gives the advice.
                Some(sid) if advice.state == "prompt" && advice.action == Action::Leave && reading(t, sid) && hold(app, t.id(), sid, by.trim())? => {
                    for_task(app, &board::get_task(app, t.id())?, board::get_session(app, Some(sid))?.as_ref())?
                }
                _ => advice,
            }
        }
        None if session.as_ref().is_some_and(|s| midna::board_tab(s.s("name").unwrap_or(""))) => {
            leave("board_tab", "The board runs this tab (planning, a talk or the Jira desk).")
        }
        None => Advice {
            state: "not_task",
            action: Action::Own,
            why: "No board task runs in this terminal: it's the owner's own. Leave it open and never close or nudge it; for anything else, your own rules and the owner's monitor rules decide.".into(),
            text: None,
            prompt: None,
        },
    };
    let command = match (&advice.text, &sid) {
        (Some(text), Some(sid)) if advice.action == Action::Nudge => Value::String(format!("midna queue add --session {sid} {}", shell_quote(text))),
        (_, Some(sid)) if advice.action == Action::Approve => Value::String(approve_line(app, sid)),
        (_, Some(sid)) if advice.action == Action::Close => Value::String(format!("midna close {sid}")),
        _ => Value::Null,
    };
    Ok(json!({
        "session": sid,
        "task": task.as_ref().map(|t| json!({"ref": rf("task", t.id()), "title": t.v("title"), "status": t.v("status")})),
        "state": advice.state,
        "action": advice.action.word(),
        "why": advice.why,
        "text": advice.text,
        "command": command,
        "prompt": advice.prompt,
    }))
}

/// The advice on Midna item `id`, from a monitor's note. Asked about the tab an approval came from, a
/// monitor would get that tab's state ("a turn is running") and leave the approval, which isn't
/// what the state is about, so an approval gets advice of its own.
fn advise_item(app: &App, id: &str, by: &str) -> Result<Value> {
    let got = midna::call_timeout(app, "needs_you.get", json!({"id": id}), 5.0).map_err(|e| ApiError::new(502, format!("Midna can't say what {id} is: {e}")))?;
    let item = &got["item"];
    let gone = |why: &str| json!({"item": {"id": id}, "session": null, "task": null, "state": "answered", "action": "leave", "why": why, "text": null, "command": null, "prompt": null});
    if got["state"] != "open" || !item.is_object() {
        return Ok(gone("It's already answered or withdrawn: nothing to do."));
    }
    let asker = item["session_id"].as_str().unwrap_or("");
    if item["kind"] == "permission_prompt" && !asker.is_empty() {
        return advise(app, asker, by);
    }
    let title = item["title"].as_str().unwrap_or("").lines().next().unwrap_or("").to_string();
    let summary = json!({"id": id, "kind": item["kind"], "title": title, "asked_by": asker});
    if item["kind"] != "approval" {
        let mut v = gone("Not a prompt or an approval: Midna's note says what it wants.");
        v["item"] = summary;
        v["state"] = json!("other");
        return Ok(v);
    }
    let target = item["approval"]["target_session"].as_str().filter(|s| !s.is_empty()).map(str::to_string);
    let task = match &target {
        Some(t) => task_of_terminal(app, t)?,
        None => None,
    };
    let advice = approval(app, item, target.as_deref(), task.as_ref())?;
    let command = (advice.action == Action::Approve).then(|| format!("midna approve {id} --scope once"));
    Ok(json!({
        "item": summary,
        "session": target,
        "task": task.as_ref().map(|t| json!({"ref": rf("task", t.id()), "title": t.v("title"), "status": t.v("status")})),
        "state": advice.state,
        "action": advice.action.word(),
        "why": advice.why,
        "text": null,
        "command": command,
        "prompt": null,
    }))
}

/// An approval Midna asks a monitor to answer. A force-close of a task tab is the board's to judge:
/// once its task is over the tab holds nothing, while a task still on would lose work the board
/// carries on. Anything else is the monitor's call in the owner's place; Midna itself refuses what a
/// grant may not approve (a human-only action, unless the owner turned that on).
fn approval(app: &App, item: &Value, target: Option<&str>, task: Option<&Row>) -> Result<Advice> {
    let closes = item["approval"]["action"]["value"].as_str().is_some_and(|v| v.trim_start().starts_with("close"));
    let own = |why: String| Advice { state: "approval", action: Action::Own, why, text: None, prompt: None };
    let Some(target) = target.filter(|_| closes) else {
        return Ok(own("An approval for the owner's place: judge what it would do by your rules and the owner's monitor rules, and approve it once if it's safe, else leave it for the owner. Midna refuses what your grant may not answer.".into()));
    };
    let Some(t) = task else {
        let tab = board::get_session(app, Some(target))?;
        if tab.as_ref().is_some_and(|s| midna::board_tab(s.s("name").unwrap_or(""))) {
            return Ok(leave("approval", "It closes a tab the board runs (planning, a talk or the Jira desk): the board closes those itself."));
        }
        return Ok(own(format!(
            "It force-closes {target}, which runs no board task: one of the owner's own terminals. Approve it once only when your rules or the owner's monitor rules say that tab can go; else leave it for the owner."
        )));
    };
    let r = rf("task", t.id());
    if t.s("status") == Some("done") {
        return Ok(Advice {
            state: "approval",
            action: Action::Approve,
            why: format!("It force-closes the tab of {r}, which is over (handed in, merged, failed or dropped): whatever still runs there is work nobody needs, and the board brings the task back in a new tab if its PR has news."),
            text: None,
            prompt: None,
        });
    }
    Ok(leave(
        "approval",
        format!("It force-closes the tab of {r}, which is still on ({}): closing it would stop work the board carries on. The owner decides.", t.st("status")),
    ))
}

/// The task terminal `sid` runs, or ran and still shows: its open task, a done task whose PR it's
/// visiting, a task parked from it with `tb wait-for`, else the task it last handed in.
fn task_of_terminal(app: &App, sid: &str) -> Result<Option<Row>> {
    if let Some(t) = board::task_for_session(app, Some(sid))? {
        return Ok(Some(t));
    }
    if let Some(t) = prflow::visited_by(app, sid)? {
        return Ok(Some(t));
    }
    if let Some(t) = app.db.q1(
        "SELECT * FROM tasks WHERE status = 'queued' AND json_extract(context, '$.parked.session') = ? ORDER BY updated_at DESC LIMIT 1",
        p![sid],
    )? {
        return Ok(Some(t));
    }
    app.db.q1("SELECT * FROM tasks WHERE session_id = ? AND status = 'done' ORDER BY finished_at DESC, id DESC LIMIT 1", p![sid])
}

/// What the rules give for task `t`, whose terminal is `s`.
pub fn for_task(app: &App, t: &Row, s: Option<&Row>) -> Result<Advice> {
    let live = s.filter(|s| s.s("status") != Some("gone"));
    if live.is_some_and(|s| s.s("status") == Some("working")) {
        return Ok(leave("working", "A turn is running."));
    }
    let status = t.st("status");
    match status.as_str() {
        "done" => {
            if midna::pr_asked(t) {
                return Ok(leave("question", "Its PR visit stopped to ask the owner something; the owner answers it."));
            }
            if board::pr_still_open(t) {
                return review_tab(app, t, live);
            }
            return Ok(leave("done", "It's done. The board closes idle task terminals itself, after a checkpoint."));
        }
        "needs" => return needs(app, t, live),
        "queued" if waitsfor::parked(t).is_some() => {
            return Ok(leave("waiting", "It waits for another task (tb wait-for); the board carries it on once that's done."));
        }
        "queued" | "planned" => return Ok(leave("queued", "Its task hasn't started; the board starts it.")),
        _ => {}
    }
    if wait_until::waiting(t) {
        return Ok(leave("waiting", "It waits until a set time (tb wait-until); it wakes itself then."));
    }
    if code_review::in_review(t) {
        return Ok(leave("waiting", "It's in code review; the board carries it on when the review is in."));
    }
    let Some(s) = live else {
        return Ok(leave("lost", "The board has no live terminal for it; it retries on its own, then asks the owner."));
    };
    if board::limited(s) {
        return Ok(leave("limit", "It hit a usage limit; Claude Code carries on at the reset."));
    }
    if board::offline(s) {
        return Ok(leave("offline", "It lost its network connection; Midna resumes it when the network is back."));
    }
    if board::waiting_on_background(s) {
        return Ok(leave("background", "Its own background commands or agents are still running."));
    }
    if on_permission_prompt(app, s)? {
        return Ok(permission(app, t, s));
    }
    if s.s("status") == Some("needs") {
        return Ok(leave("question", "It's waiting on the owner in its terminal; the owner answers it."));
    }
    Ok(leave(
        "idle",
        "Idle after a turn that asked nothing: the board reads the turn and nudges it once itself (Handled for you), then the owner.",
    ))
}

/// The tab of a handed-in task whose PR is in review or CI. Idle with no PR visit on in it, it holds
/// nothing, and kept open it only holds a terminal other work could use: closed. The board brings the
/// work back in a new terminal when the PR has news.
fn review_tab(app: &App, t: &Row, s: Option<&Row>) -> Result<Advice> {
    let Some(s) = s else {
        return Ok(leave("waiting", "Its PR is in review or CI; the board brings the work back when there's news."));
    };
    let sid = s.st("id");
    if board::close_rule(Some(s)) != Some("close") || crate::lines::busy(app, &sid)? || !prflow::visit_done_with(app, t, &sid)? {
        return Ok(leave("waiting", "A visit to its PR is still on in this tab; the board closes it once the visit ends."));
    }
    Ok(Advice {
        state: "in_review",
        action: Action::Close,
        why: "It's handed in and its PR waits on review or CI. Nothing needs this tab: close it so other work can go on; the board brings the work back in a new tab when the PR has news.".into(),
        text: None,
        prompt: None,
    })
}

/// A task on the owner's Needs you list.
fn needs(app: &App, t: &Row, s: Option<&Row>) -> Result<Advice> {
    let reason = t.st("needs_reason");
    Ok(match reason.as_str() {
        "question" | crate::design::REASON => leave("question", "It asked the owner; the board screens the question and sends the answer back."),
        "lost" | "start_failed" => leave("lost", "The board lost its terminal or couldn't start it; it retries on its own, then asks the owner."),
        "offline" => leave("offline", "It lost its network connection; Midna resumes it, then the owner."),
        wait_until::OVERDUE => leave("question", "It missed the time it was waiting for; the owner decides."),
        "api_error" => api_error(app, t)?,
        "attention" => match s.filter(|s| on_permission_prompt(app, s).unwrap_or(false)) {
            Some(s) => permission(app, t, s),
            None => leave("question", "It's waiting on the owner; the owner answers it."),
        },
        _ => leave("question", "It's waiting on the owner; the owner answers it."),
    })
}

/// A permission prompt: approved once when the board's verdict on this very prompt says so, left for
/// the owner when the safety rules keep it theirs (a secret, a lasting grant, a human-only Midna
/// action), and left for now while the board still reads it. Otherwise, the screener's leave or no
/// verdict at all, the monitor answers it in the owner's place on its own judgment. Never denied.
fn permission(app: &App, t: &Row, s: &Row) -> Advice {
    let sid = s.st("id");
    let v = verdict_on(t, Some(sid.as_str()));
    if v.is_none() && reading(t, &sid) {
        return leave(
            "prompt",
            "On a permission prompt the board is still reading: leave it for now; the board sends you a note when its verdict is in. Never deny a task tab's prompt.",
        );
    }
    let prompt = v.as_ref().and_then(|v| v["prompt"].as_str()).map(str::to_string);
    let why = v.as_ref().and_then(|v| v["why"].as_str()).unwrap_or("").to_string();
    match &v {
        Some(v) if v["verdict"] == "approve" => return Advice { state: "prompt", action: Action::Approve, why, text: None, prompt },
        Some(v) if v["source"] == "the safety rules" => {
            return Advice { prompt, ..leave("prompt", format!("Leave it for the owner: {why} Never deny a task tab's prompt.")) };
        }
        _ => {}
    }
    let said = match why.trim_end_matches('.') {
        "" => "The board has no verdict on it".to_string(),
        w => format!("The board's screener didn't approve it ({w})"),
    };
    Advice {
        state: "prompt",
        action: Action::Own,
        why: format!(
            "{said}, so it's yours to answer in the owner's place. Read the whole command first: a long one runs past the top of the screen, so read back (`midna read {sid} --lines 200`) until you've seen where the dialog starts. Approve it once if it's safe by your rules and the owner's monitor rules: `{}`. If it isn't, leave it for the owner. Never deny a task tab's prompt, and never approve one for longer than once.",
            approve_line(app, &sid)
        ),
        text: None,
        prompt,
    }
}

/// Whether the board is still reading the permission prompt task `t` waits on in terminal `sid`: it
/// marked the prompt, has no verdict on it yet and one is still coming.
fn reading(t: &Row, sid: &str) -> bool {
    t.s("status") == Some("needs")
        && board::task_context(t).get("permission").is_some_and(|p| p["sid"] == sid && !p["verdict"].is_string() && p["unread"] != true)
}

/// Notes on task `tid`'s permission prompt in terminal `sid` that monitor `by` (empty: one that didn't
/// say which) is leaving it while the board reads it, so an approve verdict sends it a note
/// (`monitor_tab::verdict_landed`). True when the reading ended meanwhile, so the advice is read again.
fn hold(app: &App, tid: i64, sid: &str, by: &str) -> Result<bool> {
    app.db.tx(|| {
        let t = board::get_task(app, tid)?;
        if !reading(&t, sid) {
            return Ok(true);
        }
        let mut ctx = board::task_context(&t);
        let Some(p) = ctx.get_mut("permission").and_then(|p| p.as_object_mut()) else { return Ok(true) };
        let mut held = str_list(p.get("held"));
        if !held.iter().any(|h| h == by) {
            held.push(by.to_string());
            p.insert("held".into(), json!(held));
            board::save_context(app, tid, &ctx, false)?;
        }
        Ok(false)
    })
}

/// Whether what task `t` waits on is a Claude permission prompt, not a question its agent asked.
pub fn asks_permission(t: &Row) -> bool {
    t.s("status") == Some("needs")
        && t.s("needs_reason") == Some("attention")
        && !crate::ask::is_picker(t)
        && board::task_context(t).get("permission").is_some_and(|p| p["message"].as_str().is_some_and(|m| t.s("question") == Some(m)))
}

/// The board's verdict on the permission prompt task `t` waits on in terminal `sid` (its own when None):
/// `{verdict, why, prompt}`, only while that prompt is the one the task waits on.
pub fn verdict_on(t: &Row, sid: Option<&str>) -> Option<Value> {
    if t.s("status") != Some("needs") || t.s("needs_reason") != Some("attention") {
        return None;
    }
    let p = board::task_context(t).get("permission").cloned()?;
    let sid = sid.or(t.s("session_id"))?;
    let current = p["sid"] == sid && p["message"].as_str() == t.s("question") && p["verdict"].is_string();
    current.then_some(p)
}

/// The task card's waiting line for a permission prompt the board has a verdict on: the prompt, then
/// whether it's safe to approve once or left for the owner, and why.
pub fn permission_line(t: &Row) -> Option<String> {
    let v = verdict_on(t, None)?;
    let why = v["why"].as_str().unwrap_or("").trim_end_matches('.');
    let said = if v["verdict"] == "approve" { "safe to approve once" } else { "left for you" };
    Some(format!("{} · {said}: {why}", t.st("question").trim_end_matches('.')))
}

/// The line that approves the prompt in terminal `sid` once: Midna's own permission item when it has
/// one, else Enter on the dialog's first choice (Yes), once the screen shows the same prompt.
fn approve_line(app: &App, sid: &str) -> String {
    let items = midna::call_timeout(app, "needs_you.list", json!({"session_id": sid}), 5.0).ok();
    let item = items.as_ref().and_then(|v| v.as_array()).and_then(|a| {
        a.iter().find(|n| n["kind"] == "permission_prompt" && n["session_id"] == sid).and_then(|n| n["id"].as_str().map(str::to_string))
    });
    match item {
        Some(id) => format!("midna approve {id} --scope once"),
        None => format!("midna key {sid} enter"),
    }
}

/// A turn stopped on an API error. A passing one (overloaded, a server error, a rate limit) gets one
/// nudge to carry on; a login or account error, or the same error again soon after, is the owner's.
fn api_error(app: &App, t: &Row) -> Result<Advice> {
    let q = t.st("question");
    if q.contains("isn't logged in") || q.contains("account needs attention") {
        return Ok(leave("account", "Its Claude login or account needs the owner."));
    }
    let since = iso(now_ts() - API_REPEAT_SECS);
    let times = app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND kind = 'question' AND text = ? AND at >= ?", p![t.id(), q, since])?;
    if times > 1 {
        return Ok(leave("api_error", "It stopped on the same API error again within 30 minutes; the owner decides."));
    }
    Ok(Advice {
        state: "api_error",
        action: Action::Nudge,
        why: "Its last turn stopped on a passing Claude API error, and nothing else carries it on.".into(),
        text: Some(format!("Carry on with {} where you left off: the last turn stopped on an API error.", rf("task", t.id()))),
        prompt: None,
    })
}

/// Whether terminal `s` sits on a permission prompt: it's waiting on someone, and the last thing its
/// hooks said was Claude asking for permission or Midna lists a permission prompt for it (its note can
/// reach a monitor before the hook reaches the board).
fn on_permission_prompt(app: &App, s: &Row) -> Result<bool> {
    if s.s("status") != Some("needs") {
        return Ok(false);
    }
    let last = app.db.q1("SELECT kind, text FROM session_events WHERE session_id = ? ORDER BY id DESC LIMIT 1", p![s.st("id")])?;
    if last.is_some_and(|e| e.s("kind") == Some("wait") && e.st("text").starts_with("Waiting for permission")) {
        return Ok(true);
    }
    let sid = s.st("id");
    let items = midna::call_timeout(app, "needs_you.list", json!({"session_id": sid}), 5.0).ok();
    Ok(items.as_ref().and_then(|v| v.as_array()).is_some_and(|a| a.iter().any(|n| n["kind"] == "permission_prompt" && n["session_id"] == sid)))
}

fn shell_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', r"'\''"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn task_refs_and_session_ids_read_apart() {
        assert!(TASK_REF.is_match("T12"));
        assert!(TASK_REF.is_match("t7"));
        assert!(!TASK_REF.is_match("44a1f883"));
        assert!(!TASK_REF.is_match("12345678"));
    }

    #[test]
    fn nudge_text_is_quoted_for_the_shell() {
        assert_eq!(shell_quote("it's on"), r"'it'\''s on'");
    }
}

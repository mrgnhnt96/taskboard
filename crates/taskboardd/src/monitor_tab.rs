//! The board's own Midna monitor tab (`tb monitor start|stop|status`), and what any monitor does to
//! task terminals.
//!
//! `start` opens one Claude terminal (like the Jira desk) briefed with the skill's monitor.md: on a task
//! tab it runs `tb monitor advise` first and does only what that says; on any other tab Midna's own
//! monitor rules decide. A monitor grant is human-only in Midna, so the board's call for it becomes the
//! owner's needs-you: scope `all`, until the end of today's work hours. Midna then drives the tab with
//! its notes.
//!
//! Whatever monitor acts on a task terminal (this tab, or a tab the owner granted themselves), Midna's
//! event feed says so: an answer through a grant (`needs_you.resolved`, `session.input_by_agent` with
//! `monitor_grant`), a message a monitor queued (`session.queue`) or a terminal it closed. Each goes in
//! Handled for you by `monitor`. A nudge still queued can be pulled back; the rest already happened.
//!
//! A monitor the owner granted from Midna gets Midna's briefing, not this tab's, so the board keeps one
//! line in Midna's monitor rules (which go in every monitor's briefing) sending task tabs to `tb monitor
//! advise`. A line the owner took out stays out.

use chrono::{Duration, NaiveDateTime, TimeZone};
use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::midna::{self, MidnaError};
use crate::util::*;
use crate::{board, handled, hours, p};

/// The tab's agent and close jobs.
pub const PURPOSE: &str = "monitor_tab";
/// What Handled for you says did it.
pub const BY: &str = "monitor";
/// What the tab's terminal is for, wherever the board shows it.
pub const ROLE: &str = "Watches other terminals for the board";
/// The setting holding the last grant ask: `{session, needs_you, until, at}`.
const ASKED: &str = "monitor_tab_asked";
/// The setting listing terminals with a live monitor grant, as Midna's last session list showed them.
const MONITORS: &str = "midna_monitors";
/// The setting holding the line the board last kept in Midna's monitor rules; empty once the owner
/// took it out or reworded it, and then the board leaves the file alone.
const RULE_KEPT: &str = "monitor_rule_kept";
/// Midna's monitor rules file, in its home.
const RULES_FILE: &str = "monitor-rules.md";
/// A done agent job counts as opening for this long while Midna's sync hasn't seen its terminal.
const SYNC_WAIT_SECS: f64 = 120.0;
/// The grant's length when the work hours are off or already over today.
const FALLBACK_HOURS: i64 = 8;
/// Monitor events older than this on a first read (or after a long gap) are skipped.
const LOOKBACK_SECS: f64 = 3600.0;

static NEEDS_YOU: Lazy<Regex> = Lazy::new(|| Regex::new(r"needs-you ([A-Za-z0-9_-]+)").unwrap());

/// The board's monitor terminals that are open, newest first, and whether one Midna opened isn't
/// synced yet (or its agent job hasn't run).
fn tabs(app: &App) -> Result<(Vec<String>, bool)> {
    let (mut live, mut opening) = (Vec::<String>::new(), false);
    for j in app.db.q("SELECT state, target, updated_at FROM jobs WHERE kind = 'agent' AND purpose = ? ORDER BY id DESC LIMIT 20", p![PURPOSE])? {
        if matches!(j.s("state"), Some("pending" | "running")) {
            opening = true;
            continue;
        }
        if j.s("state") != Some("done") {
            continue;
        }
        let Some(sid) = jloads_obj(j.s("target")).s("session").map(str::to_string) else { continue };
        if live.contains(&sid) || crate::jobs::closing(app, &sid)? {
            continue;
        }
        match board::get_session(app, Some(&sid))? {
            Some(s) if s.s("status") != Some("gone") => live.push(sid),
            Some(_) => {}
            None => opening |= age_secs(j.s("updated_at")).is_some_and(|a| a < SYNC_WAIT_SECS),
        }
    }
    Ok((live, opening))
}

/// The board's monitor terminal, while it's open.
pub fn session(app: &App) -> Result<Option<String>> {
    Ok(tabs(app)?.0.into_iter().next())
}

/// Whether terminal `sid` is (or was) the board's monitor tab.
pub fn is_tab(app: &App, sid: Option<&str>) -> Result<bool> {
    let Some(sid) = sid.filter(|s| !s.is_empty()) else { return Ok(false) };
    Ok(!app
        .db
        .val("SELECT 1 FROM jobs WHERE kind = 'agent' AND purpose = ? AND json_extract(target, '$.session') = ? LIMIT 1", p![PURPOSE, sid])?
        .is_null())
}

/// The tab's briefing: who it is, the rule for task tabs, then the skill's monitor.md.
pub fn intro(app: &App) -> String {
    let tb = board::tb_cmd(app);
    [
        "You are the task board's monitor tab: you watch the owner's other Midna terminals and move them along under the monitor grant the owner gives this terminal.".to_string(),
        "Until the grant comes, there's nothing to do: end your turn. Once it does, Midna types its own monitor briefing here and then a note whenever another tab needs you (`midna skill monitor` has it). Handle each note, end your turn, and the next one comes; never run a watch loop of your own.".into(),
        format!("For a task tab (a terminal the board runs a task in; its name starts with `T<number> ` or `TB `), run `{tb} monitor advise <id>` first and do only what it says: leave it, send the one nudge it gives, approve the one prompt it gives once, or close it when it says close. Never more than that, and never on your own judgment."),
        "Any other tab is the owner's own terminal: leave it open and never close or nudge it. For anything else there, Midna's own monitor rules and the owner's monitor-rules.md decide.".into(),
        "Everything you do to a task tab shows on the board as Handled for you, by monitor.".into(),
        String::new(),
        include_str!("../../../plugin/task-board/skills/task-board/monitor.md").trim().to_string(),
    ]
    .join("\n")
}

/// What the tab may run without asking: the board's advice and the Midna verbs a monitor uses.
pub fn allowed_tools() -> Vec<String> {
    let mut tools = vec!["Bash(tb monitor:*)".to_string()];
    for verb in ["approve", "key", "needs", "read", "get", "list", "procs", "queue add", "queue list", "close", "attention", "skill", "monitor rules"] {
        tools.push(format!("Bash(midna {verb}:*)"));
    }
    tools
}

/// What the tab leaves out: it watches, so it never edits files or hands work to subagents.
pub fn denied_tools() -> Vec<String> {
    ["Agent", "Task", "Skill", "Edit", "Write", "NotebookEdit"].iter().map(|t| t.to_string()).collect()
}

/// Programs a monitor's read may pipe its output into: none of them writes a file or runs another.
const READ_FILTERS: &[&str] = &["grep", "head", "tail", "wc", "jq"];

/// Whether Bash `command` is only a monitor's read of the board: `tb monitor advise <terminal>` or
/// `tb monitor status` (`--json` either way, `tb` by name or path), optionally piped into
/// [`READ_FILTERS`]. The board's PreToolUse hook lets these through without a prompt, in the board's
/// tab and in a monitor the owner granted from Midna alike, so a monitor never waits on the owner to
/// read. Anything else in the command (another program, `$(…)`, a redirect, `;` or `&&`) leaves it
/// to Claude's own check.
pub fn is_read(command: &str) -> bool {
    let c = command.trim();
    if c.is_empty() || c.contains(['\n', '\r', ';', '&', '$', '`', '<', '>', '(', ')', '{', '}', '\\']) {
        return false;
    }
    let mut parts = c.split('|');
    let words: Vec<&str> = parts.next().unwrap_or("").split_whitespace().collect();
    let tb = words.first().map(|w| w.trim_matches(|q| q == '\'' || q == '"')).is_some_and(|w| w == "tb" || (std::path::Path::new(w).has_root() && is_tb(w)));
    let args: Vec<&str> = words.iter().skip(3).copied().filter(|a| *a != "--json").collect();
    let read = tb
        && words.get(1) == Some(&"monitor")
        && match words.get(2).copied() {
            Some("status") => args.is_empty(),
            Some("advise") => args.len() == 1 && !args[0].starts_with('-'),
            _ => false,
        };
    read && parts.all(|p| p.split_whitespace().next().is_some_and(|w| READ_FILTERS.contains(&w)))
}

/// The tab's Claude flags: default permission mode, never the owner's `bypassPermissions`, so only
/// [`allowed_tools`] (and the reads [`is_read`] lets through) run without asking.
fn flags() -> String {
    format!("--permission-mode default --allowedTools '{}' --disallowedTools '{}' {}", allowed_tools().join(","), denied_tools().join(","), midna::NO_SLASH_COMMANDS)
}

fn open(app: &App) -> Result<i64> {
    let flags = flags();
    let id = board::create_job(
        app,
        "agent",
        json!({"cwd": app.cfg.data.to_string_lossy(), "title": "Monitor", "prompt": intro(app), "flags": flags}),
        None,
        PURPOSE,
        Some(json!({})),
    )?;
    app.info(format!("monitor tab: opening its terminal ({})", rf("job", id)));
    Ok(id)
}

/// When the grant should end: the end of today's work hours (extra hours included), or
/// [`FALLBACK_HOURS`] from now when the hours are off or already over.
pub fn grant_until(app: &App, now: &NaiveDateTime) -> NaiveDateTime {
    hours::closes_at(app, now).unwrap_or(*now + Duration::hours(FALLBACK_HOURS))
}

fn rfc3339(dt: &NaiveDateTime) -> String {
    match chrono::Local.from_local_datetime(dt).earliest() {
        Some(t) => t.to_rfc3339(),
        None => format!("{}Z", dt.format("%Y-%m-%dT%H:%M:%S")),
    }
}

/// Asks Midna for terminal `sid`'s monitor grant. Midna keeps it for the owner: the refusal names the
/// needs-you it raised, which the board keeps so `status` can say it's waiting on them.
fn ask_grant(app: &App, sid: &str) -> Result<Value> {
    let until = rfc3339(&grant_until(app, &hours::now_local()));
    let asked = match midna::call_timeout(app, "session.monitor_grant", json!({"id": sid, "scope": "all", "until": until}), 10.0) {
        // Midna let it through as the owner's own call.
        Ok(_) => json!({"session": sid, "until": until, "at": now_iso(), "granted": true}),
        Err(MidnaError::Refused(e)) => match NEEDS_YOU.captures(&e) {
            Some(c) => json!({"session": sid, "until": until, "at": now_iso(), "needs_you": &c[1]}),
            None => {
                // Kept too, so the sync doesn't ask again each round; `start` does.
                app.db.set_setting(ASKED, Some(&json!({"session": sid, "until": until, "at": now_iso(), "error": e}).to_string()))?;
                return err(409, format!("Midna didn't take the grant ask: {e}"));
            }
        },
        Err(MidnaError::Down(e)) => return err(503, format!("Midna isn't reachable: {e}")),
    };
    app.db.set_setting(ASKED, Some(&asked.to_string()))?;
    app.info(format!("monitor tab: asked the owner for {sid}'s monitor grant until {until}"));
    Ok(asked)
}

fn asked(app: &App) -> Value {
    Value::Object(jloads_obj(app.db.get_setting(ASKED).ok().flatten().as_deref()))
}

/// Whether grant ask `a` (the [`ASKED`] setting) ran past the `until` it asked for: a grant given
/// now would end before it starts (Midna turns that down), so the board asks again.
fn lapsed(a: &Value) -> bool {
    a["until"].as_str().and_then(parse_iso).is_some_and(|t| t <= now_ts())
}

/// Terminal `sid`'s monitor grant as Midna has it now: `{scope, until, live}`, or None without one.
fn grant(app: &App, sid: &str) -> Option<Value> {
    let s = midna::call_timeout(app, "session.get", json!({"id": sid}), 5.0).ok()?;
    let g = s.get("monitor_grant").filter(|g| g.is_object())?;
    let live = g["until"].as_str().is_none_or(|u| parse_iso(u).is_some_and(|t| t > now_ts()));
    Some(json!({"scope": g["scope"], "until": g["until"], "granted_at": g["granted_at"], "live": live}))
}

/// `POST /monitor/start`: opens the tab, or with it open and no live grant, asks the owner again.
pub fn start(app: &App) -> Result<Value> {
    let (live, opening) = tabs(app)?;
    match live.first() {
        Some(sid) if grant(app, sid).is_some_and(|g| g["live"] == true) => {}
        Some(sid) => {
            ask_grant(app, sid)?;
        }
        None if opening => {}
        None => {
            app.db.set_setting(ASKED, None)?;
            open(app)?;
            app.wake_runner();
        }
    }
    status(app)
}

/// `POST /monitor/stop`: closes the tab; its grant goes with it.
pub fn stop(app: &App) -> Result<Value> {
    let (live, _) = tabs(app)?;
    app.db.tx(|| {
        for sid in &live {
            board::create_job(app, "close", json!({"session": sid, "force": false, "reason": "Task board: tb monitor stop"}), None, PURPOSE, None)?;
        }
        app.db.x("UPDATE jobs SET state = 'failed', result = 'tb monitor stop' WHERE kind = 'agent' AND purpose = ? AND state = 'pending'", p![PURPOSE])?;
        app.db.set_setting(ASKED, None)
    })?;
    app.wake_runner();
    Ok(json!({"ok": true, "closed": live, "said": if live.is_empty() { "The board's monitor tab isn't open." } else { "Closing the board's monitor tab." }}))
}

/// `GET /monitor/status`: whether the tab is open, its grant and whether the owner was asked for it.
pub fn status(app: &App) -> Result<Value> {
    let (live, opening) = tabs(app)?;
    let sid = live.first().cloned();
    let grant = sid.as_deref().and_then(|s| grant(app, s));
    let asked = asked(app);
    let asked = (sid.is_some() && asked["session"].as_str() == sid.as_deref()).then_some(asked);
    let live = grant.as_ref().is_some_and(|g| g["live"] == true);
    let lapsed = !live && asked.as_ref().is_some_and(lapsed);
    let tab = match (&sid, opening) {
        (Some(_), _) => "open",
        (None, true) => "opening",
        (None, false) => "closed",
    };
    let said = match (&sid, &grant, &asked) {
        (None, ..) if opening => "The board's monitor tab is opening; it asks you for its Midna grant once it's up.".to_string(),
        (None, ..) => "The board's monitor tab isn't open: tb monitor start opens it.".to_string(),
        (Some(_), Some(g), _) if g["live"] == true => format!(
            "The board's monitor tab is open with a live grant ({}){}.",
            g["scope"].as_str().unwrap_or("all"),
            g["until"].as_str().and_then(|u| parse_iso(u)).map(|t| format!(" until {}", local_clock(Some(&iso(t))))).unwrap_or_default()
        ),
        (Some(_), _, Some(a)) if lapsed => format!(
            "The board's monitor tab is open with no live grant: its ask{} ran to {} with no grant, so the board asks you again with Midna's next sync.",
            a["needs_you"].as_str().map(|n| format!(" (needs-you {n})")).unwrap_or_default(),
            local_clock(a["until"].as_str())
        ),
        (Some(_), _, Some(a)) if a["needs_you"].is_string() && grant.is_none() => {
            format!("The board's monitor tab is open and waits on your Midna grant (needs-you {}).", a["needs_you"].as_str().unwrap_or(""))
        }
        (Some(_), ..) => "The board's monitor tab is open with no live grant: tb monitor start asks you for one.".to_string(),
    };
    let name = sid.as_deref().map(|s| board::session_name(app, Some(s), None));
    Ok(json!({"tab": tab, "session": sid, "name": name, "grant": grant, "asked": asked, "lapsed": lapsed, "said": said}))
}

/// Asks for the grant once the tab Midna opened is synced, and again once that ask (or the grant it
/// brought) ran past its `until` with no live grant. Midna withdraws an ask whose time is over, so
/// only the new one waits on the owner. Runs with Midna's sync.
pub fn tick(app: &App) -> Result<()> {
    let Some(sid) = session(app)? else { return Ok(()) };
    let last = asked(app);
    if last["session"].as_str() == Some(sid.as_str()) && (!lapsed(&last) || grant(app, &sid).is_some_and(|g| g["live"] == true)) {
        return Ok(());
    }
    if let Err(e) = ask_grant(app, &sid) {
        app.info(format!("monitor tab: couldn't ask for {sid}'s grant: {}", e.message));
    }
    Ok(())
}

/// The line the board keeps in Midna's monitor rules. Midna puts those rules in every monitor's
/// briefing and in its next note when they change, so a monitor the owner granted themselves asks the
/// board about task tabs too, not only the board's own tab.
pub fn rule(app: &App) -> String {
    format!(
        "Task tabs are the task board's (a name starting `T<number> ` or `TB `): before you act on one, or on any prompt or approval line (it names an `n_` id; for an approval, even one about a tab that isn't the board's), run `{0} monitor advise <that n_ id, else the tab's id>` and do only what it says (leave it, send the one nudge it gives, approve its one prompt or approval once, close it when it says close, or answer the prompt or approval in the owner's place when it says own judgment). Never close, nudge, answer or approve a task tab on your own judgment otherwise; when the board can't be reached, leave it. A tab that isn't the board's is the owner's own terminal: leave it open, and never close or nudge it.",
        board::tb_cmd(app)
    )
}

fn has_rule(text: &str, line: &str) -> bool {
    let item = format!("- {line}");
    text.lines().any(|l| l.trim_end() == item)
}

/// Monitor rules `text` without the board's `line`: the owner's own words.
pub fn owners_rules(text: &str, line: &str) -> String {
    let item = format!("- {line}");
    text.lines().filter(|l| l.trim_end() != item).collect::<Vec<_>>().join("\n").trim().to_string()
}

/// What keeping the board's `line` in monitor rules `text` takes, given the line it `last` kept: the
/// file's new text when it changes, and the setting's new value. A line the board kept that's gone
/// (or reworded) is the owner's call, so it isn't put back.
fn keep(text: &str, line: &str, last: Option<&str>) -> (Option<String>, Option<String>) {
    if has_rule(text, line) {
        return (None, Some(line.to_string()));
    }
    match last {
        None => {
            let mut out = text.to_string();
            if !out.is_empty() && !out.ends_with('\n') {
                out.push('\n');
            }
            out.push_str(&format!("- {line}\n"));
            (Some(out), Some(line.to_string()))
        }
        Some("") => (None, None),
        Some(old) if has_rule(text, old) => {
            let item = format!("- {old}");
            let mut out = text.lines().map(|l| if l.trim_end() == item { format!("- {line}") } else { l.to_string() }).collect::<Vec<_>>().join("\n");
            out.push('\n');
            (Some(out), Some(line.to_string()))
        }
        Some(_) => (None, Some(String::new())),
    }
}

/// Keeps the board's [`rule`] in the monitor rules of the Midna `info` describes (`daemon.info`).
/// Runs with Midna's sync, now and then.
pub fn keep_rule(app: &App, info: &Value) -> Result<()> {
    let Some(home) = info["home"].as_str().map(std::path::Path::new).filter(|h| h.is_dir()) else { return Ok(()) };
    let path = home.join(RULES_FILE);
    let text = std::fs::read_to_string(&path).unwrap_or_default();
    let line = rule(app);
    let last = app.db.get_setting(RULE_KEPT)?;
    let (new_text, kept) = keep(&text, &line, last.as_deref());
    if let Some(t) = new_text {
        if let Err(e) = std::fs::write(&path, t) {
            app.info(format!("monitor tab: couldn't keep the board's line in {}: {e}", path.display()));
            return Ok(());
        }
        app.info(format!("monitor tab: told Midna's monitors, in {}, to ask the board about task tabs", path.display()));
    }
    if let Some(k) = kept.filter(|k| last.as_deref() != Some(k.as_str())) {
        if k.is_empty() {
            app.info(format!("monitor tab: the board's line is gone from {}; left out, as the owner has it", path.display()));
        }
        app.db.set_setting(RULE_KEPT, Some(&k))?;
    }
    Ok(())
}

/// Keeps the terminals Midna lists with a live monitor grant, so a message one queues is known as a
/// monitor's. Runs with Midna's sync.
pub fn note_sessions(app: &App, sessions: &[Value]) -> Result<()> {
    let now = now_ts();
    let mut ids: Vec<&str> = sessions
        .iter()
        .filter(|s| s["monitor_grant"].is_object() && s["monitor_grant"]["until"].as_str().is_none_or(|u| parse_iso(u).is_some_and(|t| t > now)))
        .filter_map(|s| s["id"].as_str())
        .collect();
    ids.sort_unstable();
    let list = json!(ids).to_string();
    if app.db.get_setting(MONITORS)?.as_deref() != Some(list.as_str()) {
        app.db.set_setting(MONITORS, Some(&list))?;
    }
    Ok(())
}

/// Whether terminal `sid` is a monitor: the board's tab, or one Midna lists with a live grant.
fn is_monitor(app: &App, sid: &str) -> Result<bool> {
    Ok(listed(app)?.iter().any(|s| s == sid) || is_tab(app, Some(sid))?)
}

fn listed(app: &App) -> Result<Vec<String>> {
    Ok(app.db.get_setting(MONITORS)?.map(|s| str_list(serde_json::from_str::<Value>(&s).ok().as_ref())).unwrap_or_default())
}

/// The board's verdict on task `tid`'s permission prompt in terminal `sid` is in (approve, or the
/// screener's leave, which makes the prompt the monitor's to answer), and the monitors in `held` left that prompt while the board was still reading it. Midna notes a needs-you
/// to a monitor only once, so each that can still approve (one Midna lists with a live grant, or the
/// board's tab while its grant is live) gets a note to ask the board again. An empty entry is a
/// monitor that didn't say which it was: the board's tab.
pub fn verdict_landed(app: &App, tid: i64, sid: &str, held: &[String]) {
    if held.is_empty() {
        return;
    }
    let listed = listed(app).unwrap_or_default();
    let tab = session(app).ok().flatten();
    let mut to: Vec<String> = Vec::new();
    for h in held {
        let m = if h.is_empty() { tab.clone() } else { Some(h.clone()) };
        let Some(m) = m.filter(|m| m != sid && !to.contains(m)) else { continue };
        let live = listed.contains(&m) || (is_tab(app, Some(&m)).unwrap_or(false) && grant(app, &m).is_some_and(|g| g["live"] == true));
        if live {
            to.push(m);
        }
    }
    let tb = board::tb_cmd(app);
    let text = format!(
        "The board has read {}'s permission prompt in terminal {sid}, which you left while it was reading: run `{tb} monitor advise {sid}` and do what it says.",
        rf("task", tid)
    );
    for m in to {
        match midna::call_timeout(app, "queue.add", json!({"session": m, "text": text, "enter": true, "when": {"kind": "idle"}}), 10.0) {
            Ok(_) => app.info(format!("monitor tab: told {m} the verdict on {}'s prompt is in", rf("task", tid))),
            Err(e) => app.info(format!("monitor tab: couldn't tell {m} the verdict on {}'s prompt is in: {e}", rf("task", tid))),
        }
    }
}

/// The Midna event kinds this module reads, besides `session.closed`.
pub const EVENT_KINDS: [&str; 3] = ["needs_you.resolved", "session.input_by_agent", "session.queue"];

/// The task whose terminal `sid` is, finished or not.
fn task_on(app: &App, sid: &str) -> Result<Option<Row>> {
    app.db.q1("SELECT * FROM tasks WHERE session_id = ? ORDER BY updated_at DESC, id DESC LIMIT 1", p![sid])
}

/// The board's verdict on the permission prompt task `t` last waited on in terminal `sid`.
fn board_verdict(t: &Row, sid: &str) -> Option<Value> {
    board::task_context(t).get("permission").filter(|p| p["sid"] == sid && p["verdict"].is_string()).cloned()
}

/// Reads one Midna event for what a monitor did to a task terminal, and records it in Handled for you.
/// Runs inside the event read's transaction.
pub fn midna_event(app: &App, e: &Value) -> Result<()> {
    let (Some(kind), Some(sid)) = (e["kind"].as_str(), e["session_id"].as_str()) else { return Ok(()) };
    let d = &e["data"];
    if kind == "session.queue" && matches!(d["action"].as_str(), Some("sent" | "removed" | "failed" | "cleared")) {
        return queue_left(app, sid, d);
    }
    if age_secs(e["at"].as_str()).is_none_or(|a| a > LOOKBACK_SECS) || e["actor"]["kind"] == "human" {
        return Ok(());
    }
    let by_grant = |v: &Value| v["monitor_grant"]["session"].as_str().map(str::to_string);
    let actor = e["actor"]["session"].as_str().map(str::to_string);
    let monitor = match kind {
        "needs_you.resolved" => by_grant(&d["resolution"]),
        "session.input_by_agent" => by_grant(d),
        "session.queue" | "session.closed" => match actor {
            Some(a) if a != sid && is_monitor(app, &a)? => Some(a),
            _ => None,
        },
        _ => None,
    };
    let Some(monitor) = monitor else { return Ok(()) };
    let Some(t) = task_on(app, sid)? else { return Ok(()) };
    let mut rec = json!({"session": sid, "monitor": monitor, "midna_seq": e["seq"]});
    let text = match kind {
        "needs_you.resolved" => {
            let approved = d["resolution"]["kind"] == "approve";
            let verdict = if approved { "approved" } else { "denied" };
            let item = if d["kind"] == "permission_prompt" { "prompt" } else { "approval" };
            rec["item"] = json!(item);
            rec["verdict"] = json!(verdict);
            rec["needs_you"] = d["id"].clone();
            let what = if item == "prompt" { "its permission prompt" } else { "its approval item" };
            format!("Monitor {verdict} {what}{}", advice(t.clone(), sid, item == "prompt", approved, &mut rec))
        }
        "session.input_by_agent" => match d["key"].as_str() {
            Some(k) => {
                let enter = matches!(k.to_ascii_lowercase().as_str(), "enter" | "return");
                rec["item"] = json!(if enter && board_verdict(&t, sid).is_some() { "prompt" } else { "input" });
                rec["verdict"] = json!(format!("pressed {k}"));
                let at_prompt = rec["item"] == "prompt";
                format!("Monitor pressed {k} in its terminal{}", advice(t.clone(), sid, at_prompt, at_prompt, &mut rec))
            }
            None => {
                let typed = d["text"].as_str().unwrap_or("");
                rec["item"] = json!("input");
                rec["verdict"] = json!(if d["enter"] == true { "sent" } else { "typed" });
                rec["text"] = json!(typed);
                format!("Monitor typed into its terminal: “{}”", short(typed, 160))
            }
        },
        "session.queue" if d["action"] == "added" => {
            let said = d["text"].as_str().unwrap_or("");
            rec["item"] = json!("nudge");
            rec["verdict"] = json!("queued");
            rec["queue_id"] = d["id"].clone();
            rec["text"] = json!(said);
            format!("Monitor nudged it: “{}”", short(said, 160))
        }
        "session.closed" => {
            rec["item"] = json!("close");
            rec["verdict"] = json!("closed");
            "Monitor closed its terminal".to_string()
        }
        _ => return Ok(()),
    };
    handled::record(app, t.id(), BY, &text, rec)?;
    Ok(())
}

/// What the board had said about the prompt the monitor answered, kept on the record, and the words
/// the record adds when the monitor went against it.
fn advice(t: Row, sid: &str, prompt: bool, approved: bool, rec: &mut Value) -> String {
    if !prompt {
        return String::new();
    }
    let Some(v) = board_verdict(&t, sid) else {
        return if approved { " with no verdict from the board".into() } else { String::new() };
    };
    // Not `why`: the app's line shows what the monitor did, not the board's reason.
    rec["advised"] = v["verdict"].clone();
    rec["advised_why"] = v["why"].clone();
    if approved && v["verdict"] != "approve" {
        // The screener's leave makes the prompt the monitor's to answer; only the safety rules keep it the owner's.
        if v["source"] != "the safety rules" {
            return " on its own judgment, where the board's screener didn't approve it".into();
        }
        rec["against"] = json!(true);
        return " though the board left it for you".into();
    }
    if !approved {
        rec["against"] = json!(true);
        return " (the board never denies a task's prompt)".into();
    }
    String::new()
}

/// A queued message left terminal `sid`'s queue (sent, removed, failed, or the queue cleared): a
/// monitor's nudge that was in it can't be pulled back any more.
fn queue_left(app: &App, sid: &str, d: &Value) -> Result<()> {
    let action = d["action"].as_str().unwrap_or("");
    let id = d["id"].as_str().filter(|_| action != "cleared");
    app.db.x(
        "UPDATE events SET data = json_set(data, '$.gone', ?) WHERE kind = ? AND json_extract(data, '$.by') = ? \
         AND json_extract(data, '$.item') = 'nudge' AND json_extract(data, '$.session') = ? AND json_extract(data, '$.gone') IS NULL \
         AND (? IS NULL OR json_extract(data, '$.queue_id') = ?)",
        p![action, handled::KIND, BY, sid, id, id],
    )?;
    Ok(())
}

/// Whether Pull back can still undo this monitor record: only a nudge still in the terminal's queue.
pub fn can_pull(d: &Value) -> bool {
    d["item"] == "nudge" && d["queue_id"].is_string() && d["gone"].is_null()
}

/// `POST /handled/:id/pull-back` for a monitor's record: takes its nudge back out of the terminal's
/// queue before it's sent. None when the record isn't a monitor's.
pub fn pull_back(app: &App, id: i64) -> Result<Option<String>> {
    let Some(e) = app.db.q1("SELECT * FROM events WHERE id = ? AND kind = ?", p![id, handled::KIND])? else { return Ok(None) };
    let d = Value::Object(jloads_obj(e.s("data")));
    if d["by"] != BY {
        return Ok(None);
    }
    if d.get("pulled_at").is_some_and(|v| !v.is_null()) {
        return err(409, "It's already pulled back.");
    }
    if d["item"] != "nudge" {
        return err(409, "The monitor already did that in the terminal; the board can't undo it.");
    }
    if !can_pull(&d) {
        return err(409, "The monitor's nudge already reached the terminal, so there's nothing to pull back.");
    }
    let (sid, qid) = (d["session"].as_str().unwrap_or(""), d["queue_id"].as_str().unwrap_or(""));
    match midna::call_timeout(app, "queue.remove", json!({"session": sid, "id": qid}), 10.0) {
        Ok(_) => {}
        Err(MidnaError::Refused(why)) => return err(409, format!("Midna couldn't take the nudge back: {why}")),
        Err(MidnaError::Down(why)) => return err(503, format!("Midna isn't reachable: {why}")),
    }
    let tid = e.i("task_id").unwrap_or_default();
    app.db.tx(|| {
        app.db.x("UPDATE events SET data = json_set(COALESCE(data, '{}'), '$.pulled_at', ?, '$.gone', 'removed') WHERE id = ?", p![now_iso(), id])?;
        board::log_event(app, tid, board::OWNER, "note", "Pulled back the monitor's nudge from Handled for you before it was sent")
    })?;
    Ok(Some(format!("The monitor's nudge to {} is gone from its queue", rf("task", tid))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_needs_you_id_is_read_off_midnas_refusal() {
        let said = "session.monitor_grant is human only; asked the human to confirm (needs-you n_8f2a)";
        assert_eq!(NEEDS_YOU.captures(said).map(|c| c[1].to_string()).as_deref(), Some("n_8f2a"));
    }

    #[test]
    fn only_a_nudge_still_queued_can_be_pulled() {
        assert!(can_pull(&json!({"item": "nudge", "queue_id": "q_1"})));
        assert!(!can_pull(&json!({"item": "nudge", "queue_id": "q_1", "gone": "sent"})));
        assert!(!can_pull(&json!({"item": "prompt", "verdict": "approved"})));
    }

    #[test]
    fn the_boards_line_is_added_to_the_monitor_rules_once() {
        let (t, k) = keep("- Never approve a git push.", "Ask the board.", None);
        assert_eq!(t.as_deref(), Some("- Never approve a git push.\n- Ask the board.\n"));
        assert_eq!(k.as_deref(), Some("Ask the board."));
        assert_eq!(keep("", "Ask the board.", None).0.as_deref(), Some("- Ask the board.\n"), "a file that isn't there yet gets it");
        let (t, k) = keep("- Ask the board.\n", "Ask the board.", Some("Ask the board."));
        assert!(t.is_none());
        assert_eq!(k.as_deref(), Some("Ask the board."));
    }

    #[test]
    fn a_new_wording_replaces_the_boards_old_line_in_place() {
        let (t, k) = keep("- Ask the board.\n- Never push.\n", "Ask the board first.", Some("Ask the board."));
        assert_eq!(t.as_deref(), Some("- Ask the board first.\n- Never push.\n"));
        assert_eq!(k.as_deref(), Some("Ask the board first."));
    }

    #[test]
    fn a_line_the_owner_took_out_stays_out() {
        let (t, k) = keep("- Never push.\n", "Ask the board.", Some("Ask the board."));
        assert!(t.is_none());
        assert_eq!(k.as_deref(), Some(""));
        let (t, k) = keep("- Never push.\n", "Ask the board.", Some(""));
        assert!(t.is_none() && k.is_none());
    }

    #[test]
    fn the_owners_rules_leave_out_the_boards_line() {
        assert_eq!(owners_rules("- Never push.\n- Ask the board.\n", "Ask the board."), "- Never push.");
        assert_eq!(owners_rules("- Ask the board.\n", "Ask the board."), "");
    }

    #[test]
    fn the_tab_runs_the_boards_advice_and_midnas_monitor_verbs() {
        let tools = allowed_tools();
        assert!(tools.contains(&"Bash(tb monitor:*)".to_string()));
        assert!(tools.contains(&"Bash(midna approve:*)".to_string()));
        assert!(!tools.iter().any(|t| t.contains("monitor grant")), "it never grants itself");
        assert!(denied_tools().contains(&"Edit".to_string()));
    }

    #[test]
    fn a_monitors_reads_of_the_board_run_without_asking() {
        for c in [
            "tb monitor advise 44a1f883",
            "tb monitor advise T12 --json",
            "tb monitor advise --json 44a1f883 | jq .action",
            "tb monitor status",
            "tb monitor status --json | head -20",
            "'/Applications/Taskboard.app/Contents/MacOS/tb' monitor advise 44a1f883 | grep -i nudge | wc -l",
            "  tb monitor status\n",
        ] {
            assert!(is_read(c), "{c}");
        }
    }

    #[test]
    fn anything_more_than_a_read_is_left_to_claudes_check() {
        for c in [
            "tb monitor start",
            "tb monitor stop",
            "tb monitor advise",
            "tb monitor advise a b",
            "tb monitor advise --force a",
            "tb monitor status; rm -rf ~",
            "tb monitor status && tb monitor stop",
            "tb monitor status || true",
            "tb monitor status > out.txt",
            "tb monitor advise $(cat id)",
            "tb monitor advise `id`",
            "tb monitor status | sort -o out.txt",
            "tb monitor status | sh",
            "tb monitor status |",
            "tb monitor status\nrm x",
            "mytb monitor status",
            "tb task show T1",
            "",
        ] {
            assert!(!is_read(c), "{c}");
        }
    }
}

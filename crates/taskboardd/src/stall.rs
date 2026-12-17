//! Idle task terminals that stopped short. A task's terminal that has sat at its prompt `after_mins`
//! after a turn that ended with no question, no `tb submit`/`tb fail`, no wait and nothing on its way to
//! it (a check-in nudge, an answer) is read once per turn: a headless `claude -p` reads the turn's last
//! reply with the task's done-when and says whether the work is finished but not handed in, the agent
//! stopped short, it asked something above its last paragraph, or it's rightly waiting. The first two
//! get one nudge through `deliver.rs`; a buried question goes to the screener as a reply's question
//! does (`reports::screen_reply`); a wait is left alone. When the next idle turn reads the same after a
//! nudge, the owner gets an alert instead of a second nudge. Each nudge, and each buried question the
//! screener answers, is in Handled for you (`handled::record`, by `stall`), and so is the end-of-turn
//! carry-on `reports.rs` sends a turn the board started. The turn a nudge starts gets no end-of-turn
//! carry-on: its next idle read here decides. Nothing is read while work hours are closed, the usage has
//! run out, or the task's goal is paused or set aside.

use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::{board, checkin, deliver, dispatch, handled, handoff, hours, p, runner, transcript};

/// `[stall]` in config.toml.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct StallConfig {
    pub on: bool,
    /// How long a task's terminal sits idle at its prompt before its turn is read.
    pub after_mins: u64,
    pub model: String,
    pub budget_usd: String,
    pub timeout_secs: u64,
}

impl Default for StallConfig {
    fn default() -> Self {
        StallConfig { on: true, after_mins: 10, model: "claude-haiku-5-5".into(), budget_usd: "0.10".into(), timeout_secs: 90 }
    }
}

/// The delivery that tells a finished agent to hand its work in.
pub const SUBMIT: &str = "stall_submit";
/// The delivery that tells an agent that stopped short to carry on.
pub const CARRY_ON: &str = "stall_carry_on";
/// A session's `board_prompt` when the board's idle nudge started its turn.
pub const NUDGE_PROMPT: i64 = 2;
/// What every idle nudge says after the task's marker.
const NUDGE_OPENING: &str = "Board check: this terminal sat idle";
/// The task context key for the last idle turn read: `{session, turn, verdict, why, next, at, acted}`.
const KEY: &str = "stall";
/// What Handled for you says did it.
pub const BY: &str = "stall";
/// How often the loop looks for an idle turn that's due.
const TICK_SECS: f64 = 60.0;
/// How much of the reply's end the model reads.
const REPLY_READ: usize = 6000;

const VERDICTS: &[&str] = &["finished", "stopped_short", "asked", "waiting", "unsure"];

fn verdict_schema() -> Value {
    json!({"type": "object", "required": ["verdict", "why", "next_step", "question"], "properties": {
        "verdict": {"enum": VERDICTS}, "why": {"type": "string"},
        "next_step": {"type": "string"}, "question": {"type": "string"}}})
}

pub fn run(app: std::sync::Arc<App>) {
    while !app.stopping() {
        if app.cfg.stall.on {
            if let Err(e) = tick(&app) {
                app.info(format!("stall: {e}"));
            }
        }
        app.sleep(TICK_SECS);
    }
}

/// One pass: takes down alerts of terminals that moved on, then reads each idle turn that's due.
pub fn tick(app: &App) -> Result<()> {
    clear_moved_on(app)?;
    for (s, t) in runner::task_terminals(app)? {
        if app.stopping() {
            break;
        }
        if !candidate(app, &s, &t)? {
            continue;
        }
        let Some(turn) = turn_of(app, &s) else { continue };
        if read_already(&t, &s.st("id"), &turn) {
            continue;
        }
        let Some(reply) = last_reply(app, &s) else { continue };
        // A reply that ends on a question went to the screener when the turn stopped.
        if crate::reports::ends_on_question(&reply).is_some() {
            continue;
        }
        check(app, &s, &t, &turn, &reply)?;
    }
    Ok(())
}

/// A task terminal the sweep reads: the board opened it for a task that's still working on it, it has
/// sat settled at its prompt `after_mins`, and nothing else has the turn in hand.
fn candidate(app: &App, s: &Row, t: &Row) -> Result<bool> {
    let sid = s.st("id");
    if t.s("status") != Some("working")
        || t.b("lost")
        || t.s("session_id") != Some(sid.as_str())
        || !runner::settled(s)
        || !board::runs_claude(s)
        || board::limited(s)
        || board::compacting_since(s).is_string()
        || crate::wait_until::waiting(t)
        || crate::waitsfor::parked(t).is_some()
        || crate::code_review::in_review(t)
        || crate::idle_close::asked_on(t, Some(&sid))
    {
        return Ok(false);
    }
    if !due(&app.cfg.stall, age_secs(s.s("status_at")).unwrap_or(0.0)) {
        return Ok(false);
    }
    if open_deliveries(app, t.id())? > 0 || !board::opened_by_board(app, Some(&sid))? {
        return Ok(false);
    }
    let goal = board::find_goal(app, t.i("goal_id"))?;
    Ok(hours::open_for(app, Some(t), goal.as_ref()) && !goal.as_ref().is_some_and(|g| g.b("paused") || g.b("deprioritized") || g.b("archived")))
}

/// Whether a terminal idle `idle_secs` is due its read.
pub fn due(cfg: &StallConfig, idle_secs: f64) -> bool {
    idle_secs >= cfg.after_mins as f64 * 60.0
}

fn open_deliveries(app: &App, id: i64) -> Result<i64> {
    app.db.count("SELECT COUNT(*) FROM jobs WHERE kind = ? AND task_id = ? AND state IN ('pending','running')", p![deliver::KIND, id])
}

/// Which turn the terminal sits idle after: when its last prompt came in, from its transcript, or
/// when it went idle when the transcript doesn't say.
fn turn_of(app: &App, s: &Row) -> Option<String> {
    transcript::last_turn(app, s).and_then(|t| t.at.as_str().map(str::to_string)).or_else(|| s.s("status_at").map(str::to_string))
}

/// The last reply in the terminal's conversation.
fn last_reply(app: &App, s: &Row) -> Option<String> {
    let cid = s.s("claude_session_id").filter(|c| !c.is_empty())?;
    let root = &app.cfg.claude_projects;
    let path = transcript::transcript_file(root, s.s("project_path").unwrap_or(""), cid);
    transcript::last_reply_at(root, path.to_str())
}

/// The task's last read, when it was on terminal `sid`.
fn last_read(t: &Row, sid: &str) -> Option<Value> {
    board::task_context(t).get(KEY).filter(|r| r["session"].as_str() == Some(sid)).cloned()
}

/// Whether the task's turn `turn` on terminal `sid` was read already: each turn is read once.
fn read_already(t: &Row, sid: &str, turn: &str) -> bool {
    last_read(t, sid).is_some_and(|r| r["turn"].as_str() == Some(turn))
}

/// Whether a verdict, after the last read, raises an alert rather than a second nudge: the board
/// nudged the turn before and this one reads the same.
pub fn repeats(last: Option<&Value>, verdict: &str) -> bool {
    last.is_some_and(|l| l["acted"] == "nudged" && l["verdict"] == verdict)
}

fn prompt(app: &App, t: &Row, last_prompt: &str, reply: &str, idle_mins: i64) -> Result<String> {
    let owner = &app.cfg.owner;
    let goal = board::find_goal(app, t.i("goal_id"))?;
    let outcome = goal.as_ref().and_then(|g| g.s("outcome")).map(|o| clip(o.trim(), 1500)).filter(|o| !o.is_empty()).unwrap_or_else(|| "(none)".into());
    let detail = clip(t.st("detail").trim(), 2500);
    let n = reply.chars().count();
    let reply: String = reply.chars().skip(n.saturating_sub(REPLY_READ)).collect();
    Ok(format!(
        "A Claude Code agent working on a task has sat idle at its prompt for {idle_mins} minutes. Its turn ended without \
         asking {owner} a question in its last paragraph, without handing the task in (tb submit), giving up (tb fail) or \
         recording a wait (tb wait-for, tb wait-until). Read its last reply against what the task asks and say which it is:\n\
         - finished: the work the task asks for is done (tests run, committed or pushed, or nothing left to change), but the agent never handed it in.\n\
         - stopped_short: the work isn't done and the agent ended its turn anyway: it reported progress, listed next steps, \
         or said what it would do next, without doing it. Name the next step it should take in next_step, in a few words \
         (\"run the stall tests\", \"push the branch\").\n\
         - asked: it asks {owner} something that needs their answer, but above its last paragraph. Put the question in question, \
         as one sentence {owner} could answer.\n\
         - waiting: it is rightly waiting on something outside itself that it named (a CI run, a review, another task, {owner} \
         doing something by hand), or {owner}'s last prompt asked for exactly what the reply gave and nothing more.\n\
         - unsure: you can't tell.\n\
         Give the reason in why, in one plain sentence a person reads at a glance. Leave next_step and question empty when \
         they don't apply.\n\n\
         The task: {}\n\nWhat it asks:\n{detail}\n\nThe goal's done-when:\n{outcome}\n\n\
         The prompt that started the turn:\n{}\n\nThe agent's last reply:\n{reply}",
        t.st("title"),
        clip(last_prompt.trim(), 1500),
    ))
}

fn ask(app: &App, prompt: String) -> Option<Value> {
    let c = &app.cfg.stall;
    let v = checkin::ask_model(app, prompt, &verdict_schema(), &c.model, &c.budget_usd, c.timeout_secs)?;
    v["verdict"].as_str().is_some_and(|x| VERDICTS.contains(&x)).then_some(v)
}

fn check(app: &App, s: &Row, t: &Row, turn: &str, reply: &str) -> Result<()> {
    let sid = s.st("id");
    let idle_mins = (age_secs(s.s("status_at")).unwrap_or(0.0) / 60.0).round() as i64;
    let last_prompt = transcript::last_turn(app, s).map(|t| t.prompt).unwrap_or_default();
    let Some(v) = ask(app, prompt(app, t, &last_prompt, reply, idle_mins)?) else {
        app.info(format!("stall: no verdict for {sid}"));
        return Ok(());
    };
    let mut verdict = v["verdict"].as_str().unwrap_or("unsure").to_string();
    let why = one_line(v["why"].as_str().unwrap_or(""), 300);
    let next = one_line(v["next_step"].as_str().unwrap_or(""), 200);
    let question = v["question"]
        .as_str()
        .map(str::trim)
        .filter(|q| !q.is_empty())
        .map(|q| one_line(q, 300))
        .or_else(|| crate::buried::buried_question(reply, reply));
    let task = t.id();
    let tr = rf("task", task);
    let mut acted = "none";
    if verdict == "asked" {
        match question {
            Some(q) => {
                let name = board::session_name(app, Some(&sid), None);
                match crate::reports::screen_reply(app, task, &sid, &name, &q)? {
                    // The rules answered it, and the answer is on its way: the owner wasn't asked.
                    Some("answered") => {
                        let text = format!("{tr} asked something above its last paragraph while it sat idle; the rules answered it");
                        handled::record(app, task, BY, &text, json!({"item": "stall", "verdict": "asked", "why": why, "question": q}))?;
                        acted = "screened";
                    }
                    Some("ask") => acted = "asked",
                    // The screener reads no question for the owner in it: it stopped short.
                    Some(_) => verdict = "stopped_short".into(),
                    None => return Ok(()),
                }
            }
            None => verdict = "stopped_short".into(),
        }
    }
    // The turn may have moved on while the model read it: what follows belongs to the turn it read.
    app.db.tx(|| {
        let t = board::get_task(app, task)?;
        let now = board::get_session(app, Some(&sid))?;
        let still = now.as_ref().is_some_and(|n| n.s("status") == Some("idle") && n.s("status_at") == s.s("status_at"));
        if acted == "none" && (!still || t.s("status") != Some("working") || t.s("session_id") != Some(sid.as_str()) || open_deliveries(app, task)? > 0) {
            return Ok(());
        }
        let before = last_read(&t, &sid);
        if matches!(verdict.as_str(), "finished" | "stopped_short") {
            acted = if repeats(before.as_ref(), &verdict) { "alerted" } else { "nudged" };
        }
        let mut ctx = board::task_context(&t);
        ctx.insert(
            KEY.into(),
            json!({"session": sid, "turn": turn, "verdict": verdict, "why": why, "next": next, "at": now_iso(), "acted": acted}),
        );
        board::save_context(app, task, &ctx, false)?;
        match acted {
            "nudged" => {
                let text = nudge_text(app, task, &verdict, &why, &next, idle_mins);
                let purpose = if verdict == "finished" { SUBMIT } else { CARRY_ON };
                deliver::add(app, purpose, &text, task, None, None)?;
                handled::record(app, task, BY, &handled_text(&tr, &verdict, idle_mins), json!({"item": "stall", "verdict": verdict, "why": why, "next": next}))?;
            }
            "alerted" => {
                board::log_event(app, task, board::BOARD, "note", &format!("Sat idle again after the board's nudge, still {}: {why}", said(&verdict)))?;
                let text = format!("{tr} sat idle again after the board's nudge, still {}: {why}", said(&verdict));
                let fields = json!({"title": alert_title(&verdict), "detail": why});
                dispatch::add_alert_keyed_with(app, &text, Some(task), t.i("goal_id"), &alert_key(task), fields)?;
            }
            _ => {}
        }
        Ok(())
    })
}

/// "finished but not handed in" or "stopped short".
fn said(verdict: &str) -> &'static str {
    if verdict == "finished" { "finished but not handed in" } else { "stopped short" }
}

fn alert_title(verdict: &str) -> &'static str {
    if verdict == "finished" { "Finished but not handed in" } else { "Stopped short again" }
}

/// The key of the alert a task's repeated stall raises.
fn alert_key(task: i64) -> String {
    format!("stall:{task}")
}

/// What Handled for you says the board did.
fn handled_text(tr: &str, verdict: &str, idle_mins: i64) -> String {
    match verdict {
        "finished" => format!("{tr} sat idle {idle_mins} minutes with its work finished but not handed in; the board told it to submit"),
        _ => format!("{tr} sat idle {idle_mins} minutes after stopping short; the board told it to carry on"),
    }
}

/// The message a terminal that stopped short, or finished without handing in, gets.
pub fn nudge_text(app: &App, task: i64, verdict: &str, why: &str, next: &str, idle_mins: i64) -> String {
    let (owner, tb, tr) = (&app.cfg.owner, board::tb_cmd(app), rf("task", task));
    let why = why.trim().trim_end_matches('.');
    let why = if why.is_empty() { String::new() } else { format!(" ({why})") };
    let body = if verdict == "finished" {
        format!(
            "your last reply reads as finished{why}, but {tr} was never handed in. If it's done, finish it now: rebase, run \
             the tests that cover it, push, and {tb} submit \"<summary>\" --pr-body <file> (or --no-pr \"<why>\" when it ends \
             without a PR). If it isn't done, carry on with what's left."
        )
    } else {
        let next = next.trim().trim_end_matches('.');
        let step = if next.is_empty() { "the next step".to_string() } else { format!("the next step: {next}") };
        format!("{tr} isn't finished and nothing waits on {owner}{why}. Carry on now with {step}.")
    };
    format!(
        "{} {NUDGE_OPENING} {idle_mins} minutes and {body} If you really need {owner}, run {tb} question; \
         if you need another task's work, run {tb} wait-for.",
        handoff::marker(task)
    )
}

/// Whether a turn's prompt is the board's idle nudge.
pub fn is_nudge(prompt: &str) -> bool {
    let p = prompt.trim_start();
    p.starts_with("[task-board:T") && p.split_once("] ").is_some_and(|(_, rest)| rest.starts_with(NUDGE_OPENING))
}

/// Records in Handled for you the board's end-of-turn nudge to a task that stopped, on a turn the board
/// started, with nothing to wait for (`reports::nudge`).
pub fn record_turn_end(app: &App, task: i64) -> Result<i64> {
    let text = format!("{} stopped with nothing to wait for on a turn the board started; the board told it to carry on", rf("task", task));
    let why = "It ended a turn the board started without a question, a wait or a hand-in.";
    handled::record(app, task, BY, &text, json!({"item": "turn_end", "verdict": "stopped_short", "why": why}))
}

/// Takes down the alerts of tasks whose terminal isn't sitting idle on them any more.
fn clear_moved_on(app: &App) -> Result<()> {
    for a in dispatch::alerts(app) {
        let Some(task) = a["key"].as_str().and_then(|k| k.strip_prefix("stall:")).and_then(|t| t.parse::<i64>().ok()) else { continue };
        let t = board::find_task(app, Some(task))?;
        let s = match &t {
            Some(t) => board::get_session(app, t.s("session_id"))?,
            None => None,
        };
        let idle_on_it = t.as_ref().is_some_and(|t| t.s("status") == Some("working")) && s.as_ref().is_some_and(|s| s.s("status") == Some("idle"));
        if !idle_on_it {
            dispatch::clear_alert_key(app, &alert_key(task))?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turn_is_due_after_after_mins_idle() {
        let c = StallConfig::default();
        assert!(!due(&c, 9.0 * 60.0));
        assert!(due(&c, 10.0 * 60.0));
    }

    #[test]
    fn a_second_nudge_on_the_same_verdict_alerts_instead() {
        let nudged = json!({"verdict": "stopped_short", "acted": "nudged"});
        assert!(repeats(Some(&nudged), "stopped_short"));
        assert!(!repeats(Some(&nudged), "finished"), "a different verdict gets its own nudge");
        assert!(!repeats(Some(&json!({"verdict": "stopped_short", "acted": "alerted"})), "stopped_short"));
        assert!(!repeats(None, "stopped_short"));
    }
}

//! Design tasks (`tb task new --kind design`): a task whose work is a design (concepts, a canvas,
//! mockups) rather than code. It stays a task (T<n>) with kind `design`. It ends without a PR, but
//! `tb submit` needs its design attached (`tb attach <link> --kind design`). In a goal it runs first:
//! a build task added to the goal waits for the goal's open design tasks unless it says otherwise.
//!
//! Its `tb submit` doesn't finish it: the submit is held (`tasks.design_approval`) and the task waits for
//! the owner's approval (status `needs`, reason [`REASON`]), its terminal kept. Approval sends the held
//! submit on, which finishes the task and so lets the build tasks waiting on it start; a change request
//! sends the owner's note back to its terminal, which revises the design and submits again. Only the
//! owner approves or asks for changes: from the app, or by telling an agent (`tb design`), which the board
//! checks against their prompts as it checks a start ([`crate::startword`]). The owner may also say a
//! design needs no approval (`--skip-approval` on the task or its goal).

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::board;
use crate::startword::{read_of, Ask, Kind, Prompt, LISTED, NAMED, NAMED_GOAL};
use crate::util::*;
use crate::{fields, human, p, research};

pub const KIND: &str = "design";
pub const ADDED: &[(&str, &str, &str)] = &[("tasks", "design_approval", "TEXT"), ("tasks", "design_skip", "INTEGER"), ("goals", "design_skip", "INTEGER")];
/// `needs_reason` of a design task waiting for the owner's approval.
pub const REASON: &str = "approval";
/// The `deliver` purpose of a change request sent to the design task's terminal.
pub const CHANGES: &str = "design_changes";
/// Marks the held submit the board sends on once the design is approved.
const REPLAY: &str = "design_replay";
/// The context list a task's handoff shows the owner's design notes from.
pub const NOTES: &str = "design_notes";

pub fn is(t: &Row) -> bool {
    t.s("kind") == Some(KIND)
}

/// `kind` from a body: `human`, `design`, `research`, or none for an agent's task.
pub fn clean_kind(v: Option<&Value>) -> Result<Option<&'static str>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(b.then_some(human::KIND)),
        Some(Value::String(s)) => match s.trim().to_lowercase().as_str() {
            "" | "agent" | "none" => Ok(None),
            k if k == human::KIND => Ok(Some(human::KIND)),
            k if k == KIND => Ok(Some(KIND)),
            k if k == research::KIND => Ok(Some(research::KIND)),
            _ => err(400, "A task's kind is design, research, human, or none for an agent's task."),
        },
        _ => err(400, "A task's kind is design, research, human, or none for an agent's task."),
    }
}

/// Sets a task's kind from `tb task set --kind design|research|none`, logging the change. False when it didn't change.
pub fn set(app: &App, t: &Row, v: &Value, who: &str) -> Result<bool> {
    let want = clean_kind(Some(v))?;
    if human::is(t) || want == Some(human::KIND) {
        return err(400, "A human task is made with tb task new --human and stays one; --kind is design, research or none.");
    }
    if want == t.s("kind") {
        return Ok(false);
    }
    // A design or research task ends without a PR; back to none, it ends in one as its project does.
    let ships_pr = want.map(|_| 0);
    board::update_task(app, t.id(), fields!["kind" => want, "ships_pr" => ships_pr])?;
    let text = match (want, t.s("kind")) {
        (Some(KIND), _) => "Made a design task: it ends with its design attached, not a PR",
        (Some(_), _) => "Made a research task: it ends with its findings attached, not a PR",
        (None, Some(research::KIND)) => "No longer a research task",
        (None, _) => "No longer a design task",
    };
    board::log_event(app, t.id(), who, "note", text)?;
    Ok(true)
}

fn design_attachment(app: &App, t: &Row) -> Result<Option<Value>> {
    Ok(board::attachments(app, Some(t.id()), None)?.into_iter().rev().find(|a| a["kind"] == "design"))
}

/// The refusal for `tb submit` on a design task with no design attached.
pub fn refuse_bare_submit(app: &App, t: &Row) -> Result<()> {
    if !is(t) || design_attachment(app, t)?.is_some() {
        return Ok(());
    }
    err(
        409,
        format!(
            "{} is a design task: attach its design (the canvas or mockup link) before you submit: \
             tb attach <link> --kind design --title \"<what it shows>\"",
            rf("task", t.id())
        ),
    )
}

/// The line `tb submit` logs on a design task: the design it ends with.
pub fn done_text(app: &App, t: &Row) -> Result<Option<String>> {
    if !is(t) {
        return Ok(None);
    }
    Ok(design_attachment(app, t)?.map(|a| {
        let title = a["title"].as_str().filter(|s| !s.is_empty()).unwrap_or("Design");
        format!("Design: {title} {}", a["url"].as_str().unwrap_or("")).trim().to_string()
    }))
}

/// The open design tasks in a goal, which its other tasks wait for.
pub fn open_in_goal(app: &App, goal_id: i64, except: i64) -> Result<Vec<i64>> {
    Ok(board::goal_tasks(app, goal_id)?.iter().filter(|o| is(o) && o.id() != except && o.s("status") != Some("done")).map(|o| o.id()).collect())
}

/// What a build task joining a goal waits for: what it waited for already, plus the goal's open design tasks.
pub fn waits_with_goal(app: &App, t: &Row, goal_id: i64) -> Result<Option<String>> {
    if is(t) || human::is(t) || research::is(t) {
        return Ok(t.s("waits_for").map(|s| s.to_string()));
    }
    let mut ids = crate::waitsfor::ids(t);
    for d in open_in_goal(app, goal_id, t.id())? {
        if !ids.contains(&d) && !crate::waitsfor::reaches(app, d, t.id(), &mut vec![])? {
            ids.push(d);
        }
    }
    Ok(if ids.is_empty() { None } else { Some(jdumps(&json!(ids))) })
}

/// The task's approval state: `{state: waiting|approved|changes, round, since, body, note, by, at}`, or null.
fn approval(t: &Row) -> Value {
    t.s("design_approval").and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null)
}

fn save(app: &App, id: i64, v: &Value) -> Result<()> {
    board::update_task(app, id, fields!["design_approval" => jdumps(v)])
}

/// Whether a design task waits for the owner's approval.
pub fn waiting(t: &Row) -> bool {
    is(t) && approval(t)["state"] == "waiting"
}

/// Whether the owner said this design task (or every one in its goal) needs no approval.
pub fn skips(app: &App, t: &Row) -> Result<bool> {
    if t.i0("design_skip") != 0 {
        return Ok(true);
    }
    Ok(board::find_goal(app, t.i("goal_id"))?.is_some_and(|g| g.i0("design_skip") != 0))
}

/// The task's approval for its card: its state and round, and the note of the last approval or change request.
pub fn card(t: &Row) -> Value {
    if !is(t) {
        return Value::Null;
    }
    let a = approval(t);
    let skip = t.i0("design_skip") != 0;
    if a.is_null() && !skip {
        return Value::Null;
    }
    json!({"state": a["state"], "round": a["round"], "since": a["since"], "note": a["note"], "by": a["by"], "at": a["at"], "skip": skip})
}

/// `tb submit` on a design task: held until the owner approves, unless they said it needs none. The
/// task waits on them (Needs you) with its terminal kept; the reply tells the agent to end its turn.
pub fn gate(app: &App, body: &Value, t: &Row, sid: Option<&str>) -> Result<Option<Value>> {
    if !is(t) || body[REPLAY] == true || board::handed_in(t) || skips(app, t)? {
        return Ok(None);
    }
    let a = approval(t);
    // Approved, and its submit turned back after: the next one goes straight through.
    if a["state"] == "approved" {
        return Ok(None);
    }
    let me = rf("task", t.id());
    let owner = app.cfg.owner.clone();
    if a["state"] == "waiting" {
        return err(409, format!("{me} already waits for {owner}'s approval. End your turn: a change request comes back to this terminal."));
    }
    let round = a["round"].as_u64().unwrap_or(0) + 1;
    let mut held = body.clone();
    if let Some(o) = held.as_object_mut() {
        o.remove("at");
        o.insert("task".into(), json!(me));
    }
    let design = done_text(app, t)?.unwrap_or_else(|| "Design".into());
    let question = format!("Approve the design for {me}? {}", design.trim_start_matches("Design: "));
    app.db.tx(|| {
        save(app, t.id(), &json!({"state": "waiting", "round": round, "since": now_iso(), "body": held}))?;
        board::update_task(app, t.id(), fields!["status" => "needs", "needs_reason" => REASON, "question" => question.clone(), "answered_at" => null,
                                                "latest" => format!("Waits for {owner}'s approval")])?;
        if let Some(sid) = sid {
            app.db.x("UPDATE sessions SET status = 'needs' WHERE id = ? AND status != 'gone'", p![sid])?;
        }
        board::log_event(app, t.id(), board::BOARD, "status", &format!("Waits for {owner}'s approval (round {round}). {design}"))
    })?;
    Ok(Some(json!({
        "ok": true, "task": me, "design_approval": true,
        "message": format!(
            "{me}'s design waits for {owner}'s approval; nothing that builds on it starts until then. End your turn now. \
             If {owner} asks for changes, their note comes back to this terminal: revise the design, attach the new version and run tb submit again. \
             Don't build here: the build tasks run in their own terminals."
        ),
    })))
}

fn need_waiting(app: &App, t: &Row) -> Result<()> {
    let me = rf("task", t.id());
    if !is(t) {
        return err(400, format!("{me} isn't a design task."));
    }
    if !waiting(t) {
        let now = match approval(t)["state"].as_str() {
            Some("approved") => "it's approved already".to_string(),
            Some("changes") => "it's being revised after a change request".to_string(),
            _ => "it hasn't been handed in".to_string(),
        };
        return err(409, format!("{me} isn't waiting for {}'s approval: {now}.", app.cfg.owner));
    }
    Ok(())
}

/// Adds the owner's design note to task `id`'s handoff.
fn keep_note(app: &App, t: &Row, entry: &str) -> Result<()> {
    let mut ctx = board::task_context(t);
    let mut notes = str_list(ctx.get(NOTES));
    notes.push(entry.to_string());
    ctx.insert(NOTES.into(), json!(notes));
    board::save_context(app, t.id(), &ctx, true)
}

/// The open tasks that wait for design task `id`: its build tasks.
fn builds_of(app: &App, id: i64) -> Result<Vec<Row>> {
    let rows = app.db.q("SELECT * FROM tasks WHERE waits_for IS NOT NULL AND waits_for != '' AND status != 'done'", p![])?;
    Ok(rows.into_iter().filter(|t| crate::waitsfor::ids(t).contains(&id)).collect())
}

/// The owner approves design task `id`, with an optional note for its build tasks' handoffs. Its held
/// submit goes on, which finishes it and lets the build tasks waiting on it start.
pub fn approve(app: &App, id: i64, note: &str, by: &str) -> Result<()> {
    let t = board::get_task(app, id)?;
    need_waiting(app, &t)?;
    let me = rf("task", id);
    let a = approval(&t);
    let round = a["round"].as_u64().unwrap_or(1);
    let note = note.trim();
    app.db.tx(|| {
        save(app, id, &json!({"state": "approved", "round": round, "at": now_iso(), "by": by, "note": if note.is_empty() { Value::Null } else { json!(note) }}))?;
        let line = if note.is_empty() { format!("Design approved (round {round})") } else { format!("Design approved (round {round}) with notes: {note}") };
        board::log_event(app, id, by, "status", &line)?;
        if !note.is_empty() {
            let entry = format!("From {me}'s approval: “{note}” ({})", local_clock(None));
            for b in builds_of(app, id)? {
                keep_note(app, &b, &entry)?;
                board::log_event(app, b.id(), by, "note", &format!("Design notes from {me}'s approval: {note}"))?;
            }
        }
        Ok(())
    })?;
    let mut body = a["body"].clone();
    if !body.is_object() {
        body = json!({"event": "tb.done", "task": me, "summary": "Design approved"});
    }
    body[REPLAY] = json!(true);
    if let Err(e) = crate::reports::handle(app, body, true) {
        // Approved, but its submit can't finish it yet: the terminal deals with that and submits again.
        let text = format!(
            "[task-board] {} approved {me}'s design, but its tb submit was turned back: {}\nDeal with that, then run tb submit again.",
            app.cfg.owner, e.message
        );
        app.db.tx(|| {
            board::update_task(app, id, fields!["status" => "working", "needs_reason" => null, "question" => null])?;
            crate::dispatch::add_alert(app, &format!("{me}: tb submit was turned back after its design was approved: {}", one_line(&e.message, 300)), Some(id), t.i("goal_id"), None, None)?;
            crate::deliver::add(app, CHANGES, &text, id, None, None).map(|_| ())
        })?;
    }
    Ok(())
}

/// The owner asks for changes to design task `id`: `note` goes back to its terminal (or a new one with
/// its handoff), which revises the design and submits it again for another round.
pub fn changes(app: &App, id: i64, note: &str, by: &str) -> Result<()> {
    let t = board::get_task(app, id)?;
    need_waiting(app, &t)?;
    let note = note.trim();
    let me = rf("task", id);
    if note.is_empty() {
        return err(400, format!("Say what to change in {me}'s design: the note goes to its terminal."));
    }
    let round = approval(&t)["round"].as_u64().unwrap_or(1);
    let owner = app.cfg.owner.clone();
    let message = format!(
        "[task-board] {owner} asked for changes to {me}'s design (round {round}): {note}\n\
         Revise the design here and attach the new version (tb attach <link> --kind design), then run tb submit again: it waits for their approval once more. Don't start building in this conversation."
    );
    let live = board::live_session(app, &t)?.is_some();
    app.db.tx(|| {
        save(app, id, &json!({"state": "changes", "round": round, "at": now_iso(), "by": by, "note": note}))?;
        keep_note(app, &t, &format!("Changes asked after round {round}: “{note}” ({})", local_clock(None)))?;
        board::log_event(app, id, by, "status", &format!("Changes asked for the design (round {round}): {note}"))?;
        if live {
            board::update_task(app, id, fields!["status" => "working", "needs_reason" => null, "question" => null, "answered_at" => now_iso(), "latest" => "Revising the design"])?;
            crate::deliver::add(app, CHANGES, &message, id, None, None)?;
            return Ok(());
        }
        let pickup = if matches!(t.s("pickup"), Some("manual") | Some("attach")) { "new".to_string() } else { t.st("pickup") };
        board::update_task(
            app,
            id,
            fields!["status" => "queued", "needs_reason" => null, "question" => null, "lost" => 0, "session_id" => null, "answered_at" => now_iso(),
                    "pickup" => pickup, "latest" => "Changes asked; it starts again from its handoff."],
        )?;
        crate::deliver::answer_in_new_tab(app, &board::get_task(app, id)?, &message).map(|_| ())
    })
}

/// Refuses `--skip-approval` on task `t` (with `body`, the change that comes with it) unless it is or
/// becomes a design task and, to turn it on, the owner said so.
pub fn refuse_skip(app: &App, t: &Row, on: bool, body: &Value, word: &Word) -> Result<()> {
    let me = rf("task", t.id());
    let design = match body.get("kind").filter(|k| !k.is_null()) {
        Some(k) => clean_kind(Some(k))? == Some(KIND),
        None => is(t),
    };
    if on && !design {
        return err(400, format!("--skip-approval is for a design task; {me} isn't one (--kind design)."));
    }
    if on {
        word.refuse(app, &format!("skips the approval of {me}'s design"), &format!("skip the design approval for {me}"), |p| skip_word_in(p, t.id(), t.i("goal_id")))?;
    }
    Ok(())
}

/// Sets or clears whether task `id` skips the owner's approval of its design, once [`refuse_skip`] let it.
pub fn set_skip(app: &App, id: i64, on: bool, who: &str) -> Result<()> {
    let t = board::get_task(app, id)?;
    if (t.i0("design_skip") != 0) == on {
        return Ok(());
    }
    board::update_task(app, id, fields!["design_skip" => on as i64])?;
    board::log_event(app, id, who, "note", if on { "Its design needs no approval: it finishes when it's handed in" } else { "Its design waits for approval again" })?;
    Ok(())
}

/// Sets or clears whether every design task in goal `g` skips the owner's approval, on their word.
pub fn set_goal_skip(app: &App, g: &Row, on: bool, word: &Word) -> Result<()> {
    let me = rf("goal", g.id());
    if on {
        word.refuse(app, &format!("skips the design approvals in {me}"), &format!("skip the design approval for {me}"), |p| goal_skip_word_in(p, g.id()))?;
    }
    app.db.x("UPDATE goals SET design_skip = ? WHERE id = ?", p![on as i64, g.id()])?;
    Ok(())
}

/// Who asks for an owner's action on a design: the app, or an agent's terminal (`via`), where the board
/// reads the owner's prompts for their word.
pub enum Word {
    App,
    Terminal(String),
    Nobody,
}

impl Word {
    /// From an API call: the app (`?from=app`), the terminal it names (`by_session`), or no one it can check.
    pub fn of(from_app: bool, body: &Value) -> Word {
        Word::from(from_app, &body_str(body, "by_session"))
    }

    /// The app, or the agent terminal `via` (empty for none).
    pub fn from(from_app: bool, via: &str) -> Word {
        if !via.is_empty() {
            Word::Terminal(via.to_string())
        } else if from_app {
            Word::App
        } else {
            Word::Nobody
        }
    }

    /// Refuses `what` unless it's the app or the owner said so in the terminal (`found` finds their prompt).
    fn refuse(&self, app: &App, what: &str, say: &str, found: impl Fn(&[Prompt]) -> Option<usize>) -> Result<()> {
        let owner = app.cfg.owner.clone();
        match self {
            Word::App => Ok(()),
            Word::Nobody => err(403, format!("Only {owner} {what}: from the app, or by telling an agent in a terminal.")),
            Word::Terminal(sid) => {
                let prompts = crate::startword::prompts(app, sid)?;
                if found(&prompts).is_some() {
                    return Ok(());
                }
                err(
                    403,
                    format!(
                        "Only {owner} {what}, and nobody in this terminal's conversation said so, so nothing changed. \
                         {owner} can do it in the app, or say so here (\"{say}\"); tell them that once."
                    ),
                )
            }
        }
    }

    /// The name the action is logged under.
    pub fn who(&self, app: &App) -> String {
        match self {
            Word::Terminal(sid) => format!("{} via {}", app.cfg.owner, board::session_name(app, Some(sid), None)),
            _ => format!("{} in the app", app.cfg.owner),
        }
    }
}

/// The owner's approval or change request for design task `id`, from the app or on their word in a
/// terminal: `action` is `approve` (with an optional note) or `changes` (with a note).
pub fn owner_act(app: &App, id: i64, action: &str, word: &Word, note: &str) -> Result<()> {
    let t = board::get_task(app, id)?;
    need_waiting(app, &t)?;
    let me = rf("task", id);
    let own = matches!(word, Word::Terminal(sid) if t.s("session_id") == Some(sid.as_str()));
    match action {
        "approve" => {
            word.refuse(app, &format!("approves {me}'s design"), &format!("approve {me}"), |p| word_in(&APPROVES, p, id, own))?;
            approve(app, id, note, &word.who(app))
        }
        "changes" => {
            word.refuse(app, &format!("asks for changes to {me}'s design"), &format!("request changes on {me}: …"), |p| word_in(&CHANGE_ASKS, p, id, own))?;
            changes(app, id, note, &word.who(app))
        }
        _ => err(404, "A design is approved (approve) or sent back for changes (changes)."),
    }
}

/// A design ask that doesn't name its task: "the design", "this mockup", "it".
const UNNAMED_DESIGN: &str =
    r"(?:(?:the|this|that|your|its|my|our)\s+(?:new\s+|latest\s+|final\s+|revised\s+)?(?:design|designs|mockups?|canvas|concepts?|one|task)|it|this|that)";
/// "The design for T8": what may come before the task an ask names.
const DESIGN_OF: &str = r"(?:(?:the\s+|your\s+)?(?:design|mockups?|canvas)\s+(?:for|of|in)\s+)?";
const APPROVE_VERB: &str = r"(?:approve|sign\s+off\s+on|green[\s-]?light|accept)";

/// Approvals of a design (`tb design approve`): "approve T8", "approve the design for T8", "sign off on it".
pub static APPROVES: Lazy<Kind> = Lazy::new(|| {
    let on = format!(r"(?:\b{APPROVE_VERB}\s+(?:{DESIGN_OF}{LISTED}(?P<named>{NAMED})|(?P<unnamed>{UNNAMED_DESIGN})))");
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Tt](\d+)\b").unwrap(), goal: false }
});

/// Change requests on a design (`tb design changes`): "request changes on T8", "send T8 back", "revise the design".
pub static CHANGE_ASKS: Lazy<Kind> = Lazy::new(|| {
    let on = format!(
        r"(?:\b(?:request|ask\s+for|want)\s+(?:some\s+|a\s+few\s+)?changes\s+(?:on|to|for|in)\s+(?:{DESIGN_OF}{LISTED}(?P<named>{NAMED})|(?P<unnamed>{UNNAMED_DESIGN}))|\bsend\s+(?:{DESIGN_OF}{LISTED}(?P<named2>{NAMED})|(?P<unnamed2>{UNNAMED_DESIGN}))\s+back|\b(?:revise|rework|redo)\s+(?:{DESIGN_OF}{LISTED}(?P<named4>{NAMED})|(?P<unnamed4>{UNNAMED_DESIGN})))"
    );
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Tt](\d+)\b").unwrap(), goal: false }
});

const APPROVAL: &str = r"(?:the\s+|my\s+|your\s+|its\s+)?(?:design\s+)?approvals?";

/// Skips of a design's approval (`--skip-approval`): "skip the approval for T8", "skip design approval".
pub static SKIPS: Lazy<Kind> = Lazy::new(|| {
    let on = format!(
        r"(?:\bskip\s+{APPROVAL}\s+(?:for|on|of|in)\s+(?:{DESIGN_OF}{LISTED}(?P<named>{NAMED})|(?P<unnamed>{UNNAMED_DESIGN}))|\bskip\s+(?P<unnamed2>{APPROVAL}))"
    );
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Tt](\d+)\b").unwrap(), goal: false }
});

/// Skips of the design approvals in a goal: "skip design approval for G4", "skip the approvals in this goal".
/// A bare "skip the approval" isn't one.
pub static GOAL_SKIPS: Lazy<Kind> = Lazy::new(|| {
    // Only a goal it names, or "this goal": a bare "skip the approval" means the one design it's about.
    let unnamed = r"(?:(?:the|this|that|your|its|my|our)\s+goal)";
    let on = format!(
        r"(?:\bskip\s+{APPROVAL}\s+(?:for|on|of|in)\s+(?:(?:the\s+|all\s+(?:the\s+)?|every\s+)?designs?\s+(?:for|of|in)\s+)?(?:{LISTED}(?P<named>{NAMED_GOAL})|(?P<unnamed>{unnamed})))"
    );
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Gg](\d+)\b").unwrap(), goal: true }
});

/// Which prompt, newest first, is the owner's word for `k` on task `id`: one that names it, or the latest
/// of theirs, when it names no task and means this one (the terminal's own task, or the last one talked of).
pub fn word_in(k: &Kind, prompts: &[Prompt], id: i64, own: bool) -> Option<usize> {
    let latest = prompts.iter().position(|p| !p.boards());
    for (i, p) in prompts.iter().enumerate() {
        if p.boards() {
            continue;
        }
        let unnamed = |a: &Ask| !matches!(a, Ask::Named(_)) && Some(i) == latest && (own || p.talked.last() == Some(&id));
        match read_of(k, &p.text).word_for(id, unnamed) {
            Some(true) if p.clipped => {}
            Some(true) => return Some(i),
            Some(false) => return None,
            None => {}
        }
    }
    None
}

/// The owner's word to skip the approval of design task `id` (0 for one being made), or of every design
/// in its goal.
pub fn skip_word_in(prompts: &[Prompt], id: i64, goal: Option<i64>) -> Option<usize> {
    word_in(&SKIPS, prompts, id, true).or_else(|| goal.and_then(|g| goal_skip_word_in(prompts, g)))
}

/// The owner's word to skip the design approvals in goal `g`: one that names it, or the latest of theirs.
pub fn goal_skip_word_in(prompts: &[Prompt], g: i64) -> Option<usize> {
    word_in(&GOAL_SKIPS, prompts, g, true)
}

/// `--skip-approval` on a task being made (`tb task new`): only on the owner's word, which can't name
/// the task yet.
pub fn refuse_new_skip(app: &App, body: &Value, word: &Word, goal: Option<i64>) -> Result<()> {
    if !as_bool(body.get("skip_approval"), false) {
        return Ok(());
    }
    if clean_kind(body.get("kind"))? != Some(KIND) {
        return err(400, "--skip-approval is for a design task: add --kind design.");
    }
    word.refuse(app, "skips the approval of a design", "skip the design approval", |p| skip_word_in(p, 0, goal))
}

/// Marks the tasks just made (`refs`) as skipping approval, once [`refuse_new_skip`] let it through.
pub fn skip_made(app: &App, body: &Value, refs: &[Value], who: &str) -> Result<()> {
    if !as_bool(body.get("skip_approval"), false) {
        return Ok(());
    }
    for r in refs {
        let id = r.as_str().and_then(|s| s.trim_start_matches(['T', 't']).parse::<i64>().ok());
        if let Some(id) = id {
            board::update_task(app, id, fields!["design_skip" => 1])?;
            board::log_event(app, id, who, "note", "Its design needs no approval: it finishes when it's handed in")?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn says(k: &Kind, text: &str, id: i64) -> Option<bool> {
        read_of(k, text).word_for(id, |_| true)
    }

    #[test]
    fn owner_words_for_a_design() {
        assert_eq!(says(&APPROVES, "approve T8", 8), Some(true));
        assert_eq!(says(&APPROVES, "ok, approve the design for T8 please", 8), Some(true));
        assert_eq!(says(&APPROVES, "sign off on it", 8), Some(true));
        assert_ne!(says(&APPROVES, "approve T9", 8), Some(true), "another task");
        assert_eq!(says(&APPROVES, "what does T8 look like?", 8), None);

        assert_eq!(says(&CHANGE_ASKS, "request changes on T8: bigger buttons", 8), Some(true));
        assert_eq!(says(&CHANGE_ASKS, "send it back", 8), Some(true));
        assert_eq!(says(&CHANGE_ASKS, "revise the design", 8), Some(true));
        assert_eq!(says(&CHANGE_ASKS, "approve T8", 8), None);

        assert_eq!(says(&SKIPS, "skip the approval for T8", 8), Some(true));
        assert_eq!(says(&SKIPS, "skip design approval", 0), Some(true));
        assert_eq!(says(&SKIPS, "make a design task", 0), None);
        assert_eq!(says(&GOAL_SKIPS, "skip design approval for G4", 4), Some(true));
        assert_eq!(says(&GOAL_SKIPS, "skip the approvals for all the designs in this goal", 4), Some(true));
        assert_eq!(says(&GOAL_SKIPS, "skip the approval for T8", 4), None, "one design's skip isn't the goal's");
        assert_eq!(says(&GOAL_SKIPS, "skip design approval", 4), None);
    }
}

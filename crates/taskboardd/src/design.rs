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
//!
//! Versions: `tb attach --kind design --version <v>` names the version the link shows (an artifact
//! version id or a revision label); with none, a round's design is "round <n>". Approval pins the
//! version on the design task, and each build task waiting on it records the pinned version when it
//! starts (`tasks.design_built`). When a later version is approved, every build task that recorded an
//! older one is flagged built from an older design (`tasks.design_outdated`), with a Needs you item that
//! offers redo, adjust or keep; the owner's pick settles it ([`settle`]). An approved design can be sent
//! back for changes after it's done, which is how a later version comes to be approved.

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::board;
use crate::reply_files::{self, Named};
use crate::startword::{read_of, Ask, Kind, Prompt, LISTED, NAMED, NAMED_GOAL};
use crate::util::*;
use crate::{brainstorm, fields, human, p, research};

pub const KIND: &str = "design";
pub const ADDED: &[(&str, &str, &str)] = &[
    ("tasks", "design_approval", "TEXT"),
    ("tasks", "design_skip", "INTEGER"),
    ("goals", "design_skip", "INTEGER"),
    ("attachments", "version", "TEXT"),
    ("tasks", "design_built", "TEXT"),
    ("tasks", "design_outdated", "TEXT"),
];
/// `needs_reason` of a design task waiting for the owner's approval.
pub const REASON: &str = "approval";
/// The `deliver` purpose of a change request sent to the design task's terminal.
pub const CHANGES: &str = "design_changes";
/// Marks the held submit the board sends on once the design is approved.
const REPLAY: &str = "design_replay";
/// The context list a task's handoff shows the owner's design notes from.
pub const NOTES: &str = "design_notes";
/// The key of a build task's Needs you item for being built from an older design: this and its ref.
pub const OUTDATED_KEY: &str = "design-outdated:";

pub fn is(t: &Row) -> bool {
    t.s("kind") == Some(KIND)
}

/// Whether task `t`'s submit waits for the owner's review: a design, or a brainstorm ([`brainstorm`]).
/// Both share the approval flow (`tasks.design_approval`, [`gate`], [`approve`], [`changes`]); the build
/// side (build tasks, versions, outdated builds, skipping) is a design's alone.
pub fn reviewed(t: &Row) -> bool {
    is(t) || brainstorm::is(t)
}

/// What the owner reviews on task `t`: "design" or "brainstorm".
fn noun(t: &Row) -> &'static str {
    if brainstorm::is(t) {
        brainstorm::KIND
    } else {
        "design"
    }
}

/// The top folders a repository keeps its designs in (the design skills' specs, screens, theme and
/// lessons). A design task's commits take files in these and nothing else.
pub const DESIGN_DIRS: &[&str] = &["design", "designs"];
/// What a design task's own branch is named after, when its design files need one.
pub const BRANCH_PREFIX: &str = "design/";

/// Whether `rel`, a path from the repository's top folder, is a design file: one in [`DESIGN_DIRS`].
pub fn is_design_file(rel: &str) -> bool {
    let rel = rel.trim_start_matches("./");
    rel.split_once('/').is_some_and(|(top, rest)| DESIGN_DIRS.contains(&top) && !rest.is_empty())
}

/// Whether `name` is a branch a design task may make: one for its design files, named `design/<slug>`.
pub fn is_design_branch(name: &str) -> bool {
    name.strip_prefix(BRANCH_PREFIX).is_some_and(|slug| !slug.is_empty())
}

/// How a design task ends, for its handoff: the design, never the build, even once approved.
pub fn how_it_ends(owner: &str) -> String {
    format!(
        "It's a design task: its work is the design, attached with tb attach <link> --kind design, then tb submit, which waits for \
         {owner}'s approval. It never builds the feature, before or after approval: the build is a separate task, which the board \
         starts in its own terminal once {owner} approves. Where this task's detail says to build after approval, that's the build \
         task's work, not this terminal's. Commit only the design's own files here (under {}/), on a branch named {BRANCH_PREFIX}<slug> \
         if they need one; the board refuses any other commit, branch or worktree.",
        DESIGN_DIRS.join("/ or ")
    )
}

/// The refusal the hook gives design task `task` for `what`, a commit, branch or worktree that builds.
pub fn build_refusal(task: &str, what: &str, owner: &str, tb: &str) -> String {
    format!(
        "{task} is a design task, so it doesn't build, before or after approval ({what}). The build is a separate task: the board \
         starts it in its own terminal once {owner} approves the design, and it builds there from the attached design. Here, \
         attach the design ({tb} attach <link> --kind design) and {tb} submit. Commits here take only the design's own files \
         (under {}/), on a branch named {BRANCH_PREFIX}<slug> if they need one; leave other changes uncommitted, and stage only the \
         design files (git add design/…) before you commit.",
        DESIGN_DIRS.join("/ or ")
    )
}

/// `kind` from a body: `human`, `design`, `research`, `brainstorm`, or none for an agent's task.
pub fn clean_kind(v: Option<&Value>) -> Result<Option<&'static str>> {
    match v {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(b.then_some(human::KIND)),
        Some(Value::String(s)) => match s.trim().to_lowercase().as_str() {
            "" | "agent" | "none" => Ok(None),
            k if k == human::KIND => Ok(Some(human::KIND)),
            k if k == KIND => Ok(Some(KIND)),
            k if k == research::KIND => Ok(Some(research::KIND)),
            k if k == brainstorm::KIND => Ok(Some(brainstorm::KIND)),
            _ => err(400, "A task's kind is design, research, brainstorm, human, or none for an agent's task."),
        },
        _ => err(400, "A task's kind is design, research, brainstorm, human, or none for an agent's task."),
    }
}

/// Why a design task can't be without a goal, and what to do instead.
pub const GOALLESS: &str = "A design task needs a goal: approving it starts the build tasks that follow it in that goal, so with \
     none, nothing would start. Make the goal first (tb goal new), then put the design task and its build tasks in it (--goal G<n>).";

/// Refuses a design task (`kind`) that would end up in no goal (`goal`): made with none, made a design
/// while in none, or moved out of its goal. Its approval starts the build tasks waiting on it in its goal;
/// with no goal there are none, and its agent ends up building the feature itself.
pub fn refuse_goalless(kind: Option<&str>, goal: Option<i64>) -> Result<()> {
    if kind == Some(KIND) && goal.is_none() {
        return err(400, GOALLESS);
    }
    Ok(())
}

/// Sets a task's kind from `tb task set --kind design|research|brainstorm|none`, logging the change. False when it didn't change.
pub fn set(app: &App, t: &Row, v: &Value, who: &str) -> Result<bool> {
    let want = clean_kind(Some(v))?;
    if human::is(t) || want == Some(human::KIND) {
        return err(400, "A human task is made with tb task new --human and stays one; --kind is design, research, brainstorm or none.");
    }
    if want == t.s("kind") {
        return Ok(false);
    }
    // A design, research or brainstorm task ends without a PR; back to none, it ends in one as its project does.
    let ships_pr = want.map(|_| 0);
    board::update_task(app, t.id(), fields!["kind" => want, "ships_pr" => ships_pr])?;
    let text = match (want, t.s("kind")) {
        (Some(KIND), _) => "Made a design task: it ends with its design attached, not a PR",
        (Some(brainstorm::KIND), _) => "Made a brainstorm task: it ends with what it came up with attached, once the owner approves it",
        (Some(_), _) => "Made a research task: it ends with its findings attached, not a PR",
        (None, Some(research::KIND)) => "No longer a research task",
        (None, Some(brainstorm::KIND)) => "No longer a brainstorm task",
        (None, _) => "No longer a design task",
    };
    board::log_event(app, t.id(), who, "note", text)?;
    Ok(true)
}

fn design_attachment(app: &App, t: &Row) -> Result<Option<Value>> {
    Ok(board::attachments(app, Some(t.id()), None)?.into_iter().rev().find(|a| a["kind"] == "design"))
}

/// The version a design attachment names (`tb attach --version`), one line; refused on any other kind.
pub fn clean_version(kind: &str, v: &str) -> Result<Option<String>> {
    let v = one_line(v, 120);
    if v.is_empty() {
        return Ok(None);
    }
    if kind != KIND {
        return err(400, "--version is for a design (--kind design): the version of the design its link shows.");
    }
    Ok(Some(v))
}

/// Names the version of design attachment `aid`; none keeps the one it has.
pub fn set_version(app: &App, aid: i64, v: Option<&str>) -> Result<()> {
    if let Some(v) = v {
        app.db.x("UPDATE attachments SET version = ? WHERE id = ?", p![v, aid])?;
    }
    Ok(())
}

/// The version of the design the task has attached now, as `tb attach --version` named it.
fn version_of(app: &App, t: &Row) -> Result<Option<String>> {
    Ok(design_attachment(app, t)?.and_then(|a| a["version"].as_str().filter(|v| !v.is_empty()).map(str::to_string)))
}

/// The version round `round` of a design hands in: the one attached, or "round <n>" when none was named.
fn version_label(app: &App, t: &Row, round: u64) -> Result<String> {
    Ok(version_of(app, t)?.unwrap_or_else(|| format!("round {round}")))
}

/// The version the owner approved, pinned on design task `t`; none until it's approved.
pub fn pinned(t: &Row) -> Option<String> {
    let a = approval(t);
    (a["state"] == "approved").then(|| a["version"].as_str().map(str::to_string)).flatten()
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

/// Whether a build task follows design task `t`: an open task that waits for it, directly or through
/// another task, or one built from an earlier version of it (approving a new version flags that one).
fn has_build(app: &App, t: &Row) -> Result<bool> {
    let id = t.id();
    let build = |o: &Row| !is(o) && !human::is(o) && !research::is(o) && !brainstorm::is(o);
    if builds_of(app, id)?.iter().any(build) {
        return Ok(true);
    }
    if let Some(g) = t.i("goal_id") {
        for o in board::goal_tasks(app, g)? {
            if o.id() != id && build(&o) && o.s("status") != Some("done") && crate::waitsfor::reaches(app, o.id(), id, &mut vec![])? {
                return Ok(true);
            }
        }
    }
    let rows = app.db.q("SELECT * FROM tasks WHERE design_built IS NOT NULL AND design_built != ''", p![])?;
    Ok(rows.iter().any(|o| built(o).contains_key(&id.to_string())))
}

/// The refusal for `tb submit` on a design task no build task follows: approving it (or handing in one
/// that skips approval) would start nothing, and its agent would be left to build the feature itself.
pub fn refuse_no_build(app: &App, t: &Row) -> Result<()> {
    if !is(t) || has_build(app, t)? {
        return Ok(());
    }
    let me = rf("task", t.id());
    let goal = t.i("goal_id").map(|g| rf("goal", g)).unwrap_or_else(|| "G<n>".into());
    err(
        409,
        format!(
            "No build task waits for {me}'s design, so approving it would start nothing. Add the build first: \
             tb task new \"<what it builds>\" --goal {goal} (a build task joining the goal waits for its open design tasks), \
             then run tb submit again."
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
    if is(t) || human::is(t) || research::is(t) || brainstorm::is(t) {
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
pub fn approval(t: &Row) -> Value {
    t.s("design_approval").and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null)
}

fn save(app: &App, id: i64, v: &Value) -> Result<()> {
    board::update_task(app, id, fields!["design_approval" => jdumps(v)])
}

/// Whether a design or brainstorm task waits for the owner's approval.
pub fn waiting(t: &Row) -> bool {
    reviewed(t) && approval(t)["state"] == "waiting"
}

/// Whether the board keeps task `t`'s terminal open while the owner is around, rather than closing it
/// to free memory (sat idle, compacted too often, out of usage): an open design task waits on the owner's
/// review (a pick, canvas notes, approval), and its conversation holds the design's rounds. It closes
/// once done, after work hours, or when the owner is away (`runner::close_design_while_away`).
pub fn keeps_terminal(t: &Row) -> bool {
    is(t) && t.s("status") != Some("done")
}

/// The context key of a design task whose terminal closed after hours or while the owner was away:
/// `{since}`. Its start waits for the owner to be back in Midna or Taskboard ([`awaits_owner`]).
pub const AWAITS_OWNER: &str = "awaits_owner";

/// Marks design task `t`, its terminal just closed, to start again only once the owner is back.
pub fn await_owner(app: &App, t: &Row) -> Result<()> {
    let mut ctx = board::task_context(t);
    ctx.insert(AWAITS_OWNER.into(), json!({"since": now_iso()}));
    board::save_context(app, t.id(), &ctx, false)
}

/// Whether queued design task `t` still waits for the owner to be back in Midna or Taskboard before it
/// starts again: its review needs them, so it doesn't hold a terminal or a slot while they're away.
pub fn awaits_owner(t: &Row) -> bool {
    let ctx = board::task_context(t);
    let Some(since) = ctx.get(AWAITS_OWNER).and_then(|a| a.get("since")).and_then(|v| v.as_str()).and_then(parse_iso) else { return false };
    is(t) && !crate::clock::seen_since(since)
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
    if !reviewed(t) {
        return Value::Null;
    }
    let a = approval(t);
    let skip = t.i0("design_skip") != 0;
    if a.is_null() && !skip {
        return Value::Null;
    }
    json!({"state": a["state"], "round": a["round"], "since": a["since"], "note": a["note"], "by": a["by"], "at": a["at"], "skip": skip})
}

/// `tb submit` on a design or brainstorm task: held until the owner approves, unless they said a design
/// needs none. The task waits on them (Needs you) with its terminal kept; the reply tells the agent to end its turn.
pub fn gate(app: &App, body: &Value, t: &Row, sid: Option<&str>) -> Result<Option<Value>> {
    if !reviewed(t) || body[REPLAY] == true || board::handed_in(t) || (is(t) && skips(app, t)?) {
        return Ok(None);
    }
    let a = approval(t);
    // Approved, and its submit turned back after: the next one goes straight through, unless it hands
    // in a version other than the one approved.
    let approved_round = a["round"].as_u64().unwrap_or(1);
    if a["state"] == "approved" && (a["version"].is_null() || a["version"].as_str() == Some(version_label(app, t, approved_round)?.as_str())) {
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
    let brainstorm = brainstorm::is(t);
    let design = if brainstorm {
        brainstorm::done_text(app, t)?.unwrap_or_else(|| "Brainstorm".into())
    } else {
        done_text(app, t)?.unwrap_or_else(|| "Design".into())
    };
    let what = design.trim_start_matches("Design: ").trim_start_matches("Brainstorm: ");
    let question = format!("Approve the {} for {me}? {what}", noun(t));
    app.db.tx(|| {
        save(app, t.id(), &json!({"state": "waiting", "round": round, "since": now_iso(), "body": held}))?;
        board::update_task(app, t.id(), fields!["status" => "needs", "needs_reason" => REASON, "question" => question.clone(), "answered_at" => null,
                                                "latest" => format!("Waits for {owner}'s approval")])?;
        if let Some(sid) = sid {
            app.db.x("UPDATE sessions SET status = 'needs' WHERE id = ? AND status != 'gone'", p![sid])?;
        }
        board::log_event(app, t.id(), board::BOARD, "status", &format!("Waits for {owner}'s approval (round {round}). {design}"))
    })?;
    let message = if brainstorm {
        format!(
            "{me}'s brainstorm waits for {owner}'s review. End your turn now. If {owner} asks for changes, their note comes back to \
             this terminal: revise it, attach the new version and run tb submit again."
        )
    } else {
        format!(
            "{me}'s design waits for {owner}'s approval; nothing that builds on it starts until then. End your turn now. \
             If {owner} asks for changes, their note comes back to this terminal: revise the design, attach the new version and run tb submit again. \
             Don't build here, even once it's approved: each build is a separate task, which the board starts in its own terminal."
        )
    };
    Ok(Some(json!({"ok": true, "task": me, "design_approval": true, "message": message})))
}

fn need_waiting(app: &App, t: &Row) -> Result<()> {
    let me = rf("task", t.id());
    if !reviewed(t) {
        return err(400, format!("{me} isn't a design or brainstorm task."));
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
    let version = version_label(app, &t, round)?;
    let brainstorm = brainstorm::is(&t);
    app.db.tx(|| {
        save(
            app,
            id,
            &json!({"state": "approved", "round": round, "version": version, "at": now_iso(), "by": by, "note": if note.is_empty() { Value::Null } else { json!(note) }}),
        )?;
        let what = if brainstorm { "Brainstorm" } else { "Design" };
        let line = if note.is_empty() { format!("{what} approved (round {round})") } else { format!("{what} approved (round {round}) with notes: {note}") };
        let named = if version.starts_with("round ") { String::new() } else { format!(" · version {version}") };
        board::log_event(app, id, by, "status", &format!("{line}{named}"))?;
        if brainstorm {
            return Ok(());
        }
        flag_outdated(app, id, &version, by)?;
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
        body = json!({"event": "tb.done", "task": me, "summary": if brainstorm { "Brainstorm approved" } else { "Design approved" }});
    }
    body[REPLAY] = json!(true);
    if let Err(e) = crate::reports::handle(app, body, true) {
        // Approved, but its submit can't finish it yet: the terminal deals with that and submits again.
        let text = format!(
            "[task-board] {} approved {me}'s {}, but its tb submit was turned back: {}\nDeal with that, then run tb submit again.",
            app.cfg.owner,
            noun(&t),
            e.message
        );
        app.db.tx(|| {
            board::update_task(app, id, fields!["status" => "working", "needs_reason" => null, "question" => null])?;
            crate::dispatch::add_alert(app, &format!("{me} couldn't be handed in after its {} was approved: {}", noun(&t), one_line(&e.message, 300)), Some(id), t.i("goal_id"), None, None)?;
            crate::deliver::add(app, CHANGES, &text, id, None, None).map(|_| ())
        })?;
    }
    Ok(())
}

/// The owner asks for changes to design task `id`: `note` goes back to its terminal (or a new one with
/// its handoff), which revises the design and submits it again for another round. The files in `named`
/// go with it.
pub fn changes(app: &App, id: i64, note: &str, by: &str, named: &Named) -> Result<()> {
    let t = board::get_task(app, id)?;
    // An approved design that's done goes back for changes too: it opens again, and the version it hands
    // in next, once approved, flags the build tasks built from this one.
    let reopen = reviewed(&t) && approval(&t)["state"] == "approved" && board::handed_in(&t);
    if !reopen {
        need_waiting(app, &t)?;
    }
    let note = note.trim();
    let me = rf("task", id);
    let what = noun(&t);
    if note.is_empty() {
        return err(400, format!("Say what to change in {me}'s {what}: the note goes to its terminal."));
    }
    let round = approval(&t)["round"].as_u64().unwrap_or(1);
    let owner = app.cfg.owner.clone();
    let message = if brainstorm::is(&t) {
        format!(
            "[task-board] {owner} asked for changes to {me}'s brainstorm (round {round}): {note}\n\
             Revise it here and attach the new version (tb attach <link> --kind results), then run tb submit again: it waits for their review once more."
        )
    } else {
        format!(
            "[task-board] {owner} asked for changes to {me}'s design (round {round}): {note}\n\
             Revise the design here and attach the new version (tb attach <link> --kind design), then run tb submit again: it waits for their approval once more. Don't start building in this conversation."
        )
    };
    let live = !reopen && board::live_session(app, &t)?.is_some();
    app.db.tx(|| {
        save(app, id, &json!({"state": "changes", "round": round, "at": now_iso(), "by": by, "note": note}))?;
        if reopen {
            board::update_task(app, id, fields!["finished_at" => null, "failed" => 0])?;
        }
        let files = reply_files::bring(app, id, named)?;
        let message = reply_files::with_told(app, &message, &files)?;
        keep_note(app, &board::get_task(app, id)?, &format!("Changes asked after round {round}: “{note}” ({})", local_clock(None)))?;
        board::log_event(app, id, by, "status", &format!("Changes asked for the {what} (round {round}): {note}"))?;
        if live {
            board::update_task(app, id, fields!["status" => "working", "needs_reason" => null, "question" => null, "answered_at" => now_iso(), "latest" => format!("Revising the {what}")])?;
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

/// Refuses taking an open design task's kind away (`--kind none|research`) before the owner approved it,
/// since it would then finish without their approval: only on their word to skip it, and never while
/// it waits for them (its held submit would be stranded; they approve it or ask for changes first). The
/// build tasks waiting on it keep waiting until it finishes.
pub fn refuse_kind(app: &App, t: &Row, body: &Value, word: &Word) -> Result<()> {
    let Some(k) = body.get("kind") else { return Ok(()) };
    if brainstorm::is(t) && waiting(t) && clean_kind(Some(k))? != Some(brainstorm::KIND) {
        let me = rf("task", t.id());
        return err(409, format!("{me} waits for {}'s review, so its kind stays brainstorm: approve it or ask for changes first.", app.cfg.owner));
    }
    if !is(t) || clean_kind(Some(k))? == Some(KIND) || t.s("status") == Some("done") || approval(t)["state"] == "approved" || skips(app, t)? {
        return Ok(());
    }
    let me = rf("task", t.id());
    if waiting(t) {
        return err(409, format!("{me} waits for {}'s approval, so its kind stays design: approve it or ask for changes first.", app.cfg.owner));
    }
    word.refuse(app, &format!("skips the approval of {me}'s design (changing its kind skips it)"), &format!("skip the design approval for {me}"), |p| {
        skip_word_in(p, t.id(), t.i("goal_id"))
    })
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
    pub(crate) fn refuse(&self, app: &App, what: &str, say: &str, found: impl Fn(&[Prompt]) -> Option<usize>) -> Result<()> {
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
/// terminal: `action` is `approve` (with an optional note) or `changes` (with a note); for a build task
/// flagged built from an older design, `redo`, `adjust` or `keep`. Gives back the task a pick made.
pub fn owner_act(app: &App, id: i64, action: &str, word: &Word, note: &str, named: &Named) -> Result<Option<String>> {
    let t = board::get_task(app, id)?;
    let me = rf("task", id);
    let own = matches!(word, Word::Terminal(sid) if t.s("session_id") == Some(sid.as_str()));
    match action {
        "approve" => {
            need_waiting(app, &t)?;
            word.refuse(app, &format!("approves {me}'s {}", noun(&t)), &format!("approve {me}"), |p| approve_word_in(p, id, own))?;
            approve(app, id, note, &word.who(app)).map(|_| None)
        }
        "changes" => {
            if !(approval(&t)["state"] == "approved" && board::handed_in(&t)) {
                need_waiting(app, &t)?;
            }
            word.refuse(app, &format!("asks for changes to {me}'s {}", noun(&t)), &format!("request changes on {me}: …"), |p| word_in(&CHANGE_ASKS, p, id, own))?;
            changes(app, id, note, &word.who(app), named).map(|_| None)
        }
        "redo" | "adjust" | "keep" => {
            need_outdated(&t)?;
            let k = match action {
                "redo" => &*REDOES,
                "adjust" => &*ADJUSTS,
                _ => &*KEEPS,
            };
            word.refuse(app, &format!("decides what happens to {me}, built from an older design"), &format!("{action} {me}"), |p| word_in(k, p, id, own))?;
            let who = word.who(app);
            app.db.tx(|| settle(app, id, action, &who))
        }
        _ => err(404, "A design is approved (approve) or sent back for changes (changes); a build from an older design is redone (redo), adjusted (adjust) or kept (keep)."),
    }
}

/// What build task `t` recorded of the designs it was built from: design task id to version.
fn built(t: &Row) -> serde_json::Map<String, Value> {
    t.s("design_built").and_then(|s| serde_json::from_str::<Value>(s).ok()).and_then(|v| v.as_object().cloned()).unwrap_or_default()
}

/// The flag on a build task built from an older design: `{design, built, now, at}`, or null.
pub fn outdated(t: &Row) -> Value {
    t.s("design_outdated").and_then(|s| serde_json::from_str(s).ok()).unwrap_or(Value::Null)
}

/// The design versions a build task was built from, and its flag, for its card: null for neither.
pub fn built_card(t: &Row) -> Value {
    let b = built(t);
    let flag = outdated(t);
    if b.is_empty() && flag.is_null() {
        return Value::Null;
    }
    let from: Vec<Value> = b.iter().map(|(d, v)| json!({"design": format!("T{d}"), "version": v})).collect();
    json!({"from": from, "outdated": flag})
}

/// Build task `t` starts: for each design task it waits on, it records the version that design was
/// approved at (or, for a design that skips approval, the version attached). One recorded already stays.
pub fn record_built(app: &App, t: &Row) -> Result<()> {
    if is(t) || human::is(t) || research::is(t) {
        return Ok(());
    }
    let mut b = built(t);
    let mut added: Vec<(i64, String)> = vec![];
    for d in crate::waitsfor::ids(t) {
        if b.contains_key(&d.to_string()) {
            continue;
        }
        let Some(dt) = board::find_task(app, Some(d))? else { continue };
        if !is(&dt) {
            continue;
        }
        let v = match pinned(&dt) {
            Some(v) => Some(v),
            None if skips(app, &dt)? => version_of(app, &dt)?,
            None => None,
        };
        if let Some(v) = v {
            b.insert(d.to_string(), json!(v));
            added.push((d, v));
        }
    }
    if added.is_empty() {
        return Ok(());
    }
    board::update_task(app, t.id(), fields!["design_built" => jdumps(&Value::Object(b))])?;
    for (d, v) in added {
        board::log_event(app, t.id(), board::BOARD, "note", &format!("Built from {}'s design, {}", rf("task", d), version_words(&v)))?;
    }
    Ok(())
}

/// "version v2", or "round 2" for a round with no version named.
fn version_words(v: &str) -> String {
    if v.starts_with("round ") {
        v.to_string()
    } else {
        format!("version {v}")
    }
}

/// Design task `design` was approved at `version`: every build task that recorded another version of it
/// is flagged built from an older design, with a Needs you item to redo, adjust or keep it.
fn flag_outdated(app: &App, design: i64, version: &str, by: &str) -> Result<()> {
    let d = rf("task", design);
    let rows = app.db.q("SELECT * FROM tasks WHERE design_built IS NOT NULL AND design_built != ''", p![])?;
    for t in rows {
        let Some(old) = built(&t).get(&design.to_string()).and_then(|v| v.as_str()).map(str::to_string) else { continue };
        if old == version {
            continue;
        }
        let r = rf("task", t.id());
        let flag = json!({"design": d, "built": old, "now": version, "at": now_iso()});
        board::update_task(app, t.id(), fields!["design_outdated" => jdumps(&flag)])?;
        let (was, now) = (version_words(&old), version_words(version));
        board::log_event(app, t.id(), by, "note", &format!("Built from an older design: {was} of {d}'s design; {now} is approved now"))?;
        let detail = format!("Built from {was} of {d}'s design; {now} is approved now.");
        let action = |label: &str, prompt: String, cmd: &str| crate::dispatch::AlertAction { label: label.into(), prompt, command: format!("tb design {cmd} {r}") }.json();
        let fields = json!({
            "title": "Built from an older design",
            "detail": format!("{r} {}: {detail}", t.st("title")),
            "project": t.st("project"),
            "actions": [
                action("Redo", format!("Redo {r}: it was built from {was} of {d}'s design, and {now} is approved now."), "redo"),
                action("Adjust", format!("Adjust {r} to {now} of {d}'s design."), "adjust"),
                action("Keep", format!("Keep {r} as it was built, from {was} of {d}'s design."), "keep"),
            ],
        });
        let key = format!("{OUTDATED_KEY}{r}");
        crate::dispatch::clear_alert_key(app, &key)?;
        let text = format!("{r}: {}. {detail} Redo it, adjust it to the new version, or keep it as it is.", t.st("title"));
        crate::dispatch::add_alert_keyed_with(app, &text, Some(t.id()), t.i("goal_id"), &key, fields)?;
    }
    Ok(())
}

fn need_outdated(t: &Row) -> Result<()> {
    if outdated(t).is_null() {
        return err(409, format!("{} isn't flagged as built from an older design.", rf("task", t.id())));
    }
    Ok(())
}

/// The owner's pick for build task `id`, built from an older design: `redo` or `adjust` makes a task in
/// its goal that builds it again from, or brings it in line with, the approved version; `keep` leaves it
/// as it is. Each clears the flag; it gives back the task made, if any.
pub fn settle(app: &App, id: i64, pick: &str, by: &str) -> Result<Option<String>> {
    let t = board::get_task(app, id)?;
    need_outdated(&t)?;
    let flag = outdated(&t);
    let (d, old, now) = (flag["design"].as_str().unwrap_or(""), flag["built"].as_str().unwrap_or(""), flag["now"].as_str().unwrap_or(""));
    let design = d.trim_start_matches(['T', 't']).parse::<i64>().ok();
    let r = rf("task", id);
    let (was, is_now) = (version_words(old), version_words(now));
    let made = match pick {
        "keep" => None,
        "redo" | "adjust" => {
            let (title, how) = if pick == "redo" {
                (format!("Redo {}", t.st("title")), format!("Build it again from the approved design, replacing what {r} built where the design changed."))
            } else {
                (format!("Adjust {} to the new design", t.st("title")), format!("Change what {r} built to match the approved design, keeping what still fits."))
            };
            let detail = format!("{r} was built from {was} of {d}'s design; {is_now} is approved now. {how}");
            let mut body = json!({"title": title, "detail": detail, "project": t.st("project"), "goal_id": t.i("goal_id")});
            if let Some(dd) = design {
                body["waits_for"] = json!([dd]);
            }
            let c = crate::ops::new_task(app, &body, by, None)?;
            Some(c["ref"].as_str().map(str::to_string).unwrap_or_else(|| rf("task", c["id"].as_i64().unwrap_or(0))))
        }
        _ => return err(404, "A build from an older design is redone (redo), adjusted (adjust) or kept (keep)."),
    };
    let mut b = built(&t);
    if let Some(dd) = design {
        b.insert(dd.to_string(), json!(now));
    }
    board::update_task(app, id, fields!["design_outdated" => null, "design_built" => jdumps(&Value::Object(b))])?;
    let line = match (pick, &made) {
        ("redo", Some(m)) => format!("Redone from {is_now} of {d}'s design in {m}"),
        (_, Some(m)) => format!("Adjusted to {is_now} of {d}'s design in {m}"),
        _ => format!("Kept as built from {was} of {d}'s design"),
    };
    board::log_event(app, id, by, "note", &line)?;
    crate::dispatch::clear_alert_key(app, &format!("{OUTDATED_KEY}{r}"))?;
    Ok(made)
}

/// A design ask that doesn't name its task: "the design", "this mockup", "it".
const UNNAMED_DESIGN: &str =
    r"(?:(?:the|this|that|your|its|my|our)\s+(?:new\s+|latest\s+|final\s+|revised\s+)?(?:design|designs|mockups?|canvas|concepts?|brainstorm|ideas|one|task)|it|this|that)";
/// "The design for T8": what may come before the task an ask names.
const DESIGN_OF: &str = r"(?:(?:the\s+|your\s+)?(?:design|mockups?|canvas|brainstorm)\s+(?:for|of|in)\s+)?";
const APPROVE_VERB: &str = r"(?:approve|sign\s+off\s+on|green[\s-]?light|accept)";

/// Approvals of a design (`tb design approve`): "approve T8", "approve the design for T8", "sign off on it".
pub static APPROVES: Lazy<Kind> = Lazy::new(|| {
    let on = format!(r"(?:\b{APPROVE_VERB}\s+(?:{DESIGN_OF}{LISTED}(?P<named>{NAMED})|(?P<unnamed>{UNNAMED_DESIGN})))");
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Tt](\d+)\b").unwrap(), goal: false }
});

/// What a bare approval speaks of: "the design", "designs", "these mockups", "they".
const SHOWN: &str = r"(?:(?:(?:the|this|that|these|those|both|all|your|my|our)\s+)*(?:new\s+|latest\s+|final\s+|revised\s+)?(?:designs?|mockups?|canvas|concepts?|screens?|it|this|that|these|those|they|both|all))";
/// An outright approval: "approved", "I approve these", "the designs are approved".
static APPROVED: Lazy<String> = Lazy::new(|| {
    format!(r"(?:(?:i\s+)?approved?(?:\s+(?:it|this|that|them|these|those|all|both))?|{SHOWN}(?:['’]s|['’]re|\s+is|\s+are)?\s+approved)")
});

/// A prompt that's only an approval ("approved", "design is approved", "lgtm", "looks good", "design looks good", "ship it",
/// "👍"), with filler around it ("ok, approved!", "approved, thanks", "looks good. build it"), and a slip
/// of the keys glued on before it ("a\approved", "\approved"): one mark, with at most one letter beside
/// it, so "unapproved" isn't one.
static BARE_APPROVAL_RE: Lazy<Regex> = Lazy::new(|| {
    let filler = r"(?:(?:ok(?:ay)?|yes|yep|yeah|yup|alright|great|nice|perfect|awesome|cool)[\s,.!]*)*(?:\w?[^\w\s?]\w?)?";
    let good = format!(r"(?:{SHOWN}(?:\s+looks?|['’]s|['’]re|\s+is|\s+are)\s+|looks?\s+)(?:(?:all|really|very|pretty|so)\s+)?(?:good|great|perfect)(?:\s+to\s+me)?");
    let approved = &*APPROVED;
    let after = r"(?:thanks|thank\s+you|thx|ty|go\s+ahead|ship\s+it|lgtm|(?:(?:go\s+ahead\s+and|go|please|let's|now)\s+)?(?:build|start\s+building)\s+(?:it|them)(?:\s+now)?|start\s+the\s+build|👍|✅)";
    Regex::new(&format!(r"(?i)^{filler}(?:{approved}|lgtm|{good}|ship\s+(?:it|them)|signed\s+off|good\s+to\s+go|👍|✅)(?:[\s,.!]+{after})*[\s.!]*$")).unwrap()
});
/// A clause that says outright the design is approved, wherever it comes in the prompt ("love these, approved").
static APPROVED_RE: Lazy<Regex> = Lazy::new(|| Regex::new(&format!(r"(?i)^(?:and\s+)?{}$", *APPROVED)).unwrap());
/// What may follow an approval as a note for the build ("put it in 1 PR"): anything that asks, holds,
/// or wants a change first isn't one.
static NOT_A_NOTE_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)\?|\b(?:but|not|no|don'?t|doesn'?t|isn'?t|can'?t|won'?t|wait|hold|change|changes|tweak|fix|first|before|instead|however|except|unless|rather|redo|revise|rework|why|what|how)\b|n't\b").unwrap()
});

/// Whether `text` is a bare approval ([`BARE_APPROVAL_RE`]), maybe followed by notes for the build
/// ("design looks good. build it, put it in 1 PR"), or says "approved" among other words that hold
/// nothing back and name no task ("love these, approved").
fn bare_approval(text: &str) -> bool {
    if BARE_APPROVAL_RE.is_match(text) {
        return true;
    }
    let outright = text.split(['.', '!', ',', ';', '\n']).any(|c| APPROVED_RE.is_match(c.trim()));
    if outright && !NOT_A_NOTE_RE.is_match(text) && !APPROVES.ids.is_match(text) {
        return true;
    }
    text.char_indices().filter(|(_, c)| matches!(c, '.' | '!' | ',' | ';' | '\n')).any(|(i, _)| {
        let (head, note) = text.split_at(i + 1);
        let head = head.trim_end_matches([',', ';', '\n']).trim();
        BARE_APPROVAL_RE.is_match(head)
            && !note.trim().is_empty()
            && !NOT_A_NOTE_RE.is_match(note)
    })
}
/// A bare yes ("yes", "yep go ahead", "👍"): an approval only as the answer to the agent asking for one.
static BARE_YES_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"(?i)^(?:yes|yep|yeah|yup|y|sure|ok(?:ay)?|go\s+ahead|do\s+it|👍|✅)(?:[\s,.!]+(?:go\s+ahead|do\s+it|please|thanks))*[\s.!]*$").unwrap()
});
/// The agent's message asks for the owner's approval ("Next is your approval", "Approve it?").
static ASKS_APPROVAL_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\bapprov").unwrap());

/// The owner's approval of design task `id`, as [`word_in`] reads [`APPROVES`], or the latest of their
/// prompts when it's only an approval ("approved", "lgtm"), or a yes to the agent asking for one, and it
/// means this task: the terminal's own, the last one talked of, or the one the agent's message named.
pub fn approve_word_in(prompts: &[Prompt], id: i64, own: bool) -> Option<usize> {
    if let Some(i) = prompts.iter().position(|p| !p.boards()) {
        let p = &prompts[i];
        let text = p.text.trim();
        let reply = p.reply.as_deref().unwrap_or("");
        let names = |s: &str| Regex::new(&format!(r"\b[Tt]{id}\b")).unwrap().is_match(s);
        let ours = own || p.talked.last() == Some(&id) || names(reply);
        let bare = bare_approval(text) || (BARE_YES_RE.is_match(text) && ASKS_APPROVAL_RE.is_match(reply));
        if bare && ours && !p.clipped {
            return Some(i);
        }
    }
    word_in(&APPROVES, prompts, id, own)
}

/// A question that asks the owner to approve a design, or a withdraw that says they did.
static APPROVAL_TALK_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\bapprov|\bsign(?:ed)?\s+off|\blgtm\b|\bbuild\s+(?:it|this|the\s+design)\b").unwrap());

/// `tb withdraw` on design task `t`, from terminal `sid`: its approval is recorded only by
/// `tb design approve` (or the app), never by withdrawing a question. While the gate holds its submit,
/// the withdraw is refused and points to `tb design approve`, or, when the owner's latest prompt in its
/// own terminal approves it, records the approval as that would. A question asked before the design was
/// handed in that asks for approval (or a withdraw after the owner approved it here) is refused too, with
/// the way through: `tb submit`, then `tb design approve`. `None` lets any other withdraw go on.
pub fn withdraw(app: &App, t: &Row, sid: Option<&str>, why: &str) -> Result<Option<Value>> {
    if !reviewed(t) || t.s("status") != Some("needs") {
        return Ok(None);
    }
    let me = rf("task", t.id());
    let owner = app.cfg.owner.clone();
    let what = noun(t);
    let own = sid.filter(|s| t.s("session_id") == Some(*s));
    let approved_here = match own {
        Some(sid) => approve_word_in(&crate::startword::prompts(app, sid)?, t.id(), true).is_some(),
        None => false,
    };
    if t.s("needs_reason") == Some(REASON) {
        if let (Some(sid), true) = (own, approved_here) {
            let word = Word::Terminal(sid.to_string());
            approve(app, t.id(), "", &word.who(app))?;
            return Ok(Some(json!({
                "ok": true, "task": me, "design_approved": true,
                "message": format!(
                    "{me} waited for {owner}'s approval, which isn't a question to withdraw. {owner} approved it in this terminal, \
                     so the board recorded the approval as tb design approve {me} does: it's done{}. \
                     Next time run tb design approve {me}.",
                    if is(t) { ", and the build tasks waiting on it can start" } else { "" }
                ),
            })));
        }
        return err(
            409,
            format!(
                "{me} waits for {owner}'s approval of its {what}, which isn't a question to withdraw, so nothing changed. \
                 If {owner} approved it in this terminal, run tb design approve {me}: the approval counts only once that succeeds. \
                 Otherwise end your turn; a change request comes back here."
            ),
        );
    }
    let asks = APPROVAL_TALK_RE.is_match(t.s("question").unwrap_or("")) || APPROVAL_TALK_RE.is_match(why);
    if is(t) && t.s("needs_reason") == Some("question") && approval(t)["state"] != "approved" && (asks || approved_here) {
        return err(
            409,
            format!(
                "{me} is a design task, and {owner} approves a design only on the board, never by withdrawing a question, so nothing changed. \
                 Hand the design in with tb submit \"<summary>\" (it waits for {owner}'s approval); then, if {owner} approved it in this terminal, \
                 run tb design approve {me}. Don't tell {owner} it's approved until tb design approve succeeds, and don't build it here."
            ),
        );
    }
    Ok(None)
}

/// Change requests on a design (`tb design changes`): "request changes on T8", "send T8 back", "revise the design".
pub static CHANGE_ASKS: Lazy<Kind> = Lazy::new(|| {
    let on = format!(
        r"(?:\b(?:request|ask\s+for|want)\s+(?:some\s+|a\s+few\s+)?changes\s+(?:on|to|for|in)\s+(?:{DESIGN_OF}{LISTED}(?P<named>{NAMED})|(?P<unnamed>{UNNAMED_DESIGN}))|\bsend\s+(?:{DESIGN_OF}{LISTED}(?P<named2>{NAMED})|(?P<unnamed2>{UNNAMED_DESIGN}))\s+back|\b(?:revise|rework|redo)\s+(?:{DESIGN_OF}{LISTED}(?P<named4>{NAMED})|(?P<unnamed4>{UNNAMED_DESIGN})))"
    );
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Tt](\d+)\b").unwrap(), goal: false }
});

/// A build an owner's pick names: "redo T9", "keep it as it is".
fn pick(verb: &str, unnamed_tail: &str) -> Kind {
    let on = format!(r"(?:\b{verb}\s+(?:{LISTED}(?P<named>{NAMED})|(?P<unnamed>{UNNAMED_DESIGN}){unnamed_tail}))");
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Tt](\d+)\b").unwrap(), goal: false }
}

/// Redoing a build from an older design (`tb design redo`): "redo T9", "rebuild it".
pub static REDOES: Lazy<Kind> = Lazy::new(|| pick(r"(?:redo|rebuild)", ""));
/// Adjusting one to the approved version (`tb design adjust`): "adjust T9", "update it to the new design".
pub static ADJUSTS: Lazy<Kind> = Lazy::new(|| pick(r"(?:adjust|update)", ""));
/// Keeping one as it was built (`tb design keep`): "keep T9", "keep it as it is". An unnamed one needs
/// the "as it is", so "keep it simple" isn't one.
pub static KEEPS: Lazy<Kind> = Lazy::new(|| pick("keep", r"\s+as\s+(?:it\s+is|is|built|it\s+was\s+built)"));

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

    fn prompt(text: &str, reply: Option<&str>) -> Prompt {
        Prompt { reply: reply.map(str::to_string), ..Prompt::new(text) }
    }

    #[test]
    fn a_bare_approval_approves_the_terminals_design() {
        for said in ["approved", "Approved!", "ok, approved", "approve", "approve it", "lgtm", "looks good", "looks great to me", "ship it", "👍", "approved, thanks", "yes, approved", "a\\approved", "\\approved", "ok, a\\approved!", "design is approved", "the design is approved", "design approved", "it's approved", "it’s approved", "the new design's approved", "ok, design is approved. build it"] {
            assert_eq!(approve_word_in(&[prompt(said, None)], 8, true), Some(0), "{said}");
        }
        assert_eq!(approve_word_in(&[prompt("approved", None)], 8, false), None, "not this terminal's task, and not talked of");
        assert_eq!(approve_word_in(&[prompt("approved", Some("T8 is ready for your approval."))], 8, false), Some(0), "the agent named it");
        assert_eq!(approve_word_in(&[prompt("yes", Some("Next is your approval, which starts the build."))], 8, true), Some(0));
        assert_eq!(approve_word_in(&[prompt("yes", Some("Want me to rename it?"))], 8, true), None, "a yes to something else");
        for said in ["approved?", "not approved", "looks fine, what's next?", "approved but change the header first", "is it approved", "unapproved", "disapproved", "a\\approved?", "not a\\approved", "is the design approved", "design is approved?", "design is not approved", "design is unapproved", "design is approved but change the header"] {
            assert_eq!(approve_word_in(&[prompt(said, None)], 8, true), None, "{said}");
        }
        assert_eq!(approve_word_in(&[prompt("what's next?", None), prompt("approved", None)], 8, true), None, "only the latest prompt");
        for said in ["design looks good. build it, put it in 1 PR", "the design looks great, build it", "design looks good", "this looks good. go build it", "approved. put it in one PR", "it's good, build it now", "looks good, start the build", "Designs look good, approved", "designs look good", "the designs look great", "these look really good", "they're approved", "both designs are approved", "love these, approved", "nice work on the empty state. I approve"] {
            assert_eq!(approve_word_in(&[prompt(said, None)], 8, true), Some(0), "{said}");
        }
        for said in ["design looks good, but change the header first", "looks good. what about the footer?", "design looks good. don't build it yet", "looks good. wait for Sam", "approved, then fix the colors before building", "good, the header is fine but the footer needs work", "great", "perfect, thanks", "great. put it in one PR", "designs look good, but not the header", "designs don't look good", "love these, approved?", "fix the header, approved", "T9 is nice, approved", "once Sam has approved, build it"] {
            assert_eq!(approve_word_in(&[prompt(said, None)], 8, true), None, "{said}");
        }
    }

    #[test]
    fn owner_picks_for_a_build_from_an_older_design() {
        assert_eq!(says(&REDOES, "redo T9", 9), Some(true));
        assert_eq!(says(&REDOES, "Redo T9: it was built from version v1 of T8's design", 9), Some(true));
        assert_eq!(says(&ADJUSTS, "adjust T9 to version v2 of T8's design.", 9), Some(true));
        assert_eq!(says(&KEEPS, "keep T9", 9), Some(true));
        assert_eq!(says(&KEEPS, "keep it as it is", 9), Some(true));
        assert_eq!(says(&KEEPS, "keep it simple", 9), None, "an unnamed keep says as it is");
        assert_ne!(says(&KEEPS, "keep T10", 9), Some(true), "another task");
        assert_eq!(says(&REDOES, "keep T9", 9), None);
    }

    #[test]
    fn a_round_with_no_version_named_reads_as_its_round() {
        assert_eq!(version_words("v2"), "version v2");
        assert_eq!(version_words("round 2"), "round 2");
    }

    #[test]
    fn design_files_are_the_ones_in_the_top_design_folders() {
        for f in ["design/THEME.md", "design/booth-light/screen.html", "./designs/a.png", "design/reviews/r.json"] {
            assert!(is_design_file(f), "{f}");
        }
        for f in ["lib/admin/check/exposure_controls.dart", "design", "THEME.md", "lib/design/tokens.dart", "designer/x.md", "design.md"] {
            assert!(!is_design_file(f), "{f}");
        }
        assert!(is_design_branch("design/booth-light") && !is_design_branch("design/") && !is_design_branch("feat/booth-light"));
    }
}

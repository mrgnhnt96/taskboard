//! The owner's comments on a design reach the agents. The board can't open a claude.ai artifact, but a
//! design task's own terminal can (the claude-artifacts `read_comments` tool), and it stays open while
//! the design waits for the owner's approval. So while it waits, the board asks that terminal every
//! [`EVERY_SECS`] to read the design's comments ([`NUDGE`]), and it relays the owner's new ones with
//! `tb design comment`. A relayed comment is kept in the design task's notes and in the handoff of every
//! open build task that follows it, and a running build task gets it in its terminal at once
//! ([`RELAY`]). The board keeps the ids it has relayed, so a comment read twice goes once.

use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::{board, deliver, design, hours, p};

/// The `deliver` purpose of the ask to read a waiting design's comments.
pub const NUDGE: &str = "design_comments";
/// The `deliver` purpose of a relayed comment sent to a running build task's terminal.
pub const RELAY: &str = "design_comment";
/// How long a waiting design goes between asks to read its comments.
pub const EVERY_SECS: f64 = 30.0 * 60.0;
/// The task context key of the comment ids relayed for a design task.
const SEEN: &str = "design_comments_seen";
/// The most of a comment the board keeps and passes on.
const MAX_CHARS: usize = 2000;

/// The link of design task `t`'s design when it's a claude.ai artifact, whose comments its terminal can read.
fn artifact_link(app: &App, t: &Row) -> Result<Option<String>> {
    let design = board::attachments(app, Some(t.id()), None)?.into_iter().rev().find(|a| a["kind"] == "design");
    Ok(design.and_then(|a| a["url"].as_str().map(str::to_string)).filter(|u| u.contains("claude.ai/")))
}

/// When the design task's wait for approval started.
fn waiting_since(t: &Row) -> Option<String> {
    let a: Value = t.s("design_approval").and_then(|s| serde_json::from_str(s).ok())?;
    a["since"].as_str().map(str::to_string)
}

fn nudge_text(app: &App, t: &Row, link: &str) -> String {
    let me = rf("task", t.id());
    let owner = &app.cfg.owner;
    let tb = board::tb_cmd(app);
    format!(
        "[task-board:{me}] While {me}'s design waits for {owner}'s approval, check it for their comments: read them with the \
         claude-artifacts read_comments tool on {link} (get_artifact gives the slug for a link; don't use read_all_comments, \
         which asks {owner}). Relay each comment {owner} wrote (by_user) with {tb} design comment --id <comment id> \"<their words>\" \
         --anchor \"<where on the page>\"; the board drops the ones it has, and passes the rest to this task's notes and to the \
         build tasks that follow it. Don't change the design or reply in the thread for a comment: changes to make come as a \
         change request. Then end your turn."
    )
}

/// The runner's sweep: asks each live terminal of a design waiting for approval to read its comments,
/// [`EVERY_SECS`] after the wait began and after each ask, inside the goal's hours.
pub fn tick(app: &App) -> Result<()> {
    let rows = app.db.q("SELECT * FROM tasks WHERE kind = ? AND status = 'needs' AND needs_reason = ?", p![design::KIND, design::REASON])?;
    for t in rows {
        if !design::waiting(&t) || t.b("lost") || board::live_session(app, &t)?.is_none() {
            continue;
        }
        if !hours::goal_open(app, board::find_goal(app, t.i("goal_id"))?.as_ref()) {
            continue;
        }
        let Some(link) = artifact_link(app, &t)? else { continue };
        let last = app.db.q1(
            "SELECT state, created_at FROM jobs WHERE kind = ? AND purpose = ? AND task_id = ? ORDER BY id DESC LIMIT 1",
            p![deliver::KIND, NUDGE, t.id()],
        )?;
        if last.as_ref().is_some_and(|j| matches!(j.s("state"), Some("pending") | Some("running"))) {
            continue;
        }
        let since = last.as_ref().and_then(|j| j.s("created_at").map(str::to_string)).max(waiting_since(&t));
        if since.as_deref().and_then(|s| age_secs(Some(s))).unwrap_or(0.0) < EVERY_SECS {
            continue;
        }
        deliver::add(app, NUDGE, &nudge_text(app, &t, &link), t.id(), None, None)?;
    }
    Ok(())
}

/// The open tasks that follow design task `id`: the build tasks that wait for it.
fn builds_of(app: &App, id: i64) -> Result<Vec<Row>> {
    let rows = app.db.q("SELECT * FROM tasks WHERE waits_for IS NOT NULL AND waits_for != '' AND status != 'done'", p![])?;
    Ok(rows.into_iter().filter(|t| crate::waitsfor::ids(t).contains(&id)).collect())
}

/// Adds `entry` to task `t`'s design notes, which its handoff shows.
fn keep_note(app: &App, t: &Row, entry: &str) -> Result<()> {
    let mut ctx = board::task_context(t);
    let mut notes = str_list(ctx.get(design::NOTES));
    notes.push(entry.to_string());
    ctx.insert(design::NOTES.into(), json!(notes));
    board::save_context(app, t.id(), &ctx, true)
}

/// Relays the owner's comment on design task `id` (`tb design comment`): kept in its notes and the
/// handoffs of the build tasks that follow it, and sent to the terminals of the ones running. A comment
/// whose id was relayed already changes nothing. Returns `{relayed, builds, sent}`.
pub fn relay(app: &App, id: i64, body: &Value, who: &str) -> Result<Value> {
    let t = board::get_task(app, id)?;
    let me = rf("task", id);
    if !design::is(&t) {
        return err(400, format!("{me} isn't a design task: relay a design's comments to the design task they're on."));
    }
    let text = clip(body_str(body, "text").trim(), MAX_CHARS);
    if text.is_empty() {
        return err(400, "Give the comment's words: tb design comment --id <comment id> \"<their words>\".");
    }
    let cid = body_str(body, "comment_id").trim().to_string();
    let mut ctx = board::task_context(&t);
    let mut seen = str_list(ctx.get(SEEN));
    if !cid.is_empty() && seen.contains(&cid) {
        return Ok(json!({"relayed": false, "builds": 0, "sent": 0}));
    }
    let anchor = one_line(body_str(body, "anchor").trim(), 200);
    let owner = app.cfg.owner.clone();
    let place = if anchor.is_empty() { String::new() } else { format!(" (on {anchor})") };
    let builds = builds_of(app, id)?;
    let mut sent = 0;
    app.db.tx(|| {
        if !cid.is_empty() {
            seen.push(cid.clone());
            ctx.insert(SEEN.into(), json!(seen));
            board::save_context(app, id, &ctx, false)?;
        }
        let entry = format!("Comment on {me}'s design{place}: “{text}” ({})", local_clock(None));
        keep_note(app, &board::get_task(app, id)?, &entry)?;
        board::log_event(app, id, who, "note", &format!("{owner}'s comment on the design{place}: {text}"))?;
        for b in &builds {
            keep_note(app, b, &entry)?;
            board::log_event(app, b.id(), who, "note", &format!("{owner}'s comment on {me}'s design{place}: {text}"))?;
            if b.s("status") == Some("working") && !b.b("lost") && board::live_session(app, b)?.is_some() {
                let message = format!(
                    "[task-board:{}] {owner} left a comment on {me}'s design{place}: “{text}”\n\
                     It's in your handoff's design notes too. Weigh it against what you're building: if it changes your work, \
                     change course and say what changed (tb note); if it doesn't, carry on.",
                    rf("task", b.id())
                );
                deliver::add(app, RELAY, &message, b.id(), None, None)?;
                sent += 1;
            }
        }
        Ok(())
    })?;
    Ok(json!({"relayed": true, "builds": builds.len(), "sent": sent}))
}

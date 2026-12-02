//! `POST /tasks/:id/open`: the task panel's Open in Midna, there whatever state the task is in. A task
//! with a terminal open gets it brought up (as Focus does); one without gets a new Claude terminal to
//! look at it in, in the task's own worktree while it holds one, else its project's checkout. That
//! terminal isn't the task's: it doesn't start, restart or take the task, and pressing Open again
//! brings the same one back while it's open.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::app::App;
use crate::board;
use crate::human::task_ref;
use crate::util::*;
use crate::{dig, midna, slots};

pub const PURPOSE: &str = "task_open";

pub fn open(app: &App, id: i64, focus_live: impl FnOnce() -> Result<Value>) -> Result<Value> {
    let t = board::get_task(app, id)?;
    if board::live_session(app, &t)?.is_some() || (t.s("status") == Some("needs") && has(t.s("question"))) {
        return focus_live();
    }
    if !midna::up(app) {
        return err(409, "Midna isn't running, so the board can't open a terminal.");
    }
    if let Some(open) = midna::open_talk(app, PURPOSE, &json!({"task": id}))? {
        return Ok(open);
    }
    let cwd = folder(app, &t)?;
    let r = task_ref(&t);
    let args = json!({"cwd": cwd, "title": short(&format!("{r} {}", t.st("title")), 40), "prompt": "", "draft": "",
                      "context": context(app, &t), "focus": true, "queue": false});
    let j = app.db.tx(|| board::create_job(app, "agent", args, None, PURPOSE, Some(json!({"task": id}))))?;
    Ok(json!({"ok": true, "job": rf("job", j)}))
}

/// The slot the task holds, a worktree of its own no other task holds, its project's checkout, or home.
fn folder(app: &App, t: &Row) -> Result<PathBuf> {
    if let Some(s) = slots::held(app, t)? {
        return Ok(PathBuf::from(s.st("path")));
    }
    let ctx = board::task_context(t);
    if let Some(w) = ctx.get("where").and_then(|w| w.get("worktree")).and_then(Value::as_str).filter(|w| Path::new(w).is_dir()) {
        if !slots::is_slot(w) && slots::held_by_other(app, w, t)?.is_none() {
            return Ok(PathBuf::from(w));
        }
    }
    Ok(match dig::checkout(app, &t.st("project"))? {
        Some(p) => p,
        None => dirs::home_dir().unwrap_or_default(),
    })
}

fn context(app: &App, t: &Row) -> String {
    let owner = &app.cfg.owner;
    let r = task_ref(t);
    let mut parts = vec![format!(
        "{owner} opened this terminal from the task board to look at {r}. Help with whatever they ask about it: \
         where it stands, what it did, its code or its PR. Wait for {owner}; don't start on anything by yourself. \
         This terminal isn't {r}'s: don't take it or report on it unless {owner} asks."
    )];
    let mut task = format!("{r}: {} (status {})", t.st("title"), t.st("status"));
    if !t.st("project").is_empty() {
        task.push_str(&format!(", project {}", t.st("project")));
    }
    let detail = t.st("detail");
    if !detail.trim().is_empty() {
        task.push_str(&format!("\n{}", short(detail.trim(), 2000)));
    }
    parts.push(task);
    parts.push(format!("For all of it as it stands now: tb task show {r}"));
    parts.join("\n\n")
}

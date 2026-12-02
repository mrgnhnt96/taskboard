//! A terminal that asked to hear when a task finishes (`tb notify-me T12 [--merged]`). Any Midna
//! terminal may ask, with or without a task of its own: a terminal that started work elsewhere and
//! said it would report back. The board keeps each ask (`task_watches`) and, once the task is done or
//! failed (or, with `--merged`, its PR merged or was closed), queues a short note into that terminal
//! through Midna, typed once its agent is free, then forgets the ask. An ask whose terminal is gone
//! is dropped without a note. When Midna can't take the note, the ask stays and the next tick tries
//! again.

use serde_json::{json, Value};

use crate::app::App;
use crate::board;
use crate::util::*;
use crate::{p, waitsfor};

pub const SCHEMA: &str = r#"
-- Terminals waiting to hear when a task finishes (`notify_me.rs`).
CREATE TABLE IF NOT EXISTS task_watches(
  id INTEGER PRIMARY KEY, task_id INT NOT NULL, session_id TEXT NOT NULL,
  merged INT NOT NULL DEFAULT 0, why TEXT, created_at TEXT, UNIQUE(task_id, session_id));
"#;

/// What the task a watch is on has come to, or `None` while it hasn't.
fn outcome(app: &App, t: &Row, merged: bool) -> Result<Option<String>> {
    if t.s("status") != Some("done") {
        return Ok(None);
    }
    let said = t.s("summary").filter(|s| !s.trim().is_empty()).map(|s| format!(": {}", one_line(s, 400))).unwrap_or_default();
    if t.b("failed") {
        return Ok(Some(format!("failed{said}")));
    }
    if !merged {
        return Ok(Some(format!("is done{said}")));
    }
    if waitsfor::merged(app, Some(t))? {
        return Ok(Some(format!("is done and its work is merged{said}")));
    }
    if waitsfor::pr_declined(t) {
        return Ok(Some(format!("is done, but its PR was closed without merging{said}")));
    }
    Ok(None)
}

fn note(t: &Row, what: &str, why: Option<&str>) -> String {
    let asked = match why.filter(|w| !w.trim().is_empty()) {
        Some(w) => format!(" You asked to hear when it finished ({}).", one_line(w, 300)),
        None => " You asked to hear when it finished.".to_string(),
    };
    format!("[task-board] {} “{}” {what}.{asked} Carry on with whatever was waiting on it.", rf("task", t.id()), t.st("title"))
}

/// `POST /notify-me`: `{session, tasks: ["T12"] | "none", merged, why}`, or `{session, list: true}`.
pub fn ask(app: &App, body: &Value) -> Result<Value> {
    let sid = body_str(body, "session");
    if sid.is_empty() {
        return err(400, "Run it from a Midna terminal: the note goes into the terminal that asks for it.");
    }
    if as_bool(body.get("list"), false) {
        return Ok(json!({"text": list_text(app, &sid)?}));
    }
    let tasks = body.get("tasks").cloned().unwrap_or(Value::Null);
    if tasks.as_str().is_some_and(|s| s.trim().eq_ignore_ascii_case("none")) {
        let n = app.db.x("DELETE FROM task_watches WHERE session_id = ?", p![sid])?;
        return Ok(json!({"text": if n == 0 { "This terminal wasn't waiting to hear about any task.".to_string() } else { format!("This terminal no longer waits to hear about {}.", plural(n, "task")) }}));
    }
    let ids = waitsfor::ref_ids(&tasks)?;
    if ids.is_empty() {
        return err(400, "Say which task to hear about, for example: tb notify-me T12.");
    }
    let merged = as_bool(body.get("merged"), false);
    let why = one_line(&body_str(body, "why"), 300);
    let mut lines = vec![];
    for n in ids {
        let Some(t) = board::find_task(app, Some(n))? else { return err(404, format!("There's no {}.", rf("task", n))) };
        if let Some(what) = outcome(app, &t, merged)? {
            lines.push(format!("{} “{}” {what}. Nothing to wait for.", rf("task", n), t.st("title")));
            continue;
        }
        app.db.x(
            "INSERT INTO task_watches(task_id, session_id, merged, why, created_at) VALUES(?, ?, ?, ?, ?) \
             ON CONFLICT(task_id, session_id) DO UPDATE SET merged = excluded.merged, why = excluded.why",
            p![n, sid, merged as i64, if why.is_empty() { Value::Null } else { json!(why) }, now_iso()],
        )?;
        let when = if merged { "its work is merged (or it fails, or its PR is closed)" } else { "it's done or fails" };
        lines.push(format!("{} “{}”: the board tells this terminal when {when}. End your turn; the note comes in on its own.", rf("task", n), t.st("title")));
    }
    Ok(json!({"text": lines.join("\n")}))
}

fn list_text(app: &App, sid: &str) -> Result<String> {
    let rows = app.db.q("SELECT w.task_id, w.merged, t.title FROM task_watches w LEFT JOIN tasks t ON t.id = w.task_id WHERE w.session_id = ? ORDER BY w.id", p![sid])?;
    if rows.is_empty() {
        return Ok("This terminal isn't waiting to hear about any task.".into());
    }
    Ok(rows
        .iter()
        .map(|r| format!("{} “{}”{}", rf("task", r.i("task_id").unwrap_or(0)), r.st("title"), if r.b("merged") { " (until merged)" } else { "" }))
        .collect::<Vec<_>>()
        .join("\n"))
}

/// Sends the note for each watch whose task has finished, and forgets it. Runs each runner tick.
pub fn sweep(app: &App) -> Result<()> {
    for w in app.db.q("SELECT * FROM task_watches ORDER BY id", p![])? {
        let id = w.id();
        let sid = w.st("session_id");
        if board::get_session(app, Some(&sid))?.is_some_and(|s| s.s("status") == Some("gone")) {
            app.db.x("DELETE FROM task_watches WHERE id = ?", p![id])?;
            continue;
        }
        let n = w.i("task_id").unwrap_or(0);
        let text = match board::find_task(app, Some(n))? {
            None => format!("[task-board] {} was deleted, so it won't finish. You asked to hear when it did.", rf("task", n)),
            Some(t) => match outcome(app, &t, w.b("merged"))? {
                Some(what) => note(&t, &what, w.s("why")),
                None => continue,
            },
        };
        match crate::midna::call(app, "queue.add", json!({"session": sid, "text": text, "enter": true, "when": {"kind": "idle"}})) {
            Ok(_) => {
                app.db.x("DELETE FROM task_watches WHERE id = ?", p![id])?;
            }
            Err(e) => app.info(format!("couldn't tell {sid} about {}: {e}", rf("task", n))),
        }
    }
    Ok(())
}

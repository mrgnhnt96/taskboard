//! Answers that wait for work hours to open: words for a terminal, which `deliver` hands over, and
//! choices for Claude's own picker, which are pressed here. Until then the owner can change one or take
//! it back, and the question waits on them again.

use std::sync::Arc;

use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::{ask, board, deliver, dispatch, fields, hours, midna, p, reply_files};

/// The job of a held answer to Claude's picker. `args` has the `ask` it answers, Midna's `answers`, and
/// the owner's `picked` and `other` as they gave them.
pub const PICK: &str = "pick";
/// Midna presses the picker's keys and waits for it to close, which takes a few seconds.
const PRESS_TIMEOUT: f64 = 60.0;
/// A press that has said nothing for this long was cut short by a restart.
const CUT_SHORT_SECS: f64 = 180.0;
/// The daemon's code-signing identifier, which Midna's `agents.trusted_clients` names to let it answer pickers.
const TRUSTED_CLIENT_ID: &str = "com.mrgnhnt.taskboard.daemon";

/// What Midna's `agents.trusted_clients` names to trust this daemon: its code-signing identifier, or on
/// Windows (where Midna checks no signatures and matches a client by its path) this program's path.
fn trusted_client_entry() -> String {
    if !cfg!(windows) {
        return TRUSTED_CLIENT_ID.into();
    }
    std::env::current_exe().and_then(crate::util::canonical).map(|p| p.display().to_string()).unwrap_or_else(|_| "taskboardd.exe's full path".into())
}

const HELD: &str = "state IN ('pending','running') AND (kind = 'pick' OR (kind = 'deliver' AND purpose = 'answer' AND json_extract(target, '$.not_before') IS NOT NULL))";

/// The answer task `t` was given for later that hasn't gone in yet. A picker's counts only while it shows
/// the same questions.
pub fn of(app: &App, t: &Row) -> Result<Option<Row>> {
    let j = app.db.q1(&format!("SELECT * FROM jobs WHERE task_id = ? AND {HELD} ORDER BY id DESC LIMIT 1"), p![t.id()])?;
    Ok(j.filter(|j| still_asked(j, t)))
}

fn still_asked(j: &Row, t: &Row) -> bool {
    j.s("kind") != Some(PICK) || (ask::is_picker(t) && t.s("answered_at").is_none() && board::job_args(j).s("ask") == t.s("ask"))
}

/// Whether answer `j` can still be changed: it hasn't started to go in.
pub fn waits(j: &Row) -> bool {
    j.s("state") == Some("pending") && !hours::reached(board::job_target(j).s("not_before"))
}

/// What a phone shows of held answer `j`.
pub fn shown(app: &App, j: &Row) -> Result<Value> {
    let args = board::job_args(j);
    let said = args.s("said").map(str::to_string).unwrap_or_else(|| {
        // One held by an older version has the message alone.
        let text = args.st("text");
        text.split_once(" answer: ").map_or(text.clone(), |(_, said)| said.to_string())
    });
    let files = reply_files::shown(app, &reply_files::of_args(&args))?;
    Ok(json!({"said": said, "until": board::job_target(j).v("not_before"), "answers": args.v("picked"), "other": args.v("other"), "files": files}))
}

/// Tells one set of held answers from another, for the phones' event.
pub fn mark(app: &App) -> Result<String> {
    let rows = app.db.q(&format!("SELECT j.id, j.target, t.status FROM jobs j JOIN tasks t ON t.id = j.task_id WHERE j.id IN (SELECT id FROM jobs WHERE {HELD}) ORDER BY j.id"), p![])?;
    Ok(rows.iter().filter(|j| !hours::reached(board::job_target(j).s("not_before"))).map(|j| format!("{} {};", j.id(), j.st("status"))).collect())
}

/// Holds `message`, which says the owner's `said`, for task `id`'s terminal until `later`. `kept` is its
/// line in the handoff, and `files` the attachments it brings.
pub fn hold_words(app: &App, id: i64, message: &str, said: &str, kept: &str, files: &[i64], later: &str) -> Result<()> {
    let args = json!({"to": null, "text": message, "said": said, "kept": kept, "files": files});
    board::create_job(app, deliver::KIND, args, Some(id), "answer", Some(json!({"not_before": later}))).map(|_| ())
}

/// Holds the owner's choices on task `t`'s picker until `later`.
#[allow(clippy::too_many_arguments)]
pub fn hold_picks(app: &App, t: &Row, body: &Value, answers: &Value, said: &str, kept: &str, files: &[i64], later: &str) -> Result<()> {
    let args = json!({"ask": t.v("ask"), "answers": answers, "picked": body["answers"], "other": body["other"], "said": said, "kept": kept, "files": files});
    board::create_job(app, PICK, args, Some(t.id()), "answer", Some(json!({"not_before": later}))).map(|_| ())
}

/// Tells task `id`'s agent about the files of an answer that Midna pressed, as a picker takes only words.
pub fn tell_files(app: &App, id: i64, files: &[i64]) -> Result<()> {
    let Some(told) = reply_files::told(app, files)? else { return Ok(()) };
    let text = format!("[task-board:{}] {} answer came with files. {told}", rf("task", id), crate::api::capitalize(&app.cfg.owners()));
    deliver::add(app, "answer", &text, id, None, None).map(|_| ())
}

/// Task `id`'s held answers that haven't started to go in.
pub fn pending(app: &App, id: i64) -> Result<Vec<Row>> {
    let jobs = app.db.q(&format!("SELECT * FROM jobs WHERE task_id = ? AND {HELD}"), p![id])?;
    Ok(jobs.into_iter().filter(|j| j.s("state") == Some("pending")).collect())
}

/// Drops task `id`'s held answers and forgets what they said and brought, as another takes their place or
/// the owner took them back. Whether there was one.
pub fn cancel(app: &App, id: i64, why: &str) -> Result<bool> {
    let jobs = pending(app, id)?;
    for j in &jobs {
        end(app, j, "expired", json!({"cancelled": why}))?;
        forget(app, id, j)?;
    }
    Ok(!jobs.is_empty())
}

/// The owner takes task `id`'s held answer back: it waits on them again.
pub fn take_back(app: &App, id: i64) -> Result<()> {
    let t = board::get_task(app, id)?;
    if !of(app, &t)?.is_some_and(|j| waits(&j)) {
        return err(409, format!("{} has no answer waiting to go out.", rf("task", id)));
    }
    cancel(app, id, "the owner took it back")?;
    board::log_event(app, id, board::OWNER, "note", "Took back the answer that was waiting for work hours").map(|_| ())
}

fn end(app: &App, j: &Row, state: &str, result: Value) -> Result<()> {
    app.db.x("UPDATE jobs SET state = ?, result = ?, updated_at = ? WHERE id = ?", p![state, jdumps(&result), now_iso(), j.id()]).map(|_| ())
}

/// Takes the line of answer `j` out of the task's handoff, and its files off the task.
fn forget(app: &App, id: i64, j: &Row) -> Result<()> {
    let args = board::job_args(j);
    reply_files::remove(app, &args)?;
    let Some(kept) = args.s("kept") else { return Ok(()) };
    let mut ctx = board::task_context(&board::get_task(app, id)?);
    let mut answers = str_list(ctx.get("answers"));
    let Some(at) = answers.iter().rposition(|a| a == kept) else { return Ok(()) };
    answers.remove(at);
    ctx.insert("answers".into(), json!(answers));
    board::save_context(app, id, &ctx, false)
}

/// Midna presses `answers` on the picker in task `t`'s terminal (`session.answer_question`).
pub fn press(app: &App, t: &Row, answers: &Value) -> Result<()> {
    let r = rf("task", t.id());
    let Some(s) = board::live_session(app, t)? else {
        return err(409, format!("{r}'s terminal is gone, so its picker is too."));
    };
    let params = json!({"id": s.v("id"), "answers": answers});
    match midna::rpc(&app.cfg.midna_socket, "session.answer_question", &params, PRESS_TIMEOUT) {
        Ok(_) => Ok(()),
        Err(midna::RpcError::Down(m)) => err(503, m),
        Err(midna::RpcError::Refused { code: midna::RPC_UNKNOWN_METHOD, .. }) => {
            err(501, "Update Midna: this version can't answer Claude's picker. Answer it in the terminal.")
        }
        Err(midna::RpcError::Refused { code: midna::RPC_HUMAN_ONLY, .. }) => {
            err(403, format!("Midna only lets a trusted app answer the picker. Add {} to Midna's agents.trusted_clients setting, or answer it in the terminal.", trusted_client_entry()))
        }
        Err(midna::RpcError::Refused { code: midna::RPC_NOT_FOUND, .. }) => err(409, format!("{r}'s terminal is gone, so its picker is too.")),
        Err(midna::RpcError::Refused { code: midna::RPC_CONFLICT, message }) => err(409, format!("Midna didn't answer the picker: {message}")),
        Err(midna::RpcError::Refused { message, .. }) => err(400, message),
    }
}

/// Presses the held picks whose time came, and drops the ones whose picker closed. One Midna can't press
/// is given up, so the question waits on the owner again.
pub fn send_due(app: &App) -> Result<()> {
    for j in app.db.q("SELECT * FROM jobs WHERE kind = ? AND state IN ('pending','running') ORDER BY id", p![PICK])? {
        if j.s("state") == Some("running") && age_secs(j.s("updated_at")).unwrap_or(0.0) < CUT_SHORT_SECS {
            continue;
        }
        let t = board::find_task(app, j.i("task_id"))?;
        let Some(t) = t.filter(|t| still_asked(&j, t)) else {
            app.db.tx(|| {
                end(app, &j, "expired", json!({"cancelled": "its picker closed"}))?;
                match board::find_task(app, j.i("task_id"))? {
                    Some(t) => forget(app, t.id(), &j),
                    None => Ok(()),
                }
            })?;
            continue;
        };
        if !hours::reached(board::job_target(&j).s("not_before")) {
            continue;
        }
        // The owner may have changed it since the list was read.
        let mine = app.db.changed("UPDATE jobs SET state = 'running', attempts = attempts + 1, updated_at = ? WHERE id = ? AND state = ?", p![now_iso(), j.id(), j.st("state")])?;
        if mine == 0 {
            continue;
        }
        let pressed = press(app, &t, &board::job_args(&j).v("answers"));
        app.db.tx(|| match &pressed {
            Ok(()) => {
                end(app, &j, "done", json!({}))?;
                board::update_task(app, t.id(), fields!["answered_at" => now_iso()])?;
                tell_files(app, t.id(), &reply_files::of_args(&board::job_args(&j)))?;
                board::log_event(app, t.id(), board::BOARD, "midna", "Gave Claude's picker your answer").map(|_| ())
            }
            Err(e) => {
                end(app, &j, "failed", json!({"error": e.message}))?;
                forget(app, t.id(), &j)?;
                board::log_event(app, t.id(), board::BOARD, "midna", &format!("Your answer didn't go in: {}", e.message))?;
                dispatch::add_alert(app, &format!("{} didn't get your answer. {}", rf("task", t.id()), e.message), Some(t.id()), t.i("goal_id"), None, None)
            }
        })?;
    }
    Ok(())
}

pub fn send_loop(app: Arc<App>) {
    while !app.stopping() {
        if let Err(e) = send_due(&app) {
            app.info(format!("held answers: {e}"));
        }
        app.sleep(5.0);
    }
}

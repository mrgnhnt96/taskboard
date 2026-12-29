//! Pictures and files that go with the owner's reply to a Needs you item (docs/PHONE-API.md, "Files with
//! a reply"). They're attached to the task, and the agent that gets the reply is told where they are.
//!
//! A held answer's go when it's taken back, replaced or given up. The next reply names the ones to `keep`,
//! as their phone can't send them twice.
//!
//! Who asks decides how a reply names its new files. Taskboard.app gives their full paths, and the board
//! copies them first. A phone gives the ids of files it sent, and never a path. From anyone else a path is
//! refused: it would attach, and hand over, any file on this Mac.

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::app::App;
use crate::phone_files::{self, Of, GONE};
use crate::util::*;
use crate::{board, held, p};

/// The task context's list of every attachment a reply brought, by id.
const BROUGHT: &str = "reply_files";

/// What a reply names: new `files`, and attachments to `keep` from an earlier one.
#[derive(Default)]
pub struct Named {
    /// Who sent the new ones: a phone's id, `MAC` for the app, or nobody.
    whose: String,
    files: Vec<i64>,
    /// None when the reply doesn't say, as from a phone that doesn't know of it.
    keep: Option<Vec<i64>>,
}

impl Named {
    /// `from_app` is whether the board checked that the request is Taskboard.app's own (`api::FROM`).
    fn of(app: &App, from_app: bool, body: &Value) -> Result<Named> {
        let keep = body.get("keep").filter(|k| !k.is_null()).map(|k| phone_files::ids("keep", k)).transpose()?;
        let files = &body["files"];
        let (whose, files) = match crate::phone_guard::acting_id() {
            Some(phone) => (phone, phone_files::ids("files", files)?),
            None if from_app => (phone_files::MAC.into(), phone_files::from_mac(app, &paths(files)?)?),
            None if files.is_string() || files.as_array().is_some_and(|all| all.iter().any(Value::is_string)) => {
                return err(403, format!("Only {} sends files with a reply, from the app or their phone.", app.cfg.owner));
            }
            None => (String::new(), phone_files::ids("files", files)?),
        };
        Ok(Named { whose, files, keep })
    }
}

/// The paths in the app's `files`, each once.
fn paths(files: &Value) -> Result<Vec<String>> {
    let wrong = || ApiError::new(400, "\"files\" isn't a list of full paths.");
    if files.is_null() {
        return Ok(vec![]);
    }
    let mut out: Vec<String> = vec![];
    for f in files.as_array().ok_or_else(wrong)? {
        let path = f.as_str().ok_or_else(wrong)?;
        if !out.iter().any(|p| p == path) {
            out.push(path.into());
        }
    }
    Ok(out)
}

/// Runs `reply` with the files that the request's `body` names. The copies of the app's files that it
/// doesn't take go after it, so one that's refused leaves none.
pub fn with<T>(app: &App, from_app: bool, body: &Value, reply: impl FnOnce(&Named) -> Result<T>) -> Result<T> {
    let named = Named::of(app, from_app, body)?;
    let made = reply(&named);
    if named.whose == phone_files::MAC {
        for f in &named.files {
            // Refused for one the reply has.
            let _ = phone_files::drop_id(app, phone_files::MAC, *f);
        }
    }
    made
}

/// A reply's files, checked and set aside for it.
pub struct Ready {
    new: Vec<Row>,
    kept: Vec<i64>,
}

/// Checks the files of an answer to task `id` that says `said`, and sets them aside. Call it in a
/// transaction, before the held answer it replaces is cancelled. One that says the same and doesn't say
/// what to keep keeps all that one has.
pub fn ready(app: &App, id: i64, said: &str, named: &Named) -> Result<Ready> {
    set_aside(app, id, said, named, &held::pending(app, id)?)
}

fn set_aside(app: &App, id: i64, said: &str, named: &Named, replaces: &[Row]) -> Result<Ready> {
    let mut held = vec![];
    let mut same = vec![];
    for j in replaces {
        let args = board::job_args(j);
        let files = live(app, &of_args(&args))?;
        if args.s("said") == Some(said) {
            same.extend(&files);
        }
        held.extend(files);
    }
    let kept = named.keep.clone().unwrap_or(same);
    let brought = brought(&board::get_task(app, id)?);
    if named.keep.is_some() && kept.iter().any(|k| !brought.contains(k)) {
        return err(400, "\"keep\" names a file that no reply here brought.");
    }
    for k in &kept {
        let sent = "SELECT a.url FROM attachments a JOIN phone_files f ON f.path = a.url WHERE a.id = ? AND a.task_id = ?";
        if !app.db.q1(sent, p![k, id])?.is_some_and(|a| Path::new(&a.st("url")).is_file()) {
            return err(409, GONE);
        }
    }
    let on_task: Vec<i64> = phone_files::attached(app, Of::Task(id))?.iter().map(Row::id).collect();
    let stays = on_task.iter().filter(|a| !held.contains(a) && !kept.contains(a)).count();
    let adds = !named.files.is_empty() || kept.iter().any(|k| !on_task.contains(k));
    if adds && stays + kept.len() + named.files.len() > phone_files::MOST {
        return err(400, phone_files::too_many());
    }
    // A picker takes a while to press. Until the reply has them, the clearing up leaves these alone.
    for k in &kept {
        app.db.x("UPDATE attachments SET removed_at = ? WHERE id = ? AND removed_at IS NOT NULL", p![now_iso(), k])?;
    }
    let new = named.files.iter().map(|f| phone_files::take(app, &named.whose, *f)).collect::<Result<_>>()?;
    Ok(Ready { new, kept })
}

/// The reply didn't go: its new files can go with another.
pub fn release(app: &App, ready: &Ready) -> Result<()> {
    for f in &ready.new {
        app.db.x("UPDATE phone_files SET taken_at = NULL WHERE id = ?", p![f.id()])?;
    }
    Ok(())
}

/// Attaches a reply's files to task `id`, and gives back their ids. Call it in the reply's transaction,
/// once the answer it replaces is cancelled.
pub fn attach(app: &App, id: i64, ready: &Ready) -> Result<Vec<i64>> {
    let mut all = ready.kept.clone();
    for k in &ready.kept {
        app.db.x("UPDATE attachments SET removed_at = NULL WHERE id = ?", p![k])?;
    }
    for f in &ready.new {
        all.push(phone_files::insert(app, Of::Task(id), &f.st("name"), &f.st("path"))?);
    }
    if !ready.new.is_empty() {
        let t = board::get_task(app, id)?;
        let mut brought = brought(&t);
        brought.extend(all.iter().filter(|a| !ready.kept.contains(a)));
        let mut ctx = board::task_context(&t);
        ctx.insert(BROUGHT.into(), json!(brought));
        board::save_context(app, id, &ctx, false)?;
    }
    Ok(all)
}

/// Checks and attaches the files of a reply that replaces no held answer.
pub fn bring(app: &App, id: i64, named: &Named) -> Result<Vec<i64>> {
    let ready = set_aside(app, id, "", named, &[])?;
    attach(app, id, &ready)
}

/// Takes off the files of a held answer that won't go, by its job's `args`.
pub fn remove(app: &App, args: &Row) -> Result<()> {
    for f in of_args(args) {
        app.db.x("UPDATE attachments SET removed_at = ? WHERE id = ? AND removed_at IS NULL", p![now_iso(), f])?;
    }
    Ok(())
}

/// The files a held answer's job has.
pub fn of_args(args: &Row) -> Vec<i64> {
    numbers(args.get("files"))
}

fn brought(t: &Row) -> Vec<i64> {
    numbers(board::task_context(t).get(BROUGHT))
}

fn numbers(list: Option<&Value>) -> Vec<i64> {
    list.and_then(Value::as_array).into_iter().flatten().filter_map(Value::as_i64).collect()
}

fn rows(app: &App, files: &[i64]) -> Result<Vec<Row>> {
    let found = files.iter().map(|f| app.db.q1("SELECT * FROM attachments WHERE id = ? AND removed_at IS NULL", p![f]));
    Ok(found.collect::<Result<Vec<_>>>()?.into_iter().flatten().collect())
}

fn live(app: &App, files: &[i64]) -> Result<Vec<i64>> {
    Ok(rows(app, files)?.iter().map(Row::id).collect())
}

/// `files` as a phone and the Mac app get them.
pub fn shown(app: &App, files: &[i64]) -> Result<Value> {
    Ok(rows(app, files)?.iter().map(|a| json!({"id": a.id(), "name": a.v("title")})).collect())
}

/// What an agent reads about `files`; None without any.
pub fn told(app: &App, files: &[i64]) -> Result<Option<String>> {
    let paths: Vec<PathBuf> = rows(app, files)?.iter().map(|a| PathBuf::from(a.st("url"))).filter(|p| p.is_file()).collect();
    Ok(phone_files::told_with_reply(&app.cfg.owner, &paths))
}

/// `message` with what it says about `files` below it.
pub fn with_told(app: &App, message: &str, files: &[i64]) -> Result<String> {
    Ok(told(app, files)?.map_or_else(|| message.to_string(), |told| format!("{message}\n{told}")))
}

/// What an agent reads about every file that replies on task `t` brought.
pub fn told_of_task(app: &App, t: &Row) -> Result<Option<String>> {
    told(app, &brought(t))
}

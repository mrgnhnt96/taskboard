//! Putting the project's shared checkout back on its default branch once a task that switched it to
//! its own branch is through with it: its submit went through (its code review passed or was skipped,
//! and its PR opened, or it was done without one) or it failed. Never while a submit waits in code
//! review: the reviewer reads the checkout's HEAD, and the agent fixes findings there. The checkout is
//! switched only when it's still on the task's branch, has no changes to tracked files and no merge or
//! rebase under way, no linked worktree has the default branch, and no other terminal works in it;
//! then the default branch is fast-forwarded to origin's (`default_sync`). Otherwise it's left as it is,
//! and nobody is told. Later PR work for the task claims a slot on its branch (`slots::reclaim`).

use std::path::Path;

use serde_json::Value;

use crate::app::App;
use crate::board;
use crate::default_sync;
use crate::util::*;
use crate::worktrees::{git, last_line, GIT_SECS};

/// After a task's report that may have finished it: puts the shared checkout back when the task is
/// done. Nothing it runs into stops the report.
pub fn after(app: &App, id: i64) {
    let Ok(t) = board::get_task(app, id) else { return };
    if let Err(e) = put_back(app, &t) {
        app.info(format!("shared checkout: {} couldn't put it back: {}", rf("task", id), e.message));
    }
}

/// The branches `t`'s work is on, as its context records them, most telling first: the branch it gave
/// a slot back with, the one it last committed on, the one it last reported from.
pub fn branches(ctx: &Row) -> Vec<String> {
    let w = ctx.get("where");
    let at = |k: &str| w.and_then(|w| w.get(k)).and_then(Value::as_str);
    let mut out: Vec<String> = vec![];
    for b in [ctx.s("worktree_branch"), at("committed_branch"), at("branch")].into_iter().flatten() {
        let b = b.trim().trim_start_matches("refs/heads/");
        if !b.is_empty() && b != "HEAD" && !out.iter().any(|o| o == b) {
            out.push(b.to_string());
        }
    }
    out
}

/// Switches the shared checkout `t` worked in from its branch back to the default branch, when `t` is
/// through with it and that's safe. What it did, or None when it left it as it is.
pub fn put_back(app: &App, t: &Row) -> Result<Option<String>> {
    if t.s("status") != Some("done") || crate::code_review::in_review(t) || crate::worklane::pick(app, t)? == "alone" {
        return Ok(None);
    }
    let ctx = board::task_context(t);
    let mine = branches(&ctx);
    if mine.is_empty() {
        return Ok(None);
    }
    let Some(repo) = crate::worktrees::pool_repo(app, t)? else { return Ok(None) };
    let Some(top) = default_sync::top(&repo) else { return Ok(None) };
    if !worked_in(&ctx, &top) {
        return Ok(None);
    }
    let Some(on) = crate::slots::branch_of(&top) else { return Ok(None) };
    let Some(default) = default_sync::default_branch(&top) else { return Ok(None) };
    if on == default || !mine.contains(&on) {
        return Ok(None);
    }
    if default_sync::busy(&top).is_some() || default_sync::checked_out(&top, &format!("refs/heads/{default}")).is_some() || others_there(app, t, &top)? {
        return Ok(None);
    }
    if !app.db.held_here() {
        default_sync::fetch(&top);
    }
    let r = git(&top, &["switch", "-q", &default], GIT_SECS);
    if r.code != 0 {
        app.info(format!("shared checkout: left {top} on {on}: git switch {default} failed: {}", last_line(&r.err)));
        return Ok(None);
    }
    let caught = default_sync::fast_forward(&top, &default).map(|s| format!("; {s}")).unwrap_or_default();
    let text = format!("Put the shared checkout {top} back on {default} from its branch {on}{caught}");
    app.db.tx(|| board::log_event(app, t.id(), board::BOARD, "midna", &text))?;
    Ok(Some(text))
}

/// Whether `t` worked in the checkout `top` itself, not a worktree of it.
fn worked_in(ctx: &Row, top: &str) -> bool {
    let w = ctx.get("where");
    let top = crate::worktrees::real(top);
    ["worktree", "committed_in"].iter().filter_map(|k| w.and_then(|w| w.get(*k)).and_then(Value::as_str)).any(|p| {
        let p = crate::worktrees::real(p);
        crate::worktrees::root_of(Some(&p)).is_none() && Path::new(&p).starts_with(&top)
    })
}

/// Whether another terminal works in the checkout now (`slots::sharing`): any but `t`'s own, which may
/// still be finishing the turn that submitted it while it has no other task.
fn others_there(app: &App, t: &Row, top: &str) -> Result<bool> {
    let all = crate::slots::sharing(app, top, "")?;
    let own = t.s("session_id").unwrap_or_default();
    Ok(all["sharing"].as_array().is_some_and(|a| a.iter().any(|s| !(s["session"].as_str() == Some(own) && s["task"].is_null()))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::fields;
    use serde_json::json;

    fn sh(at: &str, args: &[&str]) -> String {
        let r = git(at, args, GIT_SECS);
        assert_eq!(r.code, 0, "git {args:?}: {}", r.err);
        r.out.trim().to_string()
    }

    fn commit_in(at: &str, file: &str) {
        std::fs::write(Path::new(at).join(file), file).unwrap();
        sh(at, &["add", file]);
        sh(at, &["-c", "user.name=t", "-c", "user.email=t@t", "commit", "-qm", file]);
    }

    /// An origin, the shared checkout a clone of it on the task's pushed branch `feat/s`, a task that
    /// worked there in `status` from session `mine`, then a new commit on origin's main. The app,
    /// origin, the checkout and the task.
    fn on_its_branch(dir: &Path, status: &str) -> (std::sync::Arc<App>, String, String, Row) {
        let app = App::for_tests(Config::for_tests(dir));
        let (origin, repo) = (dir.join("origin").to_str().unwrap().to_string(), dir.join("repo").to_str().unwrap().to_string());
        std::fs::create_dir_all(&origin).unwrap();
        sh(&origin, &["init", "-q", "-b", "main"]);
        commit_in(&origin, "a");
        sh(dir.to_str().unwrap(), &["clone", "-q", &origin, &repo]);
        sh(&repo, &["switch", "-q", "-c", "feat/s"]);
        commit_in(&repo, "s");
        sh(&repo, &["push", "-q", "-u", "origin", "feat/s"]);
        commit_in(&origin, "b");
        let ctx = json!({"where": {"worktree": repo, "committed_in": repo, "committed_branch": "feat/s", "branch": "feat/s"}}).to_string();
        board::upsert_session(&app, "mine", vec![("status", json!("working")), ("cwd", json!(repo)), ("project_path", json!(repo))]).unwrap();
        let id = app
            .db
            .insert("tasks", fields!["title" => "A", "status" => status, "lane" => "shared", "repo_path" => repo.clone(), "session_id" => "mine", "context" => ctx])
            .unwrap();
        let t = board::get_task(&app, id).unwrap();
        (app, origin, repo, t)
    }

    #[test]
    fn a_submit_held_in_code_review_keeps_the_checkout_on_its_branch() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _, repo, t) = on_its_branch(dir.path(), "working");
        crate::code_review::save_stage(&app, t.id(), Some(&json!({"state": "queued", "round": 1}))).unwrap();
        let t = board::get_task(&app, t.id()).unwrap();
        assert_eq!(put_back(&app, &t).unwrap(), None);
        assert_eq!(crate::slots::branch_of(&repo).as_deref(), Some("feat/s"));
        board::update_task(&app, t.id(), fields!["status" => "done"]).unwrap();
        assert_eq!(put_back(&app, &board::get_task(&app, t.id()).unwrap()).unwrap(), None, "nor while a done task's review still runs");
        assert_eq!(crate::slots::branch_of(&repo).as_deref(), Some("feat/s"));
    }

    #[test]
    fn the_checkout_goes_back_to_an_up_to_date_main_once_the_task_is_through() {
        let dir = tempfile::tempdir().unwrap();
        let (app, origin, repo, t) = on_its_branch(dir.path(), "done");
        std::fs::write(Path::new(&repo).join("scratch"), "untracked").unwrap();
        let text = put_back(&app, &t).unwrap().expect("put back");
        assert!(text.contains("back on main from its branch feat/s"), "{text}");
        assert_eq!(crate::slots::branch_of(&repo).as_deref(), Some("main"));
        assert_eq!(sh(&repo, &["rev-parse", "HEAD"]), sh(&origin, &["rev-parse", "main"]), "fast-forwarded to origin's");
        assert_eq!(put_back(&app, &t).unwrap(), None, "nothing more to do");
    }

    #[test]
    fn a_dirty_checkout_or_one_another_terminal_works_in_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _, repo, t) = on_its_branch(dir.path(), "done");
        std::fs::write(Path::new(&repo).join("a"), "edited").unwrap();
        assert_eq!(put_back(&app, &t).unwrap(), None);
        assert_eq!(crate::slots::branch_of(&repo).as_deref(), Some("feat/s"));
        sh(&repo, &["checkout", "-q", "a"]);

        let other = app.db.insert("tasks", fields!["title" => "B", "status" => "working", "session_id" => "theirs", "repo_path" => repo.clone()]).unwrap();
        board::upsert_session(&app, "theirs", vec![("status", json!("working")), ("cwd", json!(repo)), ("project_path", json!(repo))]).unwrap();
        assert_eq!(put_back(&app, &t).unwrap(), None, "another task works there");
        assert_eq!(crate::slots::branch_of(&repo).as_deref(), Some("feat/s"));

        board::update_task(&app, other, fields!["status" => "done"]).unwrap();
        board::upsert_session(&app, "theirs", vec![("status", json!("idle"))]).unwrap();
        assert!(put_back(&app, &t).unwrap().is_some(), "its own terminal, finishing the turn that submitted it, doesn't count");
    }

    #[test]
    fn a_checkout_on_another_branch_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let (app, _, repo, t) = on_its_branch(dir.path(), "done");
        sh(&repo, &["switch", "-q", "-c", "someone-elses"]);
        assert_eq!(put_back(&app, &t).unwrap(), None);
        assert_eq!(crate::slots::branch_of(&repo).as_deref(), Some("someone-elses"));
    }
}

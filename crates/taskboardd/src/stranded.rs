//! Work for a task's PR after that PR closed (#1345). A merged PR, or one closed without merging, takes
//! no more commits: ones pushed to its branch sit outside the base branch with no PR to bring them in.
//!
//! - The hook asks `GET /closed-pr` before a commit or push from a terminal onto the branch of a PR the
//!   terminal worked on: merged, it's refused and the work goes to a new branch and PR; closed without
//!   merging, the agent is told so and asks the owner before reusing the branch.
//! - `tb submit` again on a handed-in task whose PR merged is refused while its checkout holds commits
//!   past the PR's head that the base doesn't have.
//! - Commits that reached such a branch anyway (a push before the board read the merge, a push from
//!   outside the hooks) raise an alert naming them, once per branch tip: after the push, and when the
//!   board reads the PR merged.

use std::path::Path;

use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::worktrees::{git, GIT_SECS};
use crate::{board, dispatch, p, prflow, samepr, waitsfor};

/// How many stranded commits a message names before it says "…".
const NAMED: usize = 5;

/// A task's PR that is closed for new work.
pub struct Closed {
    /// The task that holds the PR (a same-PR member's anchor).
    pub task: Row,
    pub num: i64,
    pub merged: bool,
    pub branch: String,
    /// The PR's last head the board read: what merged, for a merged PR.
    pub head: Option<String>,
    pub base: Option<String>,
}

/// The task's PR when it merged (or merged and waits on its checks) or closed without merging, with
/// the branch it came from. None while it's open, with no PR, or when the board never learned its branch.
pub fn closed(app: &App, t: &Row) -> Result<Option<Closed>> {
    let p = samepr::pr_task(app, t)?;
    let Some(num) = p.i("pr_num") else { return Ok(None) };
    let state = p.s("pr_state").unwrap_or("OPEN").to_uppercase();
    let merged = matches!(p.s("pr_phase"), Some("merged" | "landing")) || state == "MERGED";
    let declined = p.s("pr_phase") == Some("declined") || matches!(state.as_str(), "CLOSED" | "DECLINED");
    if !merged && !declined {
        return Ok(None);
    }
    let f = prflow::flow(&p);
    let rec = f.get("rec").cloned().unwrap_or(Value::Null);
    let text = |v: &Value| v.as_str().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let Some(branch) = text(&rec["branch"]).or_else(|| waitsfor::branch_of(&p)) else { return Ok(None) };
    let head = text(&rec["head"]).or_else(|| f.s("head").filter(|h| !h.is_empty()).map(str::to_string));
    let base = text(&rec["base"]);
    Ok(Some(Closed { task: p, num, merged, branch, head, base }))
}

/// Whether another task's PR from `branch` (in `repo`) is open: a PR opened again from the same branch
/// takes its commits, so nothing on it is stranded.
fn open_elsewhere(app: &App, closed: &Closed) -> Result<bool> {
    Ok(app
        .db
        .q1(
            "SELECT id FROM tasks WHERE id != ? AND pr_num IS NOT NULL AND pr_repo IS ? AND json_extract(pr_flow, '$.rec.branch') = ? \
             AND (pr_phase IS NULL OR pr_phase NOT IN ('merged', 'landing', 'declined')) AND UPPER(COALESCE(pr_state, 'OPEN')) = 'OPEN'",
            p![closed.task.id(), closed.task.v("pr_repo"), closed.branch],
        )?
        .is_some())
}

/// The tasks terminal `sid` worked on, newest first: the one it's on, the done one whose PR it's
/// visiting, and the one it last handed in.
fn of_session(app: &App, sid: &str) -> Result<Vec<Row>> {
    let mut out: Vec<Row> = vec![];
    for t in [board::task_for_session(app, Some(sid))?, prflow::visited_by(app, sid)?, board::last_task_of(app, sid)?].into_iter().flatten() {
        if !out.iter().any(|o| o.id() == t.id()) {
            out.push(t);
        }
    }
    Ok(out)
}

/// The closed PR of a task terminal `sid` worked on whose branch is `branch`, in the repository whose
/// remote is `remote_url` (when given). None when no such PR, or another task has a PR open from it.
pub fn for_branch(app: &App, sid: &str, branch: &str, remote_url: &str) -> Result<Option<Closed>> {
    if sid.is_empty() || branch.is_empty() {
        return Ok(None);
    }
    for t in of_session(app, sid)? {
        let Some(c) = closed(app, &t)? else { continue };
        if c.branch != branch || !same_repo(&c.task, remote_url) || open_elsewhere(app, &c)? {
            continue;
        }
        return Ok(Some(c));
    }
    Ok(None)
}

/// Whether a remote at `url` is the PR's repository (`owner/name` in it). An unknown side matches, and
/// so does a remote that is a local path, which names no host repository.
fn same_repo(t: &Row, url: &str) -> bool {
    let repo = t.st("pr_repo").to_lowercase();
    let url = url.trim().trim_end_matches('/').trim_end_matches(".git").to_lowercase();
    let hosted = url.contains("://") || url.split_once(':').is_some_and(|(at, _)| at.contains('@'));
    repo.is_empty() || !hosted || url.ends_with(&format!("/{repo}")) || url.ends_with(&format!(":{repo}"))
}

/// The commits at `rev` in `dir` past the closed PR's head that the base branch doesn't have, newest
/// first. Without a head the board read, every commit the base lacks counts. Empty when `rev` or the
/// head isn't there.
pub fn past(dir: &str, c: &Closed, rev: &str, remote: &str) -> Vec<String> {
    if git(dir, &["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")], GIT_SECS).code != 0 {
        return vec![];
    }
    let mut args = vec!["rev-list".to_string(), rev.to_string()];
    if let Some(h) = &c.head {
        if git(dir, &["cat-file", "-e", &format!("{h}^{{commit}}")], GIT_SECS).code != 0 {
            return vec![];
        }
        args.push(format!("^{h}"));
    }
    let base = c.base.as_deref().map(|b| format!("refs/remotes/{remote}/{b}"));
    match base.filter(|b| git(dir, &["rev-parse", "--verify", "-q", b], GIT_SECS).code == 0) {
        Some(b) => args.push(format!("^{b}")),
        None if c.head.is_none() => return vec![],
        None => {}
    }
    let refs: Vec<&str> = args.iter().map(String::as_str).collect();
    let out = git(dir, &refs, GIT_SECS);
    if out.code != 0 {
        return vec![];
    }
    out.out.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

fn short(sha: &str) -> String {
    sha.chars().take(7).collect()
}

/// "2 commits (abc1234, def5678)".
fn named(shas: &[String]) -> String {
    let n = shas.len();
    let which = shas.iter().rev().take(NAMED).map(|s| short(s)).collect::<Vec<_>>().join(", ");
    format!("{n} commit{} ({which}{})", if n == 1 { "" } else { "s" }, if n > NAMED { ", …" } else { "" })
}

fn base_ref(app: &App, c: &Closed) -> String {
    format!("{}/{}", app.cfg.pr_body.remote, c.base.as_deref().unwrap_or("main"))
}

fn base_name(c: &Closed) -> &str {
    c.base.as_deref().unwrap_or("the base branch")
}

/// How the work moves to a PR of its own: a new branch off the base, earlier commits picked across,
/// and a follow-up task linked to the merged one that opens the new PR.
fn way_out(app: &App, c: &Closed, shas: &[String]) -> String {
    let me = rf("task", c.task.id());
    let tb = board::tb_cmd(app);
    let base = base_ref(app, c);
    let pick = if shas.is_empty() {
        String::new()
    } else {
        let list = shas.iter().rev().map(|s| short(s)).collect::<Vec<_>>().join(" ");
        format!(", then git cherry-pick {list} to bring the commits already on {} across", c.branch)
    };
    format!(
        "Put it on a new branch off {base} for a new PR: git fetch {} && git switch -c <new-branch> {base} (uncommitted edits come along){pick}. \
         It ships from a follow-up task linked to {me}: {tb} task new \"<title>\" --detail \"Follow-up to {me}'s merged PR #{}: <what>\" --est <len> --here --now, \
         and its {tb} submit --pr-body <file> opens the new PR.",
        app.cfg.pr_body.remote, c.num
    )
}

/// The hook's refusal of a commit (`what` "commit on") or push ("push to") onto the closed PR's branch
/// from `dir`, as `GET /closed-pr` answers it.
pub fn refusal(app: &App, c: &Closed, what: &str, dir: &str) -> String {
    let me = rf("task", c.task.id());
    let remote = &app.cfg.pr_body.remote;
    if c.merged {
        let shas = if dir.is_empty() { vec![] } else { past(dir, c, "HEAD", remote) };
        let already = if shas.is_empty() { String::new() } else { format!(" {} has {} past the merge already.", c.branch, named(&shas)) };
        return format!(
            "Task board: {me}'s PR #{} merged already, so a {what} {} would never reach {}: a merged PR takes no more commits.{already} {}",
            c.num,
            c.branch,
            base_name(c),
            way_out(app, c, &shas)
        );
    }
    let owner = &app.cfg.owner;
    let tb = board::tb_cmd(app);
    format!(
        "Task board: {me}'s PR #{} was closed without merging, so {} has no open PR and a {what} it goes nowhere. Ask {owner} before reusing the branch: \
         {tb} question \"PR #{} was closed without merging: reuse its branch {} for this work, or start a new branch off {}?\". \
         If they say reuse it, run this command again and it goes through. Otherwise start a new branch: git switch -c <new-branch> {}.",
        c.num,
        c.branch,
        c.num,
        c.branch,
        base_ref(app, c),
        base_ref(app, c)
    )
}

/// `GET /closed-pr?session=&branch=&remote=&dir=&what=`: the hook's question before a commit or push
/// onto `branch`. `{"closed": null}` when it may go ahead; else the PR, whether it merged, and the
/// refusal to show.
pub fn answer(app: &App, sid: &str, branch: &str, remote_url: &str, dir: &str, what: &str) -> Result<Value> {
    let Some(c) = for_branch(app, sid, branch, remote_url)? else { return Ok(json!({"closed": null})) };
    let what = if what == "commit" { "commit on" } else { "push to" };
    Ok(json!({
        "closed": {"task": rf("task", c.task.id()), "pr": c.num, "merged": c.merged, "branch": c.branch},
        "refusal": refusal(app, &c, what, dir),
    }))
}

/// Why `tb submit` on the handed-in `t` is refused: its PR merged and its checkout, still on the PR's
/// branch, holds commits past what merged (pushed or not) that the base doesn't have.
pub fn submit_refusal(app: &App, t: &Row, cwd: &str) -> Result<Option<String>> {
    let Some(c) = closed(app, t)?.filter(|c| c.merged) else { return Ok(None) };
    let Some(dir) = crate::propen::dir_for(t, cwd) else { return Ok(None) };
    let remote = &app.cfg.pr_body.remote;
    let on = git(&dir, &["symbolic-ref", "--short", "-q", "HEAD"], GIT_SECS);
    let mut shas = if on.code == 0 && on.out.trim() == c.branch { past(&dir, &c, "HEAD", remote) } else { vec![] };
    for s in past(&dir, &c, &format!("refs/remotes/{remote}/{}", c.branch), remote) {
        if !shas.contains(&s) {
            shas.push(s);
        }
    }
    if shas.is_empty() {
        return Ok(None);
    }
    Ok(Some(format!(
        "{}'s PR #{} merged{}, but {} has {} after that which no PR carries, so they'd never reach {}. {}",
        rf("task", c.task.id()),
        c.num,
        c.head.as_deref().map(|h| format!(" at {}", short(h))).unwrap_or_default(),
        c.branch,
        named(&shas),
        base_name(&c),
        way_out(app, &c, &shas)
    )))
}

/// Raises the alert for commits on the closed PR's branch at `rev` in `dir` (its remote copy, for
/// pushed ones), once per tip. Whether it raised one.
fn flag(app: &App, c: &Closed, dir: &str, rev: &str) -> Result<bool> {
    let remote = app.cfg.pr_body.remote.clone();
    let shas = past(dir, c, rev, &remote);
    let Some(tip) = shas.first() else { return Ok(false) };
    let me = rf("task", c.task.id());
    let how = if c.merged { "merged" } else { "was closed without merging" };
    let text = format!(
        "{me}'s PR #{} {how}, but {} on its branch {} came after: no PR carries them, so they aren't on {}. Put them on a new branch off {} and open a PR for them.",
        c.num,
        named(&shas),
        c.branch,
        base_name(c),
        base_ref(app, c)
    );
    let key = format!("stranded:{}:{}", c.task.id(), short(tip));
    if prflow::flow(&c.task).s("stranded") == Some(tip.as_str()) {
        return Ok(false);
    }
    dispatch::add_alert_keyed(app, &text, Some(c.task.id()), c.task.i("goal_id"), &key)?;
    prflow::merge_flow(app, c.task.id(), vec![("stranded", json!(tip))])?;
    board::log_event(app, c.task.id(), board::BOARD, "status", &format!("Stranded: {}", one_line(&text, 400)))?;
    Ok(true)
}

/// After a push from terminal `sid` in `dir` that went through: commits it put on the branch of a
/// closed PR the terminal worked on are flagged.
pub fn after_push(app: &App, sid: &str, dir: &str) -> Result<bool> {
    if sid.is_empty() || !Path::new(dir).is_dir() {
        return Ok(false);
    }
    let on = git(dir, &["symbolic-ref", "--short", "-q", "HEAD"], GIT_SECS);
    let branch = on.out.trim();
    if on.code != 0 || branch.is_empty() {
        return Ok(false);
    }
    let remote = app.cfg.pr_body.remote.clone();
    let url = git(dir, &["remote", "get-url", &remote], GIT_SECS).out.trim().to_string();
    let Some(c) = for_branch(app, sid, branch, &url)? else { return Ok(false) };
    flag(app, &c, dir, &format!("refs/remotes/{remote}/{branch}"))
}

/// When the board reads `t`'s PR merged or closed: commits already pushed to its branch past the
/// PR's head (as the task's checkout last saw the remote) are flagged.
pub fn on_closed(app: &App, t: &Row) -> Result<bool> {
    let t = board::get_task(app, t.id())?;
    let Some(c) = closed(app, &t)? else { return Ok(false) };
    if c.head.is_none() || open_elsewhere(app, &c)? {
        return Ok(false);
    }
    let Some(dir) = crate::propen::dir_for(&t, "") else { return Ok(false) };
    flag(app, &c, &dir, &format!("refs/remotes/{}/{}", app.cfg.pr_body.remote, c.branch))
}

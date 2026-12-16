//! Backports: a PR into a branch other than the default (a release branch) whose every commit is on the
//! default branch already, matched by content (`git cherry`, so cherry-picks count). That code was
//! reviewed and checked on its way into the default branch, so its port skips the pre-PR code review,
//! waits for no expected checks (only the ones that start on it), and the owner's review is marked done
//! for them. One commit that isn't on the default branch (a conflict fix, a tweak) and it's ordinary work.
//!
//! On unless the project turns it off (`tb project set <name> --backports off`, `[pr.projects.<name>]
//! backports`). The PR's verdict is kept per push in the flow (`backport`: its head and whether it is one).

use serde_json::{json, Value};

use crate::app::App;
use crate::board;
use crate::util::*;
use crate::worktrees::{git, GIT_SECS};

/// Whether the project's backports skip the review, check wait and owner review: on unless it says off.
pub fn on(app: &App, project: Option<&str>) -> bool {
    crate::projects::pr_rules(app, project).backports.unwrap_or(true)
}

/// What shows a push is a backport: how many commits it has, all on `default` already.
#[derive(Debug, PartialEq)]
pub struct Proof {
    pub commits: usize,
    pub default: String,
}

impl Proof {
    pub fn why(&self) -> String {
        let all = if self.commits == 1 { "its commit is".to_string() } else { format!("all {} of its commits are", self.commits) };
        format!("a backport: {all} on {} already", self.default)
    }
}

/// The default branch as origin has it: `origin/HEAD`'s branch, else origin/main or origin/master.
fn default_ref(dir: &str) -> Option<String> {
    let head = git(dir, &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"], GIT_SECS);
    let has = |r: &str| git(dir, &["rev-parse", "--verify", "--quiet", &format!("refs/remotes/{r}")], GIT_SECS).code == 0;
    Some(head.out.trim().to_string())
        .filter(|h| head.code == 0 && h.starts_with("origin/"))
        .into_iter()
        .chain(["origin/main".to_string(), "origin/master".to_string()])
        .find(|r| has(r))
}

/// Whether `head`'s commits past `base` (a branch name, `origin/` optional) are each on the default branch
/// already. None when they aren't, there are none, `base` is the default branch, or git can't tell.
pub fn proof(dir: &str, base: &str, head: &str) -> Option<Proof> {
    let default = default_ref(dir)?;
    let base = format!("origin/{}", base.trim_start_matches("origin/"));
    if base == default || git(dir, &["rev-parse", "--verify", "--quiet", &format!("refs/remotes/{base}")], GIT_SECS).code != 0 {
        return None;
    }
    let cherry = git(dir, &["cherry", &default, head, &base], GIT_SECS);
    if cherry.code != 0 {
        return None;
    }
    let lines: Vec<&str> = cherry.out.lines().filter(|l| !l.trim().is_empty()).collect();
    (!lines.is_empty() && lines.iter().all(|l| l.starts_with("- "))).then(|| Proof { commits: lines.len(), default: default.trim_start_matches("origin/").to_string() })
}

/// Why task `t`'s submit skips the code review as a backport, when it does: its PR is set to go into
/// another branch, it stacks on nothing, its worktree has no uncommitted changes, and every commit is on
/// the default branch already.
pub fn at_submit(app: &App, t: &Row) -> Result<Option<String>> {
    if !on(app, t.s("project")) {
        return Ok(None);
    }
    let Some(base) = crate::steps::chosen_base(app, t)? else { return Ok(None) };
    if crate::samepr::anchor(app, t)?.is_some() || crate::stack::base_branch(app, t)?.is_some() {
        return Ok(None);
    }
    let dir = crate::code_review::worktree(app, t);
    let status = git(&dir, &["status", "--porcelain", "--untracked-files=no"], GIT_SECS);
    if status.code != 0 || !status.out.trim().is_empty() {
        return Ok(None);
    }
    Ok(proof(&dir, &base, "HEAD").map(|p| p.why()))
}

/// Works out, once per push, whether the task's PR is a backport, and keeps it in the flow (`backport`).
/// Outside any transaction: it runs git. A head git doesn't have yet is left for a later read.
pub fn note(app: &App, t: &Row, rec: &Value) -> Result<()> {
    let (head, base) = (rec["head"].as_str().unwrap_or(""), rec["base"].as_str().unwrap_or(""));
    if head.is_empty() || base.is_empty() || !on(app, t.s("project")) {
        return Ok(());
    }
    let f = crate::prflow::flow(t);
    if f.get("backport").and_then(|b| b["head"].as_str()) == Some(head) {
        return Ok(());
    }
    let dir = crate::code_review::worktree(app, t);
    if git(&dir, &["cat-file", "-e", &format!("{head}^{{commit}}")], GIT_SECS).code != 0 {
        return Ok(());
    }
    let found = proof(&dir, base, head);
    app.db.tx(|| {
        let entry = json!({"head": head, "is": found.is_some(), "why": found.as_ref().map(Proof::why)});
        crate::prflow::merge_flow(app, t.id(), vec![("backport", entry)])?;
        if let Some(p) = &found {
            board::log_event(app, t.id(), board::BOARD, "note", &format!("PR #{} is {}: no wait for checks that don't start, and no owner review", t.i0("pr_num"), p.why()))?;
        }
        Ok(())
    })
}

/// Whether this push of the PR is a backport, as [`note`] found.
pub fn is(app: &App, t: &Row, f: &Row, rec: &Value) -> bool {
    let Some(b) = f.get("backport") else { return false };
    on(app, t.s("project")) && b["is"] == true && rec["head"].as_str().is_some_and(|h| b["head"].as_str() == Some(h))
}

/// Whether the PR's latest push seen is a backport.
pub fn latest(app: &App, t: &Row) -> bool {
    on(app, t.s("project")) && crate::prflow::flow(t).get("backport").is_some_and(|b| b["is"] == true)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn run(dir: &std::path::Path, args: &[&str]) -> String {
        let o = Command::new("git").arg("-C").arg(dir).args(args).env("GIT_AUTHOR_NAME", "t").env("GIT_AUTHOR_EMAIL", "t@t").env("GIT_COMMITTER_NAME", "t").env("GIT_COMMITTER_EMAIL", "t@t").output().unwrap();
        assert!(o.status.success(), "git {args:?}: {}", String::from_utf8_lossy(&o.stderr));
        String::from_utf8_lossy(&o.stdout).trim().to_string()
    }

    fn commit(dir: &std::path::Path, file: &str, text: &str) -> String {
        std::fs::write(dir.join(file), text).unwrap();
        run(dir, &["add", file]);
        run(dir, &["commit", "-qm", file]);
        run(dir, &["rev-parse", "HEAD"])
    }

    /// An origin with master and release/1.x, cloned; the clone's master has a fix the release lacks.
    fn repos() -> (tempfile::TempDir, std::path::PathBuf, String) {
        let tmp = tempfile::tempdir().unwrap();
        let origin = tmp.path().join("origin");
        std::fs::create_dir(&origin).unwrap();
        run(&origin, &["init", "-q", "-b", "master"]);
        commit(&origin, "a", "1");
        run(&origin, &["branch", "release/1.x"]);
        let fix = commit(&origin, "fix", "fixed");
        let clone = tmp.path().join("clone");
        run(tmp.path(), &["clone", "-q", origin.to_str().unwrap(), clone.to_str().unwrap()]);
        run(&clone, &["checkout", "-q", "-b", "port", "origin/release/1.x"]);
        (tmp, clone, fix)
    }

    #[test]
    fn a_cherry_pick_of_the_default_branch_is_a_backport() {
        let (_tmp, clone, fix) = repos();
        run(&clone, &["cherry-pick", "-x", &fix]);
        let p = proof(clone.to_str().unwrap(), "release/1.x", "HEAD").expect("a backport");
        assert_eq!(p, Proof { commits: 1, default: "master".into() });
        assert_eq!(p.why(), "a backport: its commit is on master already");
    }

    #[test]
    fn a_commit_not_on_the_default_branch_makes_it_ordinary_work() {
        let (_tmp, clone, fix) = repos();
        run(&clone, &["cherry-pick", "-x", &fix]);
        commit(&clone, "tweak", "only here");
        assert_eq!(proof(clone.to_str().unwrap(), "release/1.x", "HEAD"), None);
    }

    #[test]
    fn no_commits_or_a_pr_into_the_default_branch_isnt_one() {
        let (_tmp, clone, fix) = repos();
        assert_eq!(proof(clone.to_str().unwrap(), "release/1.x", "HEAD"), None, "nothing to port");
        run(&clone, &["cherry-pick", "-x", &fix]);
        assert_eq!(proof(clone.to_str().unwrap(), "master", "HEAD"), None, "into the default branch");
        assert_eq!(proof(clone.to_str().unwrap(), "origin/nope", "HEAD"), None, "a base origin hasn't got");
    }
}

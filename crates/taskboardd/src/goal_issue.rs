//! A goal made for a GitHub issue closes it when the goal finishes. A goal's tasks each ship their own PR
//! and each says "Part of #<n>", so GitHub closes nothing; the board closes the issue once the whole goal
//! is done, with a comment naming the goal's merged PRs. The issue is the one the goal's name, tldr or
//! outcome names (its link, or "issue #<n>"), in the repo of the goal's merged GitHub PRs. A goal with a
//! failed task leaves its issue open: some of what it asked for didn't ship.

use regex::Regex;

use crate::app::App;
use crate::util::*;
use crate::{board, prhost};

/// The GitHub issues `text` names in `repo`: `https://github.com/<repo>/issues/<n>` and "issue #<n>".
pub fn named(text: &str, repo: &str) -> Vec<i64> {
    let link = Regex::new(&format!(r"(?i)github\.com/{}/issues/(\d+)", regex::escape(repo))).unwrap();
    let word = Regex::new(r"(?i)\bissue\s+#(\d+)\b").unwrap();
    let mut out: Vec<i64> = vec![];
    for c in link.captures_iter(text).chain(word.captures_iter(text)) {
        if let Ok(n) = c[1].parse::<i64>() {
            if !out.contains(&n) {
                out.push(n);
            }
        }
    }
    out
}

/// The goal just finished: queue the close of the issues it was made for.
pub fn finished(app: &App, goal: &Row) -> Result<()> {
    let tasks = board::goal_tasks(app, goal.id())?;
    if tasks.iter().any(|t| t.b("failed")) {
        return Ok(());
    }
    let merged: Vec<&Row> = tasks
        .iter()
        .filter(|t| t.s("pr_host") == Some("github") && t.s("pr_state").is_some_and(|s| s.eq_ignore_ascii_case("merged")) && t.i("pr_num").is_some())
        .collect();
    let Some(repo) = merged.first().and_then(|t| t.s("pr_repo")).map(str::to_string) else { return Ok(()) };
    if merged.iter().any(|t| t.s("pr_repo") != Some(repo.as_str())) {
        return Ok(());
    }
    let prs: Vec<i64> = merged.iter().filter_map(|t| t.i("pr_num")).collect();
    let text = [goal.st("name"), goal.st("tldr"), goal.st("outcome")].join("\n");
    let issues: Vec<i64> = named(&text, &repo).into_iter().filter(|n| !prs.contains(n)).collect();
    if issues.is_empty() {
        return Ok(());
    }
    let gid = goal.id();
    let list = prs.iter().map(|n| format!("#{n}")).collect::<Vec<_>>().join(", ");
    let comment = format!("Done: {} finished with {list} merged.", goal.st("name"));
    app.queue_hook(Box::new(move |a: &App| {
        let host = match prhost::host_for(a, "github") {
            Ok(h) => h,
            Err(e) => return a.info(format!("goal issue: {} couldn't reach GitHub: {e}", rf("goal", gid))),
        };
        for n in &issues {
            let note = match host.close_issue(&repo, *n, &comment) {
                Ok(true) => format!("Closed GitHub issue {repo}#{n}: the goal finished with {list} merged."),
                Ok(false) => continue,
                Err(e) => format!("Couldn't close GitHub issue {repo}#{n}: {e}"),
            };
            a.info(format!("goal issue: {}: {note}", rf("goal", gid)));
            let _ = board::add_goal_note(a, gid, "reference", &note, None, false, None);
        }
    }));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_issues_by_link_and_by_word() {
        let t = "Per-PR auto-cancel. GitHub issue #1271. See https://github.com/o/r/issues/12 and https://github.com/x/y/issues/9.";
        assert_eq!(named(t, "o/r"), vec![12, 1271]);
        assert_eq!(named("Fixes the build (#44)", "o/r"), Vec::<i64>::new(), "a bare #n could be a PR");
        assert_eq!(named("issue #5, Issue #5", "o/r"), vec![5]);
    }
}

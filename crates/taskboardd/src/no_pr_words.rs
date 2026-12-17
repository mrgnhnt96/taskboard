//! A task whose title or detail says it ends without a PR ("Measure only; no product code, no PR")
//! is set to end without one when it's made or its title or detail changes, so its handoff leaves out
//! the PR flow and its ticket. Only a task with no PR setting of its own: `tb task set T<n> --pr yes`
//! (or `--pr` on `tb task new`) wins, and undoes it. The same goes for a task the Jira desk refused a
//! ticket because it opens no PR ([`desk_refused`]), and a miss on a goal's done-when that only asks for a
//! check run is made a task that ends without one ([`check_run`], `misses::hand_off`).

use crate::app::App;
use crate::util::*;
use crate::{board, fields, projects, samepr, stack};

const PHRASES: &[&str] = &["no pr", "no pull request", "without a pr", "without a pull request", "measure only", "measurement only"];

/// A word after "no PR" that makes PR describe something else ("no PR yet", "no PR review").
const NOT_AFTER: &[&str] = &[
    "yet", "until", "review", "reviews", "reviewer", "reviewers", "comment", "comments", "body", "description", "title", "link", "number",
    "branch", "check", "checks", "stage", "step", "steps",
];

/// A word before the phrase that makes it a fallback, not what the task is ("if it needs nothing, finish with no PR").
const NOT_BEFORE: &[&str] = &["with", "if"];

/// The phrase in the text that says the task ends without a PR, if one does.
pub fn phrase(text: &str) -> Option<&'static str> {
    let text = text.to_lowercase().split_whitespace().collect::<Vec<_>>().join(" ");
    PHRASES.iter().copied().find(|p| text.match_indices(p).any(|(at, _)| stands_alone(&text, at, p.len())))
}

fn stands_alone(text: &str, at: usize, len: usize) -> bool {
    let word_char = |c: char| c.is_alphanumeric() || c == '-' || c == '_';
    let before = &text[..at];
    if before.chars().next_back().is_some_and(word_char) {
        return false;
    }
    let prev = before.split_whitespace().next_back().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric());
    if NOT_BEFORE.contains(&prev) {
        return false;
    }
    let rest = &text[at + len..];
    if rest.chars().next().is_some_and(word_char) {
        return false;
    }
    let next = rest.split_whitespace().next().unwrap_or("").trim_matches(|c: char| !c.is_alphanumeric());
    !NOT_AFTER.contains(&next)
}

/// Sets a task whose words say it ends without a PR to end without one, dropping its ticket unless one
/// is linked, and logs how to undo it. False when nothing changed.
pub fn apply(app: &App, id: i64, who: &str) -> Result<bool> {
    let t = board::get_task(app, id)?;
    let Some(said) = phrase(&format!("{}\n{}", t.st("title"), t.st("detail"))) else { return Ok(false) };
    if !may_drop(app, &t)? {
        return Ok(false);
    }
    let ticket = if has(t.s("jira_key")) { "" } else { " and no ticket" };
    let text = format!("Ends without a PR{ticket}: it says “{said}”. If it should end in one: tb task set {} --pr yes", rf("task", id));
    drop_pr(app, &t, who, &text)?;
    Ok(true)
}

/// The Jira desk refused task `id`'s ticket because the task opens no PR (`no_pr`, from `tb jira J<n> fail
/// "<why>" no_pr=yes`, or `why` saying so): it's set to end without a PR and with no ticket, so it starts
/// instead of waiting for a ticket nobody will make. False when the task keeps its PR (it asked for one,
/// opened one, or shares or stacks on another's), and the refusal stays a failure.
pub fn desk_refused(app: &App, id: i64, why: &str, no_pr: bool) -> Result<bool> {
    let t = board::get_task(app, id)?;
    if !(no_pr || refusal_says_no_pr(why)) || has(t.s("jira_key")) || !may_drop(app, &t)? {
        return Ok(false);
    }
    let text = format!(
        "Ends without a PR and no ticket: the Jira desk said it opens no PR ({}). If it should end in one: tb task set {} --pr yes --jira new",
        why.trim().trim_end_matches('.'),
        rf("task", id)
    );
    drop_pr(app, &t, board::BOARD, &text)?;
    Ok(true)
}

/// Words in a refused ticket that say the task opens no PR ("a check run opens no PR").
const REFUSALS: &[&str] = &["opens no pr", "open no pr", "doesn't open a pr", "does not open a pr", "won't open a pr", "will not open a pr", "ends without a pr"];

/// Whether a refusal's words say the task it's for opens no PR.
pub fn refusal_says_no_pr(why: &str) -> bool {
    let text = why.to_lowercase().replace('’', "'").split_whitespace().collect::<Vec<_>>().join(" ");
    REFUSALS.iter().any(|p| text.contains(p)) || phrase(&text).is_some()
}

/// Words that start a miss that only asks for a check: run something again, or confirm a fix.
const CHECK_VERBS: &[&str] = &["re-run", "rerun", "re-check", "recheck", "re-test", "retest", "re-verify", "confirm", "verify", "check"];

/// Words in a miss that ask for a change, so a check verb before them doesn't make it a check run.
const CHANGE_VERBS: &[&str] = &["fix", "fixes", "add", "build", "write", "implement", "change", "make", "update", "patch", "port", "remove", "need", "needs"];

/// Words before a change word that make it a noun (“the fix”, “its update”).
const NOUN_BEFORE: &[&str] = &["the", "a", "an", "its", "this", "that", "these", "those", "their", "our", "his", "her", "last", "latest", "new"];

/// Whether a miss asks only for a check run (“Re-run tb doctor on a clean HOME”, “Confirm the fix on a clean
/// machine”): its title, or else the first line of its detail, starts with a check verb, and neither asks for a
/// change. A task made from one ends without a PR and needs no ticket.
pub fn check_run(title: &str, detail: &str) -> bool {
    let line = detail.lines().map(str::trim).find(|l| !l.is_empty()).unwrap_or("");
    let (title, line) = (words(title), words(line));
    let asks = |w: &[String]| {
        let Some(first) = w.first() else { return false };
        CHECK_VERBS.contains(&first.as_str()) || (first == "run" && w.iter().any(|x| x == "again"))
    };
    // A change word after an article or possessive is a noun (“confirm the fix”), not a change asked for.
    let changes = |w: &[String]| w.iter().enumerate().any(|(i, x)| CHANGE_VERBS.contains(&x.as_str()) && !(i > 0 && NOUN_BEFORE.contains(&w[i - 1].as_str())));
    (asks(&title) || asks(&line)) && !changes(&title) && !changes(&line)
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase().split_whitespace().map(|w| w.trim_matches(|c: char| !c.is_alphanumeric() && c != '-').to_string()).filter(|w| !w.is_empty()).collect()
}

/// Whether the board may set task `t` to end without a PR on its own: it has no PR setting of its own, isn't a
/// design, research or human task, has opened none, isn't finished, neither stacks nor shares a PR, and its
/// project ships PRs at all.
fn may_drop(app: &App, t: &Row) -> Result<bool> {
    let id = t.id();
    Ok(!(t.i("ships_pr").is_some()
        || t.s("kind").is_some_and(|k| !k.is_empty())
        || has(t.s("pr_url"))
        || matches!(t.s("status"), Some("done") | Some("failed"))
        || stack::parent_id(t).is_some()
        || samepr::anchor_id(t).is_some()
        || !samepr::members(app, id)?.is_empty()
        || !stack::children(app, id)?.is_empty()
        || !projects::ships_prs(app, &t.st("project"))?))
}

/// Sets task `t` to end without a PR, dropping its ticket unless one is linked, and logs `text`.
fn drop_pr(app: &App, t: &Row, who: &str, text: &str) -> Result<()> {
    let id = t.id();
    if has(t.s("jira_key")) {
        board::update_task(app, id, fields!["ships_pr" => 0])?;
    } else {
        board::update_task(app, id, fields!["ships_pr" => 0, "jira_none" => 1])?;
        crate::jira::drop_pending_for_task(app, id)?;
    }
    board::log_event(app, id, who, "note", text)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{check_run, phrase, refusal_says_no_pr};

    #[test]
    fn says_no_pr() {
        assert_eq!(phrase("Measure only; no product code, no PR"), Some("no pr"));
        assert_eq!(phrase("Measure only, then report"), Some("measure only"));
        assert_eq!(phrase("A measurement only task"), Some("measurement only"));
        assert_eq!(phrase("Ends without a PR."), Some("without a pr"));
        assert_eq!(phrase("No pull request: write it up"), Some("no pull request"));
        assert_eq!(phrase("Investigate it (no PR)"), Some("no pr"));
        assert_eq!(phrase("no\n  PR"), Some("no pr"));
    }

    #[test]
    fn keeps_pr_words_that_mean_something_else() {
        for text in [
            "No PR yet, so open one",
            "Open no duplicate PR",
            "We want no new PRs this week",
            "no PRs for the old branch",
            "There's no PR review on it",
            "Piano pr",
            "a no-PR task",
            "If it needs nothing after all, finish with no PR and say why.",
            "Open one if no PR covers it",
            "Fix the empty-state copy",
        ] {
            assert_eq!(phrase(text), None, "{text}");
        }
    }

    #[test]
    fn reads_a_refusal_that_says_the_task_opens_no_pr() {
        for why in [
            "A check run opens no PR, so it needs no ticket. Mark it --pr no --jira none, or resend if it will open a PR",
            "This task doesn’t open a PR",
            "It won't open a PR: it only re-runs the suite",
            "Measure only; no PR",
        ] {
            assert!(refusal_says_no_pr(why), "{why}");
        }
        for why in ["PROJ needs a team", "The Jira desk didn't answer in time", "No PR link yet", "Jira returned 401"] {
            assert!(!refusal_says_no_pr(why), "{why}");
        }
    }

    #[test]
    fn tells_a_check_run_from_a_fix() {
        for title in [
            "Re-run tb doctor on a clean HOME",
            "Rerun the checklist suite on hello",
            "Confirm the fix on a clean machine",
            "Verify sign-in on Android after the merge",
            "Run the release smoke test again",
            "Check that the widget shows on a fresh install",
        ] {
            assert!(check_run(title, ""), "{title}");
        }
        for title in [
            "Sign-in fails on Android",
            "Confirm and fix the flaky focus check",
            "Verify the build, then fix what fails",
            "Verify step needs an update for the new flag",
            "Run the migration on live",
            "Nothing re-runs the checklist suite",
            "Checklist hello suite fails 3 of 7 tests",
            "",
        ] {
            assert!(!check_run(title, ""), "{title}");
        }
        // The detail's first line can say it, when the title only names the gap.
        assert!(check_run("Nothing re-runs the checklist suite after the fixes", "Re-run the checklist suite on hello and kaepora.\nSee T12."));
        assert!(!check_run("Nothing re-runs the checklist suite", "The suite fails on hello.\nRe-run it after."), "only the first line counts");
        assert!(!check_run("Re-run the checklist suite", "Fix what fails, then re-run it."), "the detail asks for a change");
    }
}

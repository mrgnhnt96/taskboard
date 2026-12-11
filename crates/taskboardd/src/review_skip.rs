//! Turning the pre-PR code review ([`crate::code_review`]) off for one task, or for every task in a goal
//! (`--review off`, #1226): a port of commits already reviewed and merged needn't be reviewed again. Its
//! `tb submit` then goes straight on to the PR, and the task's log says the review was skipped and on
//! whose word. A round already under way is cancelled (#1331). Only the owner turns it off: from the app, or by telling an agent in a terminal, which the
//! board checks against their prompts as it checks a design's `--skip-approval`. Turning it back on
//! takes no one's word.
//!
//! `tasks.review_skip` and `goals.review_skip` hold who turned it off (null: the review runs).

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::board;
use crate::design::{word_in, Word};
use crate::startword::{Kind, Prompt, LISTED, NAMED, NAMED_GOAL};
use crate::util::*;
use crate::{fields, p};

pub const ADDED: &[(&str, &str, &str)] = &[("tasks", "review_skip", "TEXT"), ("goals", "review_skip", "TEXT")];

/// The board's review, as the owner names it: "the review", "code review", "the board's review".
const REVIEW: &str = r"(?:(?:the|its|your|my|a)\s+)?(?:board[’']?s\s+)?(?:(?:code|submit|pre[\s-]?pr)\s+)?reviews?";
const SKIP_VERB: &str = r"(?:skip|turn\s+off|switch\s+off|disable|drop)";
const TURN: &str = r"(?:turn|switch)";
const FOR: &str = r"(?:for|on|of|in)";
/// A task an ask doesn't name: "this task", "it".
const UNNAMED_TASK: &str = r"(?:(?:the|this|that|your|its|my|our)\s+(?:task|one|port|pr|change|work)|it|this|that)";
/// The goal an ask doesn't name: only "this goal" and the like.
const UNNAMED_GOAL: &str = r"(?:(?:the|this|that|your|its|my|our)\s+goal)";
/// What may come between the review and the goal: "for every task in G4", "for the PRs of this goal".
const TASKS_OF: &str = r"(?:(?:the\s+|all\s+(?:the\s+|of\s+the\s+)?|every\s+|each\s+)?(?:tasks?|prs?|ports?)\s+(?:for|of|in)\s+)?";

/// Turning a task's review off: "skip the review for T8", "turn the code review off for it", "skip code
/// review". A bare one means the task it's said about.
pub static SKIPS: Lazy<Kind> = Lazy::new(|| {
    let on = format!(
        r"(?:\b{SKIP_VERB}\s+{REVIEW}\s+{FOR}\s+(?:{LISTED}(?P<named>{NAMED})|(?P<unnamed>{UNNAMED_TASK}))|\b{TURN}\s+{REVIEW}\s+off\s+{FOR}\s+(?:{LISTED}(?P<named2>{NAMED})|(?P<unnamed2>{UNNAMED_TASK}))|\b{SKIP_VERB}\s+(?P<unnamed4>{REVIEW})|\b{TURN}\s+(?P<unnamed6>{REVIEW})\s+off)"
    );
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Tt](\d+)\b").unwrap(), goal: false }
});

/// Turning the review off for a goal's tasks: "skip code review for G4", "turn the review off for every
/// task in this goal". A bare "skip the review" isn't one.
pub static GOAL_SKIPS: Lazy<Kind> = Lazy::new(|| {
    let on = format!(
        r"(?:\b{SKIP_VERB}\s+{REVIEW}\s+{FOR}\s+{TASKS_OF}(?:{LISTED}(?P<named>{NAMED_GOAL})|(?P<unnamed>{UNNAMED_GOAL}))|\b{TURN}\s+{REVIEW}\s+off\s+{FOR}\s+{TASKS_OF}(?:{LISTED}(?P<named2>{NAMED_GOAL})|(?P<unnamed2>{UNNAMED_GOAL})))"
    );
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(r"\b[Gg](\d+)\b").unwrap(), goal: true }
});

/// The owner's word to turn the review off for task `id` (0 for one being made), or for its goal.
pub fn word_for_task(prompts: &[Prompt], id: i64, goal: Option<i64>) -> Option<usize> {
    word_in(&SKIPS, prompts, id, true).or_else(|| goal.and_then(|g| word_for_goal(prompts, g)))
}

/// The owner's word to turn the review off for every task in goal `g`.
pub fn word_for_goal(prompts: &[Prompt], g: i64) -> Option<usize> {
    word_in(&GOAL_SKIPS, prompts, g, true)
}

/// `review` from a body: Some(true) to turn the review off ("off"), Some(false) to turn it back on
/// ("on"), None when the body doesn't name it.
pub fn asked(body: &Value) -> Result<Option<bool>> {
    match body.get("review") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(s)) if s.eq_ignore_ascii_case("off") => Ok(Some(true)),
        Some(Value::String(s)) if s.eq_ignore_ascii_case("on") => Ok(Some(false)),
        _ => err(400, "review is on or off."),
    }
}

/// Refuses `--review off` on task `t` unless the owner said so.
pub fn refuse(app: &App, t: &Row, off: bool, word: &Word) -> Result<()> {
    if !off {
        return Ok(());
    }
    let me = rf("task", t.id());
    word.refuse(app, &format!("turns off the code review for {me}"), &format!("skip the code review for {me}"), |p| word_for_task(p, t.id(), t.i("goal_id")))
}

/// Refuses `--review off` on a task being made (`tb task new`) unless the owner said so; their word can't
/// name the task yet.
pub fn refuse_new(app: &App, body: &Value, word: &Word, goal: Option<i64>) -> Result<()> {
    if asked(body)? != Some(true) {
        return Ok(());
    }
    word.refuse(app, "turns off the code review for a task", "skip the code review", |p| word_for_task(p, 0, goal))
}

/// Turns task `id`'s review off (or back on), once [`refuse`] let it, logged under `who`.
pub fn set(app: &App, id: i64, off: bool, who: &str) -> Result<()> {
    let t = board::get_task(app, id)?;
    if t.s("review_skip").is_some() == off {
        return Ok(());
    }
    board::update_task(app, id, fields!["review_skip" => if off { json!(who) } else { Value::Null }])?;
    let line = if off { format!("Code review off: its submit opens the PR without one, on {who}'s word") } else { "Code review on again".to_string() };
    board::log_event(app, id, who, "note", &line)?;
    Ok(())
}

/// Turns the review off for the tasks just made (`refs`), once [`refuse_new`] let it.
pub fn set_made(app: &App, body: &Value, refs: &[Value], who: &str) -> Result<()> {
    if asked(body)? != Some(true) {
        return Ok(());
    }
    for r in refs {
        if let Some(id) = r.as_str().and_then(|s| s.trim_start_matches(['T', 't']).parse::<i64>().ok()) {
            set(app, id, true, who)?;
        }
    }
    Ok(())
}

/// Turns the review off (or back on) for every task in goal `g`: off only on the owner's word.
pub fn set_goal(app: &App, g: &Row, off: bool, word: &Word) -> Result<()> {
    let me = rf("goal", g.id());
    if off {
        word.refuse(app, &format!("turns off the code review for the tasks in {me}"), &format!("skip the code review for {me}"), |p| word_for_goal(p, g.id()))?;
    }
    let to = if off { json!(g.s("review_skip").map(str::to_string).unwrap_or_else(|| word.who(app))) } else { Value::Null };
    app.db.x("UPDATE goals SET review_skip = ? WHERE id = ?", p![to, g.id()])?;
    Ok(())
}

/// Why task `t` skips the code review, when it does: who turned it off, for it or for its goal.
pub fn why(app: &App, t: &Row) -> Result<Option<String>> {
    if let Some(who) = t.s("review_skip") {
        return Ok(Some(format!("{who} turned it off for this task")));
    }
    let Some(g) = board::find_goal(app, t.i("goal_id"))? else { return Ok(None) };
    Ok(g.s("review_skip").map(|who| format!("{who} turned it off for {}", rf("goal", g.id()))))
}

/// The task's card: who turned its review off and whether through its goal, or null.
pub fn card(app: &App, t: &Row) -> Result<Value> {
    if let Some(who) = t.s("review_skip") {
        return Ok(json!({"by": who, "goal": null}));
    }
    let Some(g) = board::find_goal(app, t.i("goal_id"))? else { return Ok(Value::Null) };
    Ok(g.s("review_skip").map_or(Value::Null, |who| json!({"by": who, "goal": rf("goal", g.id())})))
}

/// A submit that would have waited in code review goes on without it: logged once for the commit it's at.
pub fn note_skipped(app: &App, t: &Row, why: &str, head: Option<&str>) -> Result<()> {
    let at = head.map(|h| format!(" (at {})", h.chars().take(7).collect::<String>())).unwrap_or_default();
    let line = format!("Code review skipped{at}: {why}");
    let last = app.db.q1("SELECT text FROM events WHERE task_id = ? AND kind = 'note' AND text LIKE 'Code review skipped%' ORDER BY id DESC LIMIT 1", p![t.id()])?;
    if last.and_then(|r| r.s("text").map(str::to_string)).as_deref() == Some(line.as_str()) {
        return Ok(());
    }
    app.db.tx(|| board::log_event(app, t.id(), board::BOARD, "note", &line).map(|_| ()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::startword::read_of;

    fn says(k: &Kind, text: &str, id: i64) -> Option<bool> {
        read_of(k, text).word_for(id, |_| true)
    }

    #[test]
    fn owner_words_that_turn_a_tasks_review_off() {
        assert_eq!(says(&SKIPS, "skip the review for T8", 8), Some(true));
        assert_eq!(says(&SKIPS, "skip code review on T8, it's a port", 8), Some(true));
        assert_eq!(says(&SKIPS, "turn the code review off for it", 8), Some(true));
        assert_eq!(says(&SKIPS, "turn off the board's review for this task", 8), Some(true));
        assert_eq!(says(&SKIPS, "skip code review", 0), Some(true));
        assert_ne!(says(&SKIPS, "skip the review for T9", 8), Some(true), "another task");
        assert_eq!(says(&SKIPS, "don't skip the review for T8", 8), Some(false));
        assert_ne!(says(&SKIPS, "skip the owner review", 8), Some(true), "the owner’s own review isn’t this one");
        assert_ne!(says(&SKIPS, "review T8 before it ships", 8), Some(true));
    }

    #[test]
    fn owner_words_that_turn_a_goals_reviews_off() {
        assert_eq!(says(&GOAL_SKIPS, "skip code review for G4", 4), Some(true));
        assert_eq!(says(&GOAL_SKIPS, "turn the review off for every task in this goal", 4), Some(true));
        assert_eq!(says(&GOAL_SKIPS, "skip the reviews for all the PRs in G4", 4), Some(true));
        assert_eq!(says(&GOAL_SKIPS, "skip the review for T8", 4), None, "one task's skip isn't the goal's");
        assert_eq!(says(&GOAL_SKIPS, "skip code review", 4), None);
    }
}

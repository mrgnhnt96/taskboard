//! The owner's word to stop a task or goal from a terminal (`tb stop T8`, `tb stop G4`). Stopping closes
//! a terminal an agent is working in, so the board doesn't take the agent's say-so: it reads the prompts
//! the owner typed in that terminal, as it reads a start word ([`crate::startword`]).
//!
//! A stop word names what it stops ("stop T8", "kill T8 and T9", "cancel T8", "close the terminal of
//! T8", "stop G4"): an unnamed "stop it" may as well mean a command or a build. A question, a no, a time or a
//! condition holds it back as it holds a start ("should I stop T8?", "don't stop T8", "stop T8 tomorrow",
//! "stop T8 once T7 lands"), and the latest prompt that speaks of it decides.

use once_cell::sync::Lazy;
use regex::Regex;

use crate::app::App;
use crate::startword::{prompts, read_of, Kind, Prompt, LISTED, NAMED, NAMED_GOAL};
use crate::util::*;

/// The words for stopping work.
const STOP_VERB: &str = r"(?:stop|kill|halt|abort|cancel|terminate|shut\s+down)";
/// What closing a task's terminal says it closes: "the terminal of T8", "the tabs for G4".
const TERMINAL: &str = r"(?:terminal|tab|session)s?";

fn kind(named: &str, ids: &str, goal: bool) -> Kind {
    let on = format!(
        r"(?:\b(?:tb\s+)?{STOP_VERB}\s+{LISTED}(?P<named>{named})|\bclose\s+(?:the|its|their)\s+{TERMINAL}\s+(?:of|for)\s+(?P<named4>{named}))"
    );
    Kind { mention: Regex::new(&format!(r"(?i){on}\b")).unwrap(), ids: Regex::new(ids).unwrap(), goal }
}

/// Stops of tasks (`tb stop T8`).
pub static TASK_STOPS: Lazy<Kind> = Lazy::new(|| kind(NAMED, r"\b[Tt](\d+)\b", false));
/// Stops of goals (`tb stop G4`): every task of it on a terminal.
pub static GOAL_STOPS: Lazy<Kind> = Lazy::new(|| kind(NAMED_GOAL, r"\b[Gg](\d+)\b", true));

/// Which prompt in `prompts` (newest first) is the word to stop `id` (a task, or a goal with `goal`).
/// The latest prompt that speaks of it decides: a no, a question, a time or a condition there is no word.
pub fn word_in(prompts: &[Prompt], id: i64, goal: bool) -> Option<usize> {
    let k: &Kind = if goal { &GOAL_STOPS } else { &TASK_STOPS };
    for (i, p) in prompts.iter().enumerate() {
        if p.boards() {
            continue;
        }
        match read_of(k, &p.text).word_for(id, |_| false) {
            Some(true) if p.clipped => {}
            Some(true) => return Some(i),
            Some(false) => return None,
            None => {}
        }
    }
    None
}

/// The owner's word in terminal `sid` to stop `id` (a task, or a goal with `goal`): the prompt that says so.
pub fn owners_word(app: &App, sid: &str, id: i64, goal: bool) -> Result<Option<String>> {
    if sid.is_empty() {
        return Ok(None);
    }
    let prompts = prompts(app, sid)?;
    Ok(word_in(&prompts, id, goal).map(|i| prompts[i].text.clone()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(texts: &[&str]) -> Vec<Prompt> {
        texts.iter().map(|t| Prompt::new(t)).collect()
    }

    #[test]
    fn a_named_stop_is_the_word() {
        for yes in [
            "stop T8",
            "Stop T8.",
            "please stop T8",
            "can you stop T8",
            "kill T8",
            "cancel T8",
            "tb stop T8",
            "stop task T8",
            "stop T7 and T8",
            "stop both: T7, T8",
            "abort T8, it's going the wrong way",
            "close the terminal of T8",
            "shut down T8",
            "ok stop T8 now",
        ] {
            assert_eq!(word_in(&said(&[yes]), 8, false), Some(0), "{yes}");
        }
    }

    #[test]
    fn a_stop_held_back_or_about_something_else_is_no_word() {
        for no in [
            "don't stop T8",
            "should I stop T8?",
            "how do I stop T8",
            "stop T8 tomorrow",
            "stop T8 once T7 lands",
            "stop T9",
            "stop it",
            "stop",
            "start T8",
            "close T8",
            "T8 stopped on its own",
            "is there a command to stop tasks?",
        ] {
            assert_eq!(word_in(&said(&[no]), 8, false), None, "{no}");
        }
    }

    #[test]
    fn the_latest_word_on_it_decides() {
        assert_eq!(word_in(&said(&["looks good", "stop T8"]), 8, false), Some(1));
        assert_eq!(word_in(&said(&["don't stop T8 after all", "stop T8"]), 8, false), None);
        assert_eq!(word_in(&said(&["[task-board:T8] stop T8"]), 8, false), None);
    }

    #[test]
    fn a_goal_stop_names_the_goal() {
        for yes in ["stop G4", "kill goal G4", "stop the goal G4", "close the terminals of G4"] {
            assert_eq!(word_in(&said(&[yes]), 4, true), Some(0), "{yes}");
        }
        for no in ["stop T4", "don't stop G4", "stop G4?", "stop the goal", "stop G5"] {
            assert_eq!(word_in(&said(&[no]), 4, true), None, "{no}");
        }
    }
}

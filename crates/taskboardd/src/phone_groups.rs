//! How a phone sorts a goal's tasks (docs/PHONE-API.md, "Finding a goal's tasks"): the five groups its
//! filter offers, how many tasks each has, and which tasks the words typed into its find field name.

use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::{board, design, held, home, human, p, waitsfor};

/// What a task is to the owner, in the order that matters to them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Group {
    /// It waits for an answer, for a look at its design, or for a step only the owner can do.
    Needs,
    /// It failed, its terminal closed, or it was stopped.
    Stuck,
    Working,
    /// Planned, queued, set for a time, or held.
    Waiting,
    /// Done, or left undone on the owner's word.
    Done,
}

impl Group {
    pub const ALL: [Group; 5] = [Group::Needs, Group::Stuck, Group::Working, Group::Waiting, Group::Done];

    pub fn name(self) -> &'static str {
        match self {
            Group::Needs => "needs",
            Group::Stuck => "stuck",
            Group::Working => "working",
            Group::Waiting => "waiting",
            Group::Done => "done",
        }
    }

    /// The groups `list` names, with commas between them.
    pub fn read(list: &str) -> Result<Vec<Group>> {
        let one = |name: &str| Group::ALL.into_iter().find(|g| g.name() == name);
        match list.split(',').map(one).collect() {
            Some(groups) => Ok(groups),
            None => err(400, "`group` is one or more of needs, stuck, working, waiting and done, with commas between them."),
        }
    }

    pub fn of(app: &App, t: &Row) -> Result<Group> {
        Ok(match t.s("status") {
            Some("done") if t.b("failed") && !went_on(app, t)? => Group::Stuck,
            Some("done") => Group::Done,
            _ if human::released(t) => Group::Done,
            _ if t.b("lost") || t.b("failed") => Group::Stuck,
            Some("needs") => asking(app, t)?,
            Some("working") => Group::Working,
            Some("queued") if t.i("start_job").is_some() => Group::Working,
            _ if waitsfor::stopped(t) => Group::Stuck,
            _ => Group::Waiting,
        })
    }
}

/// Whether the goal of failed task `t` carried on, or finished, without it.
fn went_on(app: &App, t: &Row) -> Result<bool> {
    let Some(g) = board::find_goal(app, t.i("goal_id"))? else { return Ok(false) };
    if board::accepted_failed(&g).contains(&t.id()) {
        return Ok(true);
    }
    let passed = "SELECT 1 FROM goal_waves WHERE goal_id = ? AND wave = ? AND released_at IS NOT NULL";
    Ok(app.db.q1(passed, p![g.id(), t.i("wave")])?.is_some())
}

/// Where a task that asks for something is: `phone_needs` lists the same ones.
fn asking(app: &App, t: &Row) -> Result<Group> {
    if t.s("needs_reason") == Some("start_failed") {
        return Ok(Group::Stuck);
    }
    if design::waiting(t) || human::is(t) {
        return Ok(Group::Needs);
    }
    // It waits on the network or on Claude, or its answer is on its way: it goes on by itself.
    if !home::agent_waiting(t) || t.s("answered_at").is_some() {
        return Ok(Group::Working);
    }
    Ok(match held::of(app, t)? {
        None => Group::Needs,
        Some(j) if held::waits(&j) => Group::Waiting,
        Some(_) => Group::Working,
    })
}

/// How many of `tasks` each group has. Together they're all of them.
pub fn counts<'a>(app: &App, tasks: impl IntoIterator<Item = &'a Row>) -> Result<Value> {
    let mut n = [0; 5];
    for t in tasks {
        n[Group::of(app, t)? as usize] += 1;
    }
    Ok(Group::ALL.iter().map(|g| (g.name().to_string(), json!(n[*g as usize]))).collect::<serde_json::Map<_, _>>().into())
}

pub(crate) fn plain(text: &str) -> String {
    text.to_lowercase().replace(['’', '\''], "")
}

pub(crate) fn parts(text: &str) -> impl Iterator<Item = &str> {
    text.split(|c: char| !c.is_alphanumeric()).filter(|w| !w.is_empty())
}

/// What the owner typed to find a task by.
pub struct Words(Vec<String>);

impl Words {
    pub fn new(typed: &str) -> Words {
        Words(parts(&plain(typed)).map(str::to_string).collect())
    }

    /// How well `text` fits: 0 when a word of it starts with each word typed, 1 when some are only inside
    /// one, and None when it doesn't have them all.
    pub fn rank(&self, text: &str) -> Option<u8> {
        let text = plain(text);
        let mut has: Vec<String> = parts(&text).map(str::to_string).collect();
        // "Re-check" is found by "recheck" too.
        has.extend(text.split_whitespace().map(|w| parts(w).collect()));
        let one = |w: &String| {
            if has.iter().any(|h| h.starts_with(w.as_str())) {
                return Some(0);
            }
            (w.chars().count() >= 3 && has.iter().any(|h| h.contains(w.as_str()))).then_some(1)
        };
        self.0.iter().map(one).collect::<Option<Vec<u8>>>()?.into_iter().max()
    }
}

/// `tasks` that are in `groups` and that `typed` finds, both when they're given. What fits the words best
/// comes first, then what matters most to the owner; without words they stay in the goal's order.
pub fn find(app: &App, tasks: Vec<Row>, groups: Option<&[Group]>, typed: Option<&str>) -> Result<Vec<Row>> {
    let words = typed.map(Words::new);
    let mut out = vec![];
    for t in tasks {
        let group = Group::of(app, &t)?;
        if groups.is_some_and(|g| !g.contains(&group)) {
            continue;
        }
        match &words {
            None => out.push(((0, None), t)),
            Some(w) => {
                if let Some(rank) = w.rank(&format!("{} {}", t.st("title"), human::task_ref(&t))) {
                    out.push(((rank, Some(group)), t));
                }
            }
        }
    }
    out.sort_by_key(|(at, _)| *at);
    Ok(out.into_iter().map(|(_, t)| t).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn words_find_what_starts_with_them_before_what_only_has_them() {
        let rank = |typed: &str, text: &str| Words::new(typed).rank(text);
        assert_eq!(rank("pay", "Take a payment T15"), Some(0));
        assert_eq!(rank("take pay", "Take a payment T15"), Some(0));
        assert_eq!(rank("ment", "Take a payment T15"), Some(1));
        assert_eq!(rank("en", "Take a payment T15"), None, "two letters inside a word are in most of them");
        assert_eq!(rank("take refund", "Take a payment T15"), None);
        assert_eq!(rank("t15", "Take a payment T15"), Some(0));
    }

    #[test]
    fn marks_in_words_make_no_difference() {
        let rank = |typed: &str, text: &str| Words::new(typed).rank(text);
        assert_eq!(rank("recheck", "Re-check the card’s code"), Some(0));
        assert_eq!(rank("re-check", "Re-check the card’s code"), Some(0));
        assert_eq!(rank("cards", "Re-check the card’s code"), Some(0));
        assert_eq!(rank("CARD'S", "Re-check the card’s code"), Some(0));
        assert_eq!(rank("—", "Re-check the card’s code"), None);
    }

    #[test]
    fn a_list_of_groups_is_read_whole_or_not_at_all() {
        assert_eq!(Group::read("needs,done").unwrap(), [Group::Needs, Group::Done]);
        for bad in ["", "nope", "needs,", "needs,nope", "Needs"] {
            assert_eq!(Group::read(bad).unwrap_err().status, 400, "{bad:?}");
        }
    }
}

//! Brainstorm tasks (`tb task new --kind brainstorm`): a task whose work is thinking a problem through
//! (options, ideas, a direction) where the owner wants a say in the result. It stays a task (T<n>) with
//! kind `brainstorm`. Like research it ends without a PR, with what it came up with attached; unlike
//! research its `tb submit` doesn't finish it: it waits for the owner to approve it or ask for changes,
//! as a design task does ([`crate::design::gate`]). Nothing in its goal waits for it unless the plan says so.

use crate::app::App;
use crate::board;
use crate::util::*;

pub const KIND: &str = "brainstorm";

/// What a brainstorm task's agent is told about finishing.
pub const HOW_IT_ENDS: &str = "It's a brainstorm task: it ends without a PR, once what it came up with is attached \
                               (tb attach <artifact link> --kind results --title \"<what it covers>\") and the owner approves it: \
                               tb submit hands it in and waits for their review; a change request comes back to this terminal.";

pub fn is(t: &Row) -> bool {
    t.s("kind") == Some(KIND)
}

/// The refusal for `tb submit` on a brainstorm task with nothing attached.
pub fn refuse_bare_submit(app: &App, t: &Row) -> Result<()> {
    if !is(t) || !board::attachments(app, Some(t.id()), None)?.is_empty() {
        return Ok(());
    }
    err(
        409,
        format!(
            "{} is a brainstorm task: attach what it came up with before you submit, so it can be reviewed: \
             tb attach <artifact link> --kind results --title \"<what it covers>\"",
            rf("task", t.id())
        ),
    )
}

/// The line `tb submit` logs on a brainstorm task: what it ends with.
pub fn done_text(app: &App, t: &Row) -> Result<Option<String>> {
    if !is(t) {
        return Ok(None);
    }
    Ok(board::attachments(app, Some(t.id()), None)?.last().map(|a| {
        let title = a["title"].as_str().filter(|s| !s.is_empty()).unwrap_or("Brainstorm");
        format!("Brainstorm: {title} {}", a["url"].as_str().unwrap_or("")).trim().to_string()
    }))
}

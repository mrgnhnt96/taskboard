//! Merge waits (`tb wait-for T<n> --merged`) inside a head-merge stack (#1196).
//!
//! A task whose PR head-merged into task X's branch has its work on that branch long before it reaches
//! the main branch. A task that bases on X (stacks on it) or head-merges into X works on that branch,
//! so its merge wait is met the moment the PR merged into it (`met_in_branch`). Waiting for the main
//! branch instead would make a cycle: X's PR holds until the waiter head-merges into it.
//!
//! A merge wait can still close a cycle like that, for example a task that waits for its own head-merge
//! parent to merge. The board says so on the card and puts it on Needs you, naming the cycle (`cycle`,
//! `sweep`), instead of a plain Blocked.

use serde_json::{json, Value};

use crate::app::App;
use crate::board;
use crate::stack;
use crate::util::*;
use crate::waitsfor;

const PREFIX: &str = "stackcycle:";
const RAISED: &str = "stack_cycles_raised";

/// Whether `other`'s merged PR put its work on a branch `t` works on: its head-merge chain went into `t`'s
/// own branch or into the branch of the task `t` stacks on, and no push to a branch on the way dropped it.
pub fn met_in_branch(app: &App, t: &Row, other: &Row) -> Result<bool> {
    if !waitsfor::ready(Some(other)) || !stack::merged(other) {
        return Ok(false);
    }
    let mine = [Some(t.id()), stack::parent_id(t)];
    let mut cur = other.clone();
    for _ in 0..64 {
        if !stack::head(&cur) || crate::stack_drop::dropped(&cur) {
            return Ok(false);
        }
        let Some(x) = stack::parent(app, &cur)? else { return Ok(false) };
        if mine.contains(&Some(x.id())) {
            return Ok(true);
        }
        if !stack::merged(&x) {
            return Ok(false);
        }
        cur = x;
    }
    Ok(false)
}

/// The tasks whose PR holds until `t`'s merges: the task `t` head-merges into while that one is unmerged,
/// and on up while each head-merges too. Nearest first.
fn held_for(app: &App, t: &Row) -> Result<Vec<Row>> {
    let mut out: Vec<Row> = vec![];
    let mut cur = t.clone();
    for _ in 0..64 {
        if !stack::head(&cur) || stack::merged(&cur) {
            break;
        }
        let Some(p) = stack::parent(app, &cur)? else { break };
        if stack::merged(&p) || p.id() == t.id() || out.iter().any(|o| o.id() == p.id()) {
            break;
        }
        out.push(p.clone());
        cur = p;
    }
    Ok(out)
}

/// The unmerged PRs `other`'s work has to go through to reach the main branch: its own while open, then
/// each task up its stack that it merges into or bases on, until one is on the main branch.
fn path_to_main(app: &App, other: &Row) -> Result<Vec<i64>> {
    let mut out = vec![];
    let mut cur = other.clone();
    for _ in 0..64 {
        let merged = stack::merged(&cur);
        if merged && !stack::head(&cur) {
            break;
        }
        if !merged {
            out.push(cur.id());
        }
        let Some(p) = stack::parent(app, &cur)? else { break };
        if out.contains(&p.id()) || p.id() == other.id() {
            break;
        }
        cur = p;
    }
    Ok(out)
}

/// The cycle `t`'s merge wait on `other` closes, said in words ("T3 waits for T2 to reach the main branch
/// through T1, and T1's PR waits for T3 to head-merge into it"). None when the wait isn't a merge wait, is
/// met, or can be met without `t`.
pub fn cycle(app: &App, t: &Row, other: &Row) -> Result<Option<String>> {
    if !waitsfor::merged_ids(t).contains(&other.id()) || waitsfor::merged_for(app, t, Some(other))? {
        return Ok(None);
    }
    let held = held_for(app, t)?;
    if held.is_empty() {
        return Ok(None);
    }
    let path = path_to_main(app, other)?;
    let Some((i, x)) = held.iter().enumerate().find(|(_, h)| path.contains(&h.id())) else { return Ok(None) };
    let (me, it, via) = (rf("task", t.id()), rf("task", other.id()), rf("task", x.id()));
    let waits = if x.id() == other.id() {
        format!("{me} waits for {it}'s PR to merge")
    } else {
        format!("{me} waits for {it} to reach the main branch through {via}")
    };
    let holds = if i == 0 {
        format!("{via}'s PR waits for {me} to head-merge into it")
    } else {
        format!("{via}'s PR waits for its stack, which {me} head-merges into")
    };
    Ok(Some(format!("{waits}, and {holds}")))
}

/// What a card says for `t` held in such a cycle: the cycle and the two ways out.
pub fn blocker_line(app: &App, t: &Row, other: &Row) -> Result<Option<String>> {
    let Some(c) = cycle(app, t, other)? else { return Ok(None) };
    Ok(Some(format!("Stuck in a cycle: {c}. {}", ways_out(app, t, other))))
}

fn ways_out(app: &App, t: &Row, other: &Row) -> String {
    let (tb, me, it) = (board::tb_cmd(app), rf("task", t.id()), rf("task", other.id()));
    if stack::parent_id(t) == Some(other.id()) {
        return format!("Drop the wait ({tb} wait-for --drop {it} --task {me}); {me} still starts once {it} is done, as it stacks on it");
    }
    format!(
        "Drop the wait ({tb} wait-for --drop {it} --task {me}); if {me} only needs {it} done, not merged, wait again without --merged ({tb} wait-for {it} --task {me})"
    )
}

fn key(t: &Row) -> String {
    format!("{PREFIX}{}", rf("task", t.id()))
}

/// Whether an alert is one of these: it stays up until `sweep` sees its cycle broken.
pub fn is_key(key: &str) -> bool {
    key.starts_with(PREFIX)
}

/// Queued tasks whose merge wait cycles with a head-merge stack, each with the first such cycle.
fn stuck(app: &App) -> Result<Vec<(Row, Row, String)>> {
    let queued = app.db.q(
        "SELECT t.* FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id WHERE t.status = 'queued' AND t.pr_after IS NOT NULL \
         AND t.stack_merge = 'head' AND COALESCE(g.paused, 0) = 0 AND COALESCE(g.deprioritized, 0) = 0 AND COALESCE(g.archived, 0) = 0 ORDER BY t.id",
        crate::p![],
    )?;
    let mut out = vec![];
    for t in queued {
        for n in waitsfor::merged_ids(&t) {
            let Some(o) = board::find_task(app, Some(n))? else { continue };
            if let Some(c) = cycle(app, &t, &o)? {
                out.push((t.clone(), o, c));
                break;
            }
        }
    }
    Ok(out)
}

/// Puts each merge wait that cycles with a head-merge stack on Needs you, once per spell, and takes down
/// the ones that are broken. The number raised.
pub fn sweep(app: &App) -> Result<i64> {
    let before: Vec<String> = jloads_arr(crate::reqcache::setting(app, RAISED).ok().flatten().as_deref())
        .iter()
        .filter_map(|v| v.as_str().map(|s| s.to_string()))
        .collect();
    let up = crate::dispatch::alerts(app);
    let (mut now, mut sent) = (vec![], 0);
    for (t, o, c) in stuck(app)? {
        let k = key(&t);
        if !before.contains(&k) && !up.iter().any(|a| a["key"] == k) {
            let detail = format!("These wait on each other, so neither moves: {c}.");
            let text = format!("{}: {}. {detail} {}.", rf("task", t.id()), t.st("title"), ways_out(app, &t, &o));
            board::log_event(app, t.id(), board::BOARD, "note", &format!("Stuck in a cycle with its stack: {c}"))?;
            let fields = json!({"title": t.st("title"), "detail": detail});
            crate::dispatch::add_alert_keyed_with(app, &text, Some(t.id()), t.i("goal_id"), &k, fields)?;
            sent += 1;
        }
        now.push(k);
    }
    for a in &up {
        if let Some(k) = a["key"].as_str().filter(|k| is_key(k) && !now.iter().any(|n| n == k)) {
            crate::dispatch::clear_alert_key(app, k)?;
        }
    }
    if now != before {
        crate::reqcache::forget_setting(RAISED);
        app.db.set_setting(RAISED, if now.is_empty() { None } else { Some(jdumps(&Value::from(now))) }.as_deref())?;
    }
    Ok(sent)
}

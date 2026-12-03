//! `tb pr merge --owner-approved "<reason>"` from a terminal with no word from the owner to merge that PR
//! (#1238): the board asks the owner in a notification, and Merge merges it on their override.
//!
//! The owner's own `!` run of the command can't be told from an agent's from inside it (#913): Claude Code
//! writes the `!` input to the transcript only after the command ends, Midna doesn't record it as a prompt,
//! and its shell looks like one an agent's Monitor starts. So the run, theirs or an agent's, asks, and
//! only the owner's tap counts.

use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;

/// What a merge ask goes by among the alert waiters and the notification inbox: `merge:3`.
pub const KEY_PREFIX: &str = "merge:";

/// The merges terminals asked for that the owner hasn't answered: `{n, task, pr, title, reason, session_id,
/// notified_at}`.
pub fn asks(app: &App) -> Vec<Value> {
    jloads_arr(app.db.get_setting("merge_asks").ok().flatten().as_deref())
}

fn keep_asks(app: &App, rows: &[Value]) -> Result<()> {
    for gone in asks(app).iter().filter(|a| !rows.iter().any(|r| r["n"] == a["n"])) {
        crate::dispatch::withdraw_id(app, &notification_id(gone));
    }
    app.db.set_setting("merge_asks", Some(&jdumps(&Value::Array(rows.to_vec()))))
}

/// The waiter and inbox key of ask `a`.
pub fn key(a: &Value) -> String {
    format!("{KEY_PREFIX}{}", a["n"])
}

/// The id of ask `a`'s notification in Midna: `taskboard-merge-3`.
pub fn notification_id(a: &Value) -> String {
    format!("taskboard-merge-{}", a["n"])
}

/// Asks the owner, for terminal `via`, to merge task `id`'s PR #`num` (titled `title`) on their override
/// `reason`. A new ask for the same task replaces the old. Refused when the board can't notify them.
pub fn ask(app: &App, via: &str, id: i64, num: i64, title: &str, reason: &str) -> Result<Value> {
    let owner = &app.cfg.owner;
    if !(app.cfg.notify && app.cfg.runner) {
        return err(
            403,
            format!("--owner-approved is {owner}'s override, they haven't told you to merge this PR in this terminal, and the board's notifications are off, so it couldn't ask them. Ask them."),
        );
    }
    let mut rows = asks(app);
    let n = rows.iter().filter_map(|a| a["n"].as_i64()).max().unwrap_or(0) + 1;
    rows.retain(|a| a["task"].as_i64() != Some(id));
    let a = json!({"n": n, "task": id, "pr": num, "title": title, "reason": reason, "session_id": via, "notified_at": now_iso()});
    rows.push(a.clone());
    keep_asks(app, &rows)?;
    notify(app, &a);
    let task = rf("task", id);
    Ok(json!({
        "asked": true,
        "task": task,
        "line": format!("Asked {owner} in a notification: {task}'s PR #{num} merges on their override when they tap Merge. It isn't merged yet; don't run this again or ask them."),
    }))
}

fn notify(app: &App, a: &Value) {
    let who = crate::board::session_name(app, a["session_id"].as_str(), None);
    let params = json!({
        "title": format!("Merge PR #{} on your override?", a["pr"]),
        "body": format!("{}\n{}\nAsked in {who}", a["title"].as_str().unwrap_or(""), a["reason"].as_str().unwrap_or("")),
        "category": crate::midna::NOTIFY_ASK_KIND, "sound": true, "id": notification_id(a), "actions": ["Merge", "Not now"],
    });
    let (midna, inbox, waiters) = {
        let sh = app.shared.lock();
        (app.cfg.midna.clone(), sh.notify_inbox.clone(), sh.alert_waiters.clone())
    };
    let (k, nid, sent_at) = (key(a), notification_id(a), a["notified_at"].as_str().unwrap_or("").to_string());
    std::thread::spawn(move || {
        if crate::midna::notify_send(&midna, &params).is_err() {
            return;
        }
        if let Some(w) = crate::dispatch::Waiter::start(waiters, &k, &sent_at, &nid) {
            w.listen(&midna, &inbox);
        }
    });
}

/// Acts on the owner's answers to merge asks, outside a transaction (a merge goes through the PR's host):
/// Merge merges the PR, Not now or a dismissal drops the ask, a click leaves it. Only an ask the board
/// keeps, and its latest notification, counts.
pub fn answers(app: &App) -> Result<()> {
    let inbox = app.shared.lock().notify_inbox.clone();
    let got: Vec<(String, Value)> = {
        let mut i = inbox.lock();
        let (got, rest) = std::mem::take(&mut *i).into_iter().partition(|(id, _)| id.starts_with(KEY_PREFIX));
        *i = rest;
        got
    };
    for (k, r) in got {
        answer(app, &k, &r)?;
    }
    Ok(())
}

pub fn answer(app: &App, k: &str, response: &Value) -> Result<()> {
    let r = response.get("response").filter(|r| r.is_object()).unwrap_or(response);
    let rows = asks(app);
    let Some(a) = rows.iter().find(|a| key(a) == k).cloned() else { return Ok(()) };
    if response.get("sent_at").and_then(|x| x.as_str()).is_some_and(|at| a["notified_at"].as_str() != Some(at)) {
        return Ok(());
    }
    let merge = match (r["kind"].as_str(), r["action"].as_str()) {
        (Some("action"), Some("Merge")) => true,
        (Some("action"), Some("Not now")) | (Some("dismissed"), _) => false,
        _ => return Ok(()),
    };
    keep_asks(app, &rows.iter().filter(|x| key(x) != k).cloned().collect::<Vec<_>>())?;
    if !merge {
        return Ok(());
    }
    let id = a["task"].as_i64().unwrap_or(0);
    let body = json!({"owner_approved": a["reason"], "who": format!("{} from a notification", app.cfg.owner)});
    if let Err(e) = crate::prcmds::merge(app, id, &body) {
        crate::dispatch::notify(app, &format!("PR #{} didn't merge: {}", a["pr"], e.message), "");
    }
    Ok(())
}

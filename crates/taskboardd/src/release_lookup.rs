//! Lookups both ways on a project's releases, and the work around the owner's own on a release line:
//!
//! - which builds have a task (`T123`) or a ticket key (`KEY-123`): each line's furthest build, besides
//!   the task's release in the project's own line (`GET /releases/which`);
//! - what's in a build, found by its name ("1.88 build 3", "2026-12-07 (run 2026341001)"; `GET /releases/build`), as
//!   `GET /releases/:ref` shows it, with the bits its tasks sit behind;
//! - other people's changes to files the line's tasks changed recently, and the first build of the line
//!   that has each (`GET /releases/lines/:name/related`). Every task on the board is the owner's, so the
//!   line's tasks are "my work" (`GET /releases/lines/:name/tasks`, `release_stages.rs`); someone else's
//!   change is a commit on the default branch whose author isn't the owner (`picker::selves`).

use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde_json::{json, Value};

use crate::app::App;
use crate::release_lines::{self as lines, CHANNELS, NIGHTLY};
use crate::release_tags::{default_ref, git, has_origin, pr_number, PR_RE};
use crate::util::*;
use crate::{board, p};

/// How far back `related` looks by default, and at most.
const DAYS: i64 = 14;
const DAYS_MAX: i64 = 90;
/// How many changes one `related` page holds at most.
const PAGE_MAX: i64 = 200;
/// The files of one change `related` names at most.
const FILES_MAX: usize = 20;

/// The bits a task sits behind, by name.
fn bit_names(app: &App, task: i64) -> Result<Vec<String>> {
    Ok(crate::bits::of_task(app, task)?.iter().map(|b| b.st("name")).collect())
}

/// `GET /releases/which?q=T123|KEY-123`: the task, or every task with that ticket key, each with its
/// stage on every line that takes it and its release in the project's own line.
pub fn which(app: &App, q: &str) -> Result<Value> {
    let q = q.trim();
    if q.is_empty() {
        return err(400, "Say a task (T123) or a ticket key (KEY-123).");
    }
    let rows = match parse_ref_str(q, "task") {
        Ok(Some(id)) => vec![board::get_task(app, id)?],
        _ => {
            let key = q.to_uppercase();
            if !lines::is_key(&key) {
                return err(400, format!("{q} is neither a task (T123) nor a ticket key (KEY-123)."));
            }
            let rows = app.db.q("SELECT * FROM tasks WHERE jira_key = ? COLLATE NOCASE AND COALESCE(lost, 0) = 0 ORDER BY id", p![key])?;
            if rows.is_empty() {
                return err(404, format!("No task has the ticket key {key}."));
            }
            rows
        }
    };
    let tasks = rows
        .iter()
        .map(|t| {
            let release = match t.i("release_id") {
                Some(r) => app.db.q1("SELECT id, name FROM releases WHERE id = ?", p![r])?.map(|r| json!({"ref": rf("release", r.id()), "name": r.v("name")})),
                None => None,
            };
            Ok(json!({
                "task": rf("task", t.id()), "title": t.v("title"), "project": t.v("project"), "status": t.v("status"),
                "jira_key": t.v("jira_key"), "pr_url": t.v("pr_url"), "pr_num": t.v("pr_num"), "finished_at": t.v("finished_at"),
                "bits": bit_names(app, t.id())?, "release": release, "stages": crate::release_stages::task_stages(app, t)?,
            }))
        })
        .collect::<Result<Vec<_>>>()?;
    Ok(json!({"q": q, "tasks": tasks}))
}

/// The project's release called `name` (any case; "nightly 2026-12-07 (run 2026341001)" finds
/// 2026-12-07 (run 2026341001)), or a nightly's other name (the CI's build number, or the name the board
/// gave it before nightlies were named by their run), of `line` and on `channel` when given. 404 for none;
/// 409 when several lines have one by that name.
pub fn by_name(app: &App, project: &str, name: &str, line: Option<&str>, channel: Option<&str>) -> Result<Row> {
    let name = name.split_whitespace().collect::<Vec<_>>().join(" ");
    if name.is_empty() {
        return err(400, "Say the build's name (1.88 build 3, 2026-12-07 (run 2026341001)).");
    }
    let mut sql = "SELECT * FROM releases WHERE project = ? AND (name = ? COLLATE NOCASE OR alias = ? COLLATE NOCASE)".to_string();
    let mut args = p![project, name, name];
    if let Some(l) = line.map(str::trim).filter(|l| !l.is_empty()) {
        if l.eq_ignore_ascii_case("none") {
            sql.push_str(" AND line_id IS NULL");
        } else {
            sql.push_str(" AND line_id = ?");
            args.push(json!(lines::find(app, project, l)?.id()));
        }
    }
    if let Some(c) = channel.map(str::trim).filter(|c| !c.is_empty()) {
        let c = lines::clean_channel(c)?;
        sql.push_str(if c == lines::OFFICIAL { " AND COALESCE(channel, 'official') = ?" } else { " AND channel = ?" });
        args.push(json!(c));
    }
    sql.push_str(" ORDER BY (failed_at IS NOT NULL), id DESC");
    let mut rows = app.db.q(&sql, args.clone())?;
    if rows.is_empty() {
        if let Some(rest) = name.strip_prefix("nightly ").or_else(|| name.strip_prefix("Nightly ")) {
            return by_name(app, project, rest, line, channel);
        }
        return err(404, format!("{project} has no build called {name}. See its releases with: tb releases"));
    }
    // A failed release of the project's own line gives up its name to the next cut.
    if rows.iter().any(|r| r.s("failed_at").is_none()) {
        rows.retain(|r| r.s("failed_at").is_none());
    }
    let lines_of: HashSet<Option<i64>> = rows.iter().map(|r| r.i("line_id")).collect();
    if lines_of.len() > 1 || (rows.len() > 1 && rows.iter().map(|r| r.s("channel")).collect::<HashSet<_>>().len() > 1) {
        let which: Vec<String> = rows
            .iter()
            .map(|r| {
                let line = r.i("line_id").and_then(|l| lines::line_name(app, l).ok().flatten()).unwrap_or_else(|| "the project's own line".into());
                format!("{} ({line}, {})", rf("release", r.id()), lines::channel_label(r.s("channel").unwrap_or(lines::OFFICIAL)))
            })
            .collect();
        return err(409, format!("More than one build is called {name}: {}. Say which line (--line) or channel (--channel).", which.join(", ")));
    }
    Ok(rows.remove(0))
}

/// What `GET /releases/:ref` adds for bits and a line release: each task's `bits`, the build's `bits_on`
/// (every bit its tasks sit behind), and a line release's `tags` (the tags it came from) with each task's
/// `how` (`commit` or `key`) and its furthest `stage` on the line.
pub fn enrich(app: &App, rel: &Row, v: &mut Value) -> Result<()> {
    let mut on: Vec<String> = vec![];
    let line = rel.i("line_id");
    let how: HashMap<i64, String> = match line {
        Some(_) => app.db.q("SELECT task_id, how FROM release_tasks WHERE release_id = ?", p![rel.id()])?.iter().map(|r| (r.i("task_id").unwrap_or(0), r.st("how"))).collect(),
        None => HashMap::new(),
    };
    for g in v["groups"].as_array_mut().into_iter().flatten() {
        for t in g["tasks"].as_array_mut().into_iter().flatten() {
            let Some(id) = t["id"].as_i64() else { continue };
            let bits = bit_names(app, id)?;
            for b in &bits {
                if !on.contains(b) {
                    on.push(b.clone());
                }
            }
            t["bits"] = json!(bits);
            if let Some(l) = line {
                t["how"] = json!(how.get(&id));
                let channels: Vec<String> = app
                    .db
                    .q("SELECT channel FROM release_tasks WHERE task_id = ? AND line_id = ?", p![id, l])?
                    .iter()
                    .map(|r| r.st("channel"))
                    .collect();
                t["stage"] = json!(lines::furthest(channels.iter().map(String::as_str)));
            }
        }
    }
    on.sort();
    v["bits_on"] = json!(on);
    if line.is_some() {
        let tags: Vec<Value> = app
            .db
            .q("SELECT tag, sha, made_at FROM line_tags WHERE release_id = ? ORDER BY COALESCE(made_at, ''), id", p![rel.id()])?
            .iter()
            .map(|t| json!({"tag": t.v("tag"), "sha": t.v("sha"), "made_at": t.v("made_at")}))
            .collect();
        v["tags"] = json!(tags);
        if let Some(run) = app.db.q1("SELECT sha FROM line_runs WHERE release_id = ?", p![rel.id()])? {
            v["sha"] = run.v("sha");
        }
    }
    Ok(())
}

/// One commit on the default branch's first-parent history: a merged PR, a squashed one or a direct commit.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct Change {
    pub sha: String,
    pub title: String,
    pub pr: Option<i64>,
    pub email: String,
    pub author: String,
    pub at: String,
    pub files: Vec<String>,
    /// A merge commit's second parent: the PR's own head, whose author wrote it.
    pub merged_from: Option<String>,
    /// The whole message, for a ticket key.
    pub message: String,
}

/// Parses `git log --first-parent -m --name-only --format=%x1e%H%x1f%P%x1f%ae%x1f%an%x1f%aI%x1f%B%x1f`.
pub(crate) fn parse_changes(log: &str) -> Vec<Change> {
    log.split('\x1e')
        .filter_map(|c| {
            let p: Vec<&str> = c.splitn(7, '\x1f').collect();
            if p.len() < 7 {
                return None;
            }
            let body = p[5].trim();
            let subject = body.lines().next().unwrap_or("").trim();
            let pr = PR_RE.captures(subject).and_then(|m| m.get(1).or(m.get(2))).and_then(|m| m.as_str().parse().ok());
            let parents: Vec<&str> = p[1].split_whitespace().collect();
            // A merge commit's subject is "Merge pull request #N from …"; its title is the next line.
            let title = match parents.len() > 1 && subject.to_lowercase().starts_with("merge ") {
                true => body.lines().skip(1).map(str::trim).find(|l| !l.is_empty()).unwrap_or(subject),
                false => subject,
            };
            let files = p[6].lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
            Some(Change {
                sha: p[0].trim().to_string(),
                title: title.to_string(),
                pr,
                email: p[2].trim().to_lowercase(),
                author: p[3].trim().to_string(),
                at: p[4].trim().to_string(),
                files,
                merged_from: parents.get(1).map(|s| s.to_string()),
                message: body.to_string(),
            })
        })
        .filter(|c| !c.sha.is_empty())
        .collect()
}

/// Whether the author is the owner: one of their emails, or GitHub's no-reply email for one of their logins.
fn is_me(me: &[String], email: &str) -> bool {
    let email = email.to_lowercase();
    if me.contains(&email) {
        return true;
    }
    let login = email.strip_suffix("@users.noreply.github.com").map(|l| l.rsplit('+').next().unwrap_or(l));
    login.is_some_and(|l| me.iter().any(|m| m == l))
}

/// The first release of the line on each channel that has the commit: its tags that contain it, and the
/// first nightly run whose commit does.
fn first_builds(app: &App, repo: &str, l: &Row, sha: &str, runs: &[Row]) -> Result<Vec<(String, i64, String, Option<String>)>> {
    let mut out: Vec<(String, i64, String, Option<String>)> = vec![];
    let pattern = l.st("tags");
    let tags = git(repo, &["tag", "--contains", sha, "--list", &pattern], 15.0).unwrap_or_default();
    let names: Vec<&str> = tags.lines().map(str::trim).filter(|t| !t.is_empty()).collect();
    if !names.is_empty() {
        let rows = app.db.q(
            "SELECT lt.tag, r.id, r.name, r.channel, r.made_at FROM line_tags lt JOIN releases r ON r.id = lt.release_id WHERE lt.line_id = ? ORDER BY COALESCE(r.made_at, ''), r.id",
            p![l.id()],
        )?;
        for r in rows.iter().filter(|r| names.contains(&r.s("tag").unwrap_or(""))) {
            let c = r.st("channel");
            if !out.iter().any(|h| h.0 == c) {
                out.push((c, r.i("id").unwrap_or(0), r.st("name"), r.s("made_at").map(str::to_string)));
            }
        }
    }
    // Nightly runs build the default branch, so once one has the commit every later one does.
    let has = |run: &Row| git(repo, &["merge-base", "--is-ancestor", sha, &run.st("sha")], 10.0).is_some();
    let (mut lo, mut hi) = (0usize, runs.len());
    while lo < hi {
        let mid = (lo + hi) / 2;
        if has(&runs[mid]) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    if let Some(r) = runs.get(lo).filter(|r| has(r)) {
        out.push((NIGHTLY.to_string(), r.i("release_id").unwrap_or(0), r.st("name"), r.s("made_at").map(str::to_string)));
    }
    Ok(out)
}

/// The changes on the default branch that landed the task's work, and the files its work changed: the
/// commit that merged or squashed its PR (by number) or that it landed in; else its PR's commits as they
/// landed rebased or fast-forwarded (the same author date and subject as a commit of its PR's head), with
/// every file the PR changed; else the owner's commits that name its ticket key.
fn landings<'a>(repo: &str, head: &str, t: &Row, changes: &'a [Change], origin: Option<&str>, me: &[String]) -> (Vec<&'a Change>, Vec<String>) {
    let pr = pr_number(t).filter(|_| match (origin, t.s("pr_url").and_then(crate::release_tags::repo_slug)) {
        (Some(o), Some(r)) => o == r,
        _ => true,
    });
    let landed = t.s("landed").map(str::trim).filter(|s| s.len() >= 7);
    let own: Vec<&Change> = changes.iter().filter(|c| pr.is_some_and(|n| c.pr == Some(n)) || landed.is_some_and(|s| c.sha.starts_with(s))).collect();
    let files_of = |own: &[&Change]| own.iter().flat_map(|c| c.files.iter().cloned()).collect::<Vec<_>>();
    if !own.is_empty() {
        let files = files_of(&own);
        return (own, files);
    }
    if let Some((own, mut files)) = pr_commits(repo, head, t, changes, me) {
        files.extend(files_of(&own));
        return (own, files);
    }
    let key = t.s("jira_key").map(|k| k.trim().to_uppercase()).filter(|k| !k.is_empty());
    let own: Vec<&Change> = match key {
        Some(k) => changes.iter().filter(|c| c.merged_from.is_none() && is_me(me, &c.email) && names_key(&c.message, &k)).collect(),
        None => vec![],
    };
    let files = files_of(&own);
    (own, files)
}

/// The task's PR commits on the default branch `head`, found from the PR's head commit when the repo
/// has it: rebased copies (or the commits themselves, fast-forwarded) by author date and subject, with
/// the files the PR changed. None when the repo doesn't have the PR's head, or it shows nothing.
fn pr_commits<'a>(repo: &str, head: &str, t: &Row, changes: &'a [Change], me: &[String]) -> Option<(Vec<&'a Change>, Vec<String>)> {
    let rec = crate::prflow::flow(t).get("rec").cloned().unwrap_or(Value::Null);
    let known = |r: &str| git(repo, &["rev-parse", "--verify", "--quiet", &format!("{r}^{{commit}}")], 5.0).filter(|s| !s.is_empty());
    let branch = rec["branch"].as_str().filter(|b| !b.is_empty());
    let tip = rec["head"]
        .as_str()
        .filter(|h| h.len() >= 7)
        .and_then(known)
        .or_else(|| branch.and_then(|b| known(&format!("refs/heads/{b}")).or_else(|| known(&format!("refs/remotes/origin/{b}")))))?;
    let fmt = "--format=%aI%x1f%s";
    let rebased = git(repo, &["merge-base", "--is-ancestor", &tip, head], 10.0).is_none();
    let (stamps, files) = if rebased {
        let fork = git(repo, &["merge-base", head, &tip], 10.0)?;
        let range = format!("{fork}..{tip}");
        let files = git(repo, &["diff", "--name-only", &fork, &tip], 30.0).unwrap_or_default();
        (git(repo, &["log", "--no-merges", fmt, &range], 30.0)?, files.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect())
    } else {
        // Fast-forwarded: its own commits are on the branch; the owner's since the task began.
        let since = t.s("started_at").or(t.s("created_at")).map(|s| format!("--since={s}")).unwrap_or_else(|| "--max-count=50".into());
        (git(repo, &["log", "--no-merges", "--first-parent", fmt, &since, &tip], 30.0)?, vec![])
    };
    // `%s` joins a wrapped subject into one line; a change's title is its message's first line.
    let stamps: Vec<(&str, &str)> = stamps.lines().filter_map(|l| l.split_once('\x1f')).map(|(a, s)| (a.trim(), s.trim())).collect();
    let own: Vec<&Change> = changes
        .iter()
        .filter(|c| c.merged_from.is_none() && (rebased || is_me(me, &c.email)) && stamps.iter().any(|(a, s)| *a == c.at && !c.title.is_empty() && s.starts_with(c.title.as_str())))
        .collect();
    // A merged PR's head that isn't on the branch still says which files its work changed.
    (!own.is_empty() || !files.is_empty()).then_some((own, files))
}

/// Whether the message names the ticket key (upper case) as a whole word.
fn names_key(message: &str, key: &str) -> bool {
    let up = message.to_uppercase();
    up.match_indices(key).any(|(i, _)| {
        let before = up[..i].chars().next_back();
        let after = up[i + key.len()..].chars().next();
        !before.is_some_and(|c| c.is_ascii_alphanumeric()) && !after.is_some_and(|c| c.is_ascii_alphanumeric())
    })
}

/// `GET /releases/lines/:name/related`: other people's changes on the default branch in the last `days`
/// (14 by default, 90 at most) to files the line's tasks merged in that time changed, newest first, each
/// with the files it shares, the tasks that changed them, and the first build of the line on each
/// channel that has it. `limit` (1–200, 50 by default) and `before` (a change's sha) page.
pub fn related(app: &App, project: &str, name: &str, query: &crate::api::Query) -> Result<Value> {
    let l = lines::find(app, project, name)?;
    let days = query.get("days").and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(DAYS).clamp(1, DAYS_MAX);
    let limit = query.get("limit").and_then(|s| s.trim().parse::<i64>().ok()).unwrap_or(50).clamp(1, PAGE_MAX) as usize;
    let before = query.get("before").map(|s| s.trim().to_lowercase()).filter(|s| s.len() >= 7);
    let since = iso(now_ts() - days as f64 * 86_400.0);
    let mut v = json!({"project": project, "line": l.v("name"), "days": days, "since": since, "tasks": 0, "files": 0, "changes": [], "more": false});
    let Some(repo) = crate::projects::project_path(app, Some(project))?.filter(|p| Path::new(p).is_dir()) else { return Ok(v) };
    let Some(head) = default_ref(&repo, has_origin(&repo)) else { return Ok(v) };

    let takes = jloads_arr(l.s("takes"));
    let tasks: Vec<Row> = app
        .db
        .q(
            &format!(
                "SELECT t.*, {} AS line_product FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id
                  WHERE t.project = ? AND COALESCE(t.lost, 0) = 0 AND (t.pr_phase = 'merged' OR COALESCE(t.landed, '') != '')
                    AND COALESCE(t.finished_at, t.updated_at, '') >= ?",
                lines::TASK_PRODUCT
            ),
            p![project, since],
        )?
        .into_iter()
        .filter(|t| lines::takes_task(&takes, t.s("line_product"), t.s("area")))
        .collect();
    v["tasks"] = json!(tasks.len());
    if tasks.is_empty() {
        return Ok(v);
    }
    let fmt = "--format=%x1e%H%x1f%P%x1f%ae%x1f%an%x1f%aI%x1f%B%x1f";
    let since_arg = format!("--since={since}");
    let log = git(&repo, &["log", "--first-parent", "-m", "--name-only", fmt, &since_arg, &head], 60.0).unwrap_or_default();
    let mut changes = parse_changes(&log);

    // A merge's author merged it; the PR's own head says who wrote it.
    let heads: Vec<String> = changes.iter().filter_map(|c| c.merged_from.clone()).collect();
    if !heads.is_empty() {
        let mut args = vec!["log", "--no-walk", "--format=%H%x1f%ae%x1f%an"];
        args.extend(heads.iter().map(String::as_str));
        let who: HashMap<String, (String, String)> = git(&repo, &args, 30.0)
            .unwrap_or_default()
            .lines()
            .filter_map(|l| {
                let p: Vec<&str> = l.split('\x1f').collect();
                Some((p.first()?.trim().to_string(), (p.get(1)?.trim().to_lowercase(), p.get(2)?.trim().to_string())))
            })
            .collect();
        for c in changes.iter_mut() {
            if let Some((e, n)) = c.merged_from.as_ref().and_then(|h| who.get(h)) {
                (c.email, c.author) = (e.clone(), n.clone());
            }
        }
    }

    // The line's tasks' own changes, and the files each changed.
    let origin = git(&repo, &["remote", "get-url", "origin"], 5.0).and_then(|u| crate::release_tags::repo_slug(&u));
    let me = crate::picker::selves(app, Some(&repo), &Value::Null);
    let mut mine: HashMap<String, Vec<i64>> = HashMap::new();
    let mut theirs_skip: HashSet<String> = HashSet::new();
    for t in &tasks {
        let (own, files) = landings(&repo, &head, t, &changes, origin.as_deref(), &me);
        for c in own {
            theirs_skip.insert(c.sha.clone());
        }
        for f in files {
            let ts = mine.entry(f).or_default();
            if !ts.contains(&t.id()) {
                ts.push(t.id());
            }
        }
    }
    v["files"] = json!(mine.len());
    let others: Vec<&Change> = changes
        .iter()
        .filter(|c| !theirs_skip.contains(&c.sha) && !is_me(&me, &c.email) && c.files.iter().any(|f| mine.contains_key(f)))
        .collect();
    let start = match &before {
        Some(b) => others.iter().position(|c| c.sha.starts_with(b.as_str())).map_or(others.len(), |i| i + 1),
        None => 0,
    };
    let page: Vec<&&Change> = others.iter().skip(start).take(limit).collect();
    v["more"] = json!(others.len() > start + page.len());

    let runs = app.db.q("SELECT * FROM line_runs WHERE line_id = ? AND release_id IS NOT NULL ORDER BY made_at, id", p![l.id()])?;
    let mut out = vec![];
    for c in page {
        let shared: Vec<&String> = c.files.iter().filter(|f| mine.contains_key(*f)).collect();
        let mut by: Vec<i64> = shared.iter().flat_map(|f| mine[*f].iter().copied()).collect();
        by.sort();
        by.dedup();
        let held = first_builds(app, &repo, &l, &c.sha, &runs)?;
        let furthest = lines::furthest(held.iter().map(|h| h.0.as_str()));
        let reached: serde_json::Map<String, Value> = CHANNELS
            .iter()
            .map(|ch| (ch.to_string(), held.iter().find(|h| h.0 == *ch).map_or(Value::Null, |h| json!({"release": rf("release", h.1), "build": h.2, "made_at": h.3}))))
            .collect();
        let top = furthest.and_then(|f| held.iter().find(|h| h.0 == f));
        out.push(json!({
            "sha": c.sha, "short": c.sha.get(..8).unwrap_or(&c.sha), "title": c.title, "pr": c.pr, "author": c.author, "email": c.email, "at": c.at,
            "files": shared.iter().take(FILES_MAX).collect::<Vec<_>>(), "more_files": shared.len().saturating_sub(FILES_MAX),
            "tasks": by.iter().map(|t| rf("task", *t)).collect::<Vec<_>>(),
            "stage": furthest, "build": top.map(|h| h.2.clone()), "release": top.map(|h| rf("release", h.1)), "reached": reached,
        }));
    }
    v["changes"] = json!(out);
    Ok(v)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changes_read_their_pr_title_author_and_files() {
        let log = "\x1eaaa\x1fp1 p2\x1fbot@x\x1fMerger\x1f2026-12-02T10:00:00Z\x1fMerge pull request #2291 from o/retry\n\nTune the retry backoff\n\x1f\nlib/sync/queue.dart\nlib/a.dart\n\
                   \x1ebbb\x1fp0\x1fdana@x\x1fDana\x1f2026-12-01T10:00:00Z\x1fCart refactor (#2279)\n\x1f\nlib/cart/badge.dart\n";
        let c = parse_changes(log);
        assert_eq!(c.len(), 2);
        assert_eq!((c[0].title.as_str(), c[0].pr, c[0].merged_from.as_deref()), ("Tune the retry backoff", Some(2291), Some("p2")));
        assert_eq!(c[0].files, vec!["lib/sync/queue.dart", "lib/a.dart"]);
        assert_eq!((c[1].title.as_str(), c[1].pr, c[1].email.as_str(), c[1].merged_from.as_deref()), ("Cart refactor (#2279)", Some(2279), "dana@x", None));
    }

    #[test]
    fn a_ticket_key_counts_only_as_a_whole_word() {
        assert!(names_key("mob-9 Fix the badge", "MOB-9"));
        assert!(names_key("Fix the badge\n\nRefs: [MOB-9]", "MOB-9"));
        assert!(!names_key("MOB-91 Fix the badge", "MOB-9"));
        assert!(!names_key("XMOB-9 Fix the badge", "MOB-9"));
    }

    #[test]
    fn the_owner_is_known_by_email_or_github_login() {
        let me = vec!["me@example.com".to_string(), "mrgn".to_string()];
        assert!(is_me(&me, "Me@Example.com"));
        assert!(is_me(&me, "123+mrgn@users.noreply.github.com"));
        assert!(is_me(&me, "mrgn@users.noreply.github.com"));
        assert!(!is_me(&me, "dana@example.com"));
    }
}

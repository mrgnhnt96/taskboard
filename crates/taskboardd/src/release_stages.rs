//! How far a task's work got on each release line: merged, then a nightly beta build (optional), then
//! early access, then official. The furthest is its stage on the line, with the build's name.
//!
//! A line can name a nightly CI source (`nightly`): a scheduled CI workflow that builds the default
//! branch. The board keeps each passed run's built commit and build name (`line_runs`), from GitHub
//! Actions (`gh run list --workflow <nightly>` on the default branch, every few minutes) or from the work
//! event stream (a passed `build` event whose `pipeline` is the line's nightly). Each run becomes a
//! nightly release named after its build ("20261203.1": the run's own build number when it gives one,
//! else its day and how many of the line's runs came before it that day), holding the merged tasks the
//! line takes whose work its commit has and that no earlier nightly, early access or official release
//! of the line holds: a task keeps its first nightly build until a tag picks it up.

use std::path::Path;

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::release_lines::{self as lines, CHANNELS, NIGHTLY};
use crate::release_tags::{git, repo_slug};
use crate::util::*;
use crate::{board, fields, p};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS line_runs(
  id INTEGER PRIMARY KEY, line_id INT NOT NULL, run TEXT NOT NULL, sha TEXT NOT NULL, name TEXT NOT NULL,
  made_at TEXT, url TEXT, release_id INT, scanned_at TEXT);
CREATE UNIQUE INDEX IF NOT EXISTS line_runs_run ON line_runs(line_id, run);
"#;

/// A line's nightly CI source: the workflow (file or name) or pipeline that builds its nightly.
pub const ADDED: &[(&str, &str, &str)] = &[("release_lines", "nightly", "TEXT")];

const SOURCE_MAX: usize = 100;
/// Runs one look at GitHub lists at most.
const RUNS_MAX: usize = 20;
/// A run whose commit the checkout still lacks is tried again until it's this old.
const MISSING_SECS: f64 = 86_400.0;
/// A task that finished this long before the line's first known run was in a nightly the board never saw.
const BEFORE_FIRST_SECS: f64 = 86_400.0;

/// A CI build number that names the build itself: "20261203.1".
static BUILD_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\d{8}\.\d+$").unwrap());

/// The stage before any build: the task's work is merged.
pub const MERGED: &str = "merged";

/// A nightly run's build name: "20261203.1" for the day's first run.
pub fn nightly_name(day: &str, n: i64) -> String {
    format!("{}.{n}", day.replace('-', ""))
}

/// A body's `nightly`: the workflow or pipeline name. Null, "", none or default: none.
pub fn clean_source(v: &Value) -> Result<Option<String>> {
    let s = match v {
        Value::Null => return Ok(None),
        Value::String(s) => s.trim(),
        _ => return err(400, "nightly is the workflow that builds the nightly (nightly.yml), or none."),
    };
    if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("default") {
        return Ok(None);
    }
    if s.chars().count() > SOURCE_MAX || s.chars().any(char::is_control) {
        return err(400, format!("nightly is a workflow's file or name, {SOURCE_MAX} characters at most."));
    }
    Ok(Some(s.to_string()))
}

/// A nightly run as the CI tells it.
#[derive(Debug, Clone, Default)]
pub struct Run {
    pub id: String,
    pub sha: String,
    pub made_at: Option<String>,
    /// The CI's build number, when it looks like one ("20261203.1").
    pub name: Option<String>,
    pub url: Option<String>,
}

/// Keeps a passed run of the line's nightly, named; false when the line has it already.
pub fn record(app: &App, line: i64, run: &Run) -> Result<bool> {
    if run.id.is_empty() || run.sha.is_empty() {
        return Ok(false);
    }
    if app.db.count("SELECT COUNT(*) FROM line_runs WHERE line_id = ? AND run = ?", p![line, run.id])? > 0 {
        return Ok(false);
    }
    let made_at = run.made_at.as_deref().and_then(parse_iso).map(iso).unwrap_or_else(now_iso);
    let name = match run.name.as_deref().map(str::trim).filter(|n| BUILD_RE.is_match(n)) {
        Some(n) => n.to_string(),
        None => {
            let day = &made_at[..10];
            let before = app.db.count("SELECT COUNT(*) FROM line_runs WHERE line_id = ? AND substr(made_at, 1, 10) = ? AND made_at <= ?", p![line, day, made_at])?;
            nightly_name(day, before + 1)
        }
    };
    app.db.insert(
        "line_runs",
        fields!["line_id" => line, "run" => run.id, "sha" => run.sha.trim(), "name" => name, "made_at" => made_at, "url" => run.url],
    )?;
    Ok(true)
}

/// Lists the line's nightly runs on GitHub, when it has a nightly and the checkout's origin is GitHub.
pub fn poll(app: &App, l: &Row, repo: &str) -> Result<usize> {
    let Some(workflow) = l.s("nightly") else { return Ok(0) };
    let origin = git(repo, &["remote", "get-url", "origin"], 5.0).unwrap_or_default();
    if !origin.contains("github.com") {
        return Ok(0);
    }
    let Some(branch) = crate::default_sync::default_branch(repo) else { return Ok(0) };
    let limit = RUNS_MAX.to_string();
    let args = ["run", "list", "--workflow", workflow, "--branch", &branch, "--status", "success", "--limit", &limit, "--json", "databaseId,headSha,createdAt,url,displayTitle"];
    let Some(runs) = crate::release_run::gh(app, repo, &args) else { return Ok(0) };
    let mut n = 0;
    for r in runs.as_array().into_iter().flatten().rev() {
        let run = Run {
            id: r["databaseId"].as_i64().map(|n| n.to_string()).unwrap_or_default(),
            sha: r["headSha"].as_str().unwrap_or_default().to_string(),
            made_at: r["createdAt"].as_str().map(str::to_string),
            name: r["displayTitle"].as_str().map(str::to_string),
            url: r["url"].as_str().map(str::to_string),
        };
        n += app.db.tx(|| record(app, l.id(), &run))? as usize;
    }
    Ok(n)
}

/// A stream `build` event that passed on a line's nightly: kept as the line's run. The lines it was for.
pub fn stream_build(app: &App, ev: &Value) -> Result<Vec<String>> {
    let pipeline = body_str(ev, "pipeline");
    if body_str(ev, "state") != "passed" || pipeline.trim().is_empty() {
        return Ok(vec![]);
    }
    let rows = app.db.q("SELECT * FROM release_lines WHERE nightly = ? COLLATE NOCASE", p![pipeline.trim()])?;
    let repo = body_str(ev, "repo").to_lowercase();
    let mut out = vec![];
    for l in rows {
        let Some(dir) = crate::projects::project_path(app, Some(&l.st("project")))?.filter(|d| Path::new(d).is_dir()) else { continue };
        let slug = git(&dir, &["remote", "get-url", "origin"], 5.0).and_then(|u| repo_slug(&u));
        if slug.is_some_and(|s| s != repo && s.rsplit('/').next() != Some(repo.as_str())) {
            continue;
        }
        let branch = body_str(ev, "branch");
        if !branch.is_empty() && crate::default_sync::default_branch(&dir).is_some_and(|b| b != branch) {
            continue;
        }
        let url = body_str(ev, "url");
        let id = Some(body_str(ev, "build_id")).filter(|s| !s.is_empty()).or_else(|| last_number(&url)).unwrap_or_else(|| body_str(ev, "id"));
        let run = Run { id, sha: body_str(ev, "head"), made_at: Some(body_str(ev, "at")), name: Some(body_str(ev, "name")), url: Some(url).filter(|u| !u.is_empty()) };
        if app.db.tx(|| record(app, l.id(), &run))? {
            out.push(l.st("name"));
        }
    }
    Ok(out)
}

fn last_number(url: &str) -> Option<String> {
    url.split(['?', '#']).next()?.rsplit('/').find(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())).map(str::to_string)
}

/// Reads the line's runs not read yet, oldest first: each becomes a nightly release holding the tasks
/// its commit has. How many it read.
pub fn scan(app: &App, l: &Row, repo: &str, origin: Option<&str>) -> Result<usize> {
    let todo = app.db.q("SELECT * FROM line_runs WHERE line_id = ? AND scanned_at IS NULL ORDER BY made_at, id", p![l.id()])?;
    let takes = jloads_arr(l.s("takes"));
    let first = app.db.val("SELECT MIN(made_at) FROM line_runs WHERE line_id = ?", p![l.id()])?;
    let since = first.as_str().and_then(parse_iso).map(|t| iso(t - BEFORE_FIRST_SECS)).unwrap_or_default();
    let mut read = 0;
    for r in &todo {
        let sha = r.st("sha");
        if git(repo, &["cat-file", "-e", &format!("{sha}^{{commit}}")], 10.0).is_none() {
            if wall_age_secs(r.s("made_at")).is_some_and(|a| a > MISSING_SECS) {
                app.db.update("line_runs", &json!(r.id()), fields!["scanned_at" => now_iso()])?;
            }
            continue;
        }
        let made_at = r.st("made_at");
        let tasks: Vec<Row> = lines::candidates(app, &l.st("project"), l.id(), NIGHTLY, &made_at, &takes)?
            .into_iter()
            .filter(|t| merged(t) && t.s("finished_at").is_none_or(|f| f >= since.as_str()))
            .collect();
        let tasks = untagged(app, l.id(), &made_at, tasks)?;
        let held = lines::holds(repo, &sha, &tasks, origin);
        app.db.tx(|| put_run(app, l, r, &held))?;
        read += 1;
    }
    Ok(read)
}

/// Of these tasks, those no release of the line made by `made_at` holds on any channel.
fn untagged(app: &App, line: i64, made_at: &str, tasks: Vec<Row>) -> Result<Vec<Row>> {
    let held: std::collections::HashSet<i64> = app
        .db
        .q("SELECT DISTINCT rt.task_id FROM release_tasks rt JOIN releases r ON r.id = rt.release_id WHERE rt.line_id = ? AND COALESCE(r.made_at, '') <= ?", p![line, made_at])?
        .iter()
        .filter_map(|r| r.i("task_id"))
        .collect();
    Ok(tasks.into_iter().filter(|t| !held.contains(&t.id())).collect())
}

/// Makes the run's nightly release and puts in it the tasks it holds that no earlier nightly does.
fn put_run(app: &App, l: &Row, r: &Row, held: &[(i64, &str)]) -> Result<()> {
    let line = l.id();
    let rid = app.db.insert(
        "releases",
        fields!["project" => l.st("project"), "name" => r.st("name"), "line_id" => line, "channel" => NIGHTLY,
                "made_at" => r.v("made_at"), "source" => "ci", "run_url" => r.v("url"), "cut_by" => board::BOARD, "updated_at" => now_iso()],
    )?;
    app.db.update("line_runs", &json!(r.id()), fields!["release_id" => rid, "scanned_at" => now_iso()])?;
    let text = format!("In {} {} ({}) of {}", lines::channel_label(NIGHTLY), r.st("name"), rf("release", rid), l.st("name"));
    for (task, how) in held {
        let had = app.db.count("SELECT COUNT(*) FROM release_tasks WHERE task_id = ? AND line_id = ? AND channel = ?", p![task, line, NIGHTLY])?;
        if had == 0 {
            app.db.insert("release_tasks", fields!["task_id" => task, "line_id" => line, "channel" => NIGHTLY, "release_id" => rid, "how" => how, "at" => now_iso()])?;
            board::log_event(app, *task, board::BOARD, "release", &text)?;
        }
    }
    Ok(())
}

/// The line's releases went (`release_lines::forget`): its runs are read again on the next sweep.
pub fn forget(app: &App, line: i64) -> Result<()> {
    app.db.x("UPDATE line_runs SET release_id = NULL, scanned_at = NULL WHERE line_id = ?", p![line])?;
    Ok(())
}

/// Drops the line's runs and nightly releases: the line went, or its nightly is another workflow now.
pub fn drop_runs(app: &App, line: i64) -> Result<()> {
    app.db.x("DELETE FROM release_tasks WHERE line_id = ? AND channel = ?", p![line, NIGHTLY])?;
    app.db.x("DELETE FROM releases WHERE line_id = ? AND channel = ?", p![line, NIGHTLY])?;
    app.db.x("DELETE FROM line_runs WHERE line_id = ?", p![line])?;
    Ok(())
}

/// A release that holds a task on a line: its channel, id, name and when it was made.
type Held = (String, i64, String, Option<String>);

/// Whether the task's work is merged: its PR merged, or it landed a commit.
fn merged(t: &Row) -> bool {
    t.s("pr_phase") == Some("merged") || t.s("landed").is_some_and(|s| !s.trim().is_empty())
}

/// The task's stage on one line from the releases that hold it (channel, release id, name, made_at):
/// the furthest channel's, else merged, else none.
fn stage(t: &Row, held: &[Held]) -> Value {
    let furthest = lines::furthest(held.iter().map(|h| h.0.as_str()));
    let reached: serde_json::Map<String, Value> = CHANNELS
        .iter()
        .map(|c| {
            let r = held.iter().find(|h| h.0 == *c).map(|h| json!({"release": rf("release", h.1), "build": h.2, "made_at": h.3}));
            (c.to_string(), r.unwrap_or(Value::Null))
        })
        .collect();
    let (stage, build, release) = match furthest.and_then(|c| held.iter().find(|h| h.0 == c)) {
        Some(h) => (json!(h.0), json!(h.2), json!(rf("release", h.1))),
        None if merged(t) => (json!(MERGED), Value::Null, Value::Null),
        None => (Value::Null, Value::Null, Value::Null),
    };
    json!({"stage": stage, "build": build, "release": release, "reached": reached})
}

/// The lines that take the task, each with the task's stage on it.
pub fn task_stages(app: &App, t: &Row) -> Result<Vec<Value>> {
    let project = t.st("project");
    let lines_here = lines::lines_of(app, &project)?;
    if lines_here.is_empty() {
        return Ok(vec![]);
    }
    let product = match t.i("goal_id") {
        Some(g) => app.db.q1("SELECT product FROM goals WHERE id = ?", p![g])?.and_then(|r| r.s("product").map(str::to_string)),
        None => None,
    };
    let rows = app.db.q(
        "SELECT rt.line_id, rt.channel, r.id AS rid, r.name AS rname, r.made_at AS rmade FROM release_tasks rt JOIN releases r ON r.id = rt.release_id WHERE rt.task_id = ?",
        p![t.id()],
    )?;
    let mut out = vec![];
    for l in lines_here.iter().filter(|l| lines::takes_task(&jloads_arr(l.s("takes")), product.as_deref(), t.s("area"))) {
        let held: Vec<_> = rows
            .iter()
            .filter(|r| r.i("line_id") == Some(l.id()))
            .map(|r| (r.st("channel"), r.i("rid").unwrap_or(0), r.st("rname"), r.s("rmade").map(str::to_string)))
            .collect();
        let mut v = stage(t, &held);
        v["line"] = l.v("name");
        out.push(v);
    }
    Ok(out)
}

/// How many tasks one page of `GET /releases/lines/:name/tasks` holds at most.
const PAGE_MAX: i64 = 500;

/// `GET /releases/lines/:name/tasks`: the line's merged tasks (the owner's work on it), newest finished
/// first, each with its stage on the line and the bits it sits behind; `stage` keeps those at one stage,
/// `limit` and `before` (a task) page.
pub fn line_tasks(app: &App, project: &str, name: &str, query: &crate::api::Query) -> Result<Value> {
    let l = lines::find(app, project, name)?;
    let want = match query.get("stage").map(|s| s.trim()).filter(|s| !s.is_empty()) {
        Some(s) if s.eq_ignore_ascii_case(MERGED) => Some(MERGED),
        Some(s) => Some(lines::clean_channel(s)?),
        None => None,
    };
    let limit = query.get("limit").and_then(|s| s.parse::<i64>().ok()).unwrap_or(100).clamp(1, PAGE_MAX);
    let before = query.get("before").and_then(|s| s.trim().trim_start_matches(['T', 't']).parse::<i64>().ok());
    let takes = jloads_arr(l.s("takes"));
    let rows = app.db.q(
        "SELECT t.*, g.product AS goal_product FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id
          WHERE t.project = ? AND COALESCE(t.lost, 0) = 0 AND (t.pr_phase = 'merged' OR COALESCE(t.landed, '') != '')
          ORDER BY COALESCE(t.finished_at, '') DESC, t.id DESC",
        p![project],
    )?;
    let held = app.db.q(
        "SELECT rt.task_id, rt.channel, r.id AS rid, r.name AS rname, r.made_at AS rmade FROM release_tasks rt JOIN releases r ON r.id = rt.release_id WHERE rt.line_id = ?",
        p![l.id()],
    )?;
    let mut by_task: std::collections::HashMap<i64, Vec<Held>> = Default::default();
    for r in &held {
        by_task.entry(r.i("task_id").unwrap_or(0)).or_default().push((r.st("channel"), r.i("rid").unwrap_or(0), r.st("rname"), r.s("rmade").map(str::to_string)));
    }
    let mut tasks = vec![];
    let mut past = before.is_none();
    let mut more = false;
    for t in rows.iter().filter(|t| lines::takes_task(&takes, t.s("goal_product"), t.s("area"))) {
        if !past {
            past = Some(t.id()) == before;
            continue;
        }
        let mut v = stage(t, by_task.get(&t.id()).map(Vec::as_slice).unwrap_or(&[]));
        if want.is_some_and(|w| v["stage"] != w) {
            continue;
        }
        if tasks.len() as i64 == limit {
            more = true;
            break;
        }
        v["task"] = json!(rf("task", t.id()));
        v["title"] = t.v("title");
        v["finished_at"] = t.v("finished_at");
        v["jira_key"] = t.v("jira_key");
        v["pr_num"] = t.v("pr_num");
        v["pr_url"] = t.v("pr_url");
        v["bits"] = json!(crate::bits::of_task(app, t.id())?.iter().map(|b| b.st("name")).collect::<Vec<_>>());
        tasks.push(v);
    }
    Ok(json!({"project": project, "line": l.v("name"), "tasks": tasks, "more": more}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nightly_builds_are_named_by_day_and_run() {
        assert_eq!(nightly_name("2026-12-03", 1), "20261203.1");
        assert!(BUILD_RE.is_match("20261203.12"));
        assert!(!BUILD_RE.is_match("Nightly build"));
        assert_eq!(last_number("https://ci.example.com/build/results/38?view=logs"), Some("38".into()));
        assert_eq!(clean_source(&json!("none")).unwrap(), None);
        assert_eq!(clean_source(&json!(" nightly.yml ")).unwrap(), Some("nightly.yml".into()));
        assert!(clean_source(&json!(3)).is_err());
    }
}

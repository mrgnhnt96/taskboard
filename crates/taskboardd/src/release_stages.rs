//! How far a task's work got on each release line: merged, then a nightly beta build (optional), then
//! early access, then official. The furthest is its stage on the line, with the build's name.
//!
//! A line can name a nightly CI source (`nightly`): a scheduled CI workflow that builds the default
//! branch. The board keeps each passed run on the default branch, its built commit and its name
//! (`line_runs`), read from the project's CI every few minutes (GitHub Actions: `gh run list --workflow
//! <nightly>` on the default branch; Azure Pipelines, for a project with `azure_project`: the pipeline's
//! passed builds of the default branch, as PR builds are read) or from the work event stream (a passed
//! `build` event whose `pipeline` is the line's nightly: other CI through a relay). A read from the CI
//! never goes through the stream, so past runs never reach the master-break watch. A line's first read
//! goes further back ([`BACKFILL_MAX`] runs), so a new line starts with the CI's past nightlies, and each
//! read lists the newest runs whatever the stream sent, so a run missed while a relay was idle comes in
//! on the next read. A pull-request run, or one on another branch,
//! is never a nightly, and a run whose commit isn't on the default branch is passed over when it's read.
//! The line can narrow which default-branch runs count (`nightly_window`, a UTC time of day the run
//! started in, and `nightly_by`, who asked for it). Each run that counts becomes a nightly release named
//! after its day and the CI's run id ("2026-12-07 (run 2026341001)", the line's name added when another
//! line has the same run), with the CI's build number ("20261207.1") as another name it answers to,
//! holding the merged tasks the line takes whose merge commit its commit has (`git merge-base
//! --is-ancestor`; a ticket key in a message doesn't count) and that no earlier nightly, early access or
//! official release of the line holds: a task keeps its first nightly build until a tag picks it up.
//! Work merged before the line's first known run is in that run.

use std::path::Path;

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::prhost::bitbucket::Http;
use crate::release_lines::{self as lines, CHANNELS, NIGHTLY};
use crate::release_tags::{default_ref, git, has_origin, repo_slug};
use crate::util::*;
use crate::{board, fields, p};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS line_runs(
  id INTEGER PRIMARY KEY, line_id INT NOT NULL, run TEXT NOT NULL, sha TEXT NOT NULL, name TEXT NOT NULL,
  made_at TEXT, url TEXT, release_id INT, scanned_at TEXT);
CREATE UNIQUE INDEX IF NOT EXISTS line_runs_run ON line_runs(line_id, run);
"#;

/// A line's nightly CI source: the workflow (file or name) or pipeline that builds its nightly, and which
/// of its default-branch runs count. A run's requester and start (UTC), whether its commit is on the
/// default branch, why it isn't a nightly when it isn't, and the other name it answers to (the CI's build
/// number, or the board's name for it before runs were named by their CI id), which its release keeps too.
pub const ADDED: &[(&str, &str, &str)] = &[
    ("release_lines", "nightly", "TEXT"),
    ("release_lines", "nightly_window", "TEXT"),
    ("release_lines", "nightly_by", "TEXT"),
    ("line_runs", "requested_by", "TEXT"),
    ("line_runs", "started_at", "TEXT"),
    ("line_runs", "on_default", "INT"),
    ("line_runs", "skipped", "TEXT"),
    ("line_runs", "alias", "TEXT"),
    ("releases", "alias", "TEXT"),
    ("release_lines", "nightly_backfill", "TEXT"),
];

const SOURCE_MAX: usize = 100;
/// Runs one look at the CI lists at most.
const RUNS_MAX: usize = 20;
/// Runs a line's first look at the CI lists at most: its past nightlies (`release_lines.nightly_backfill`
/// says when that read was done).
pub const BACKFILL_MAX: usize = 100;
/// A run whose commit the checkout still lacks is tried again until it's this old.
const MISSING_SECS: f64 = 86_400.0;
/// Settings key: the runs read before builds held tasks by commit ancestry were read again.
const REREAD: &str = "line_runs_by_ancestry";

/// A CI build number that names the build itself: "20261203.1".
static BUILD_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^\d{8}\.\d+$").unwrap());

/// The stage before any build: the task's work is merged.
pub const MERGED: &str = "merged";

/// A nightly run's name: its day (UTC) and the CI's id for the run, which the CI's own pages show.
pub fn nightly_name(day: &str, run: &str) -> String {
    format!("{day} (run {run})")
}

/// A body's `nightly`: the workflow or pipeline name. Null, "", none or default: none.
pub fn clean_source(v: &Value) -> Result<Option<String>> {
    let s = match v {
        Value::Null => return Ok(None),
        Value::String(s) => s.trim(),
        _ => return err(400, "nightly is the workflow or pipeline that builds the nightly (nightly.yml), or none."),
    };
    if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("default") {
        return Ok(None);
    }
    if s.chars().count() > SOURCE_MAX || s.chars().any(char::is_control) {
        return err(400, format!("nightly is a workflow's or pipeline's file or name, {SOURCE_MAX} characters at most."));
    }
    Ok(Some(s.to_string()))
}

/// A time of day as minutes past midnight: "05:25" or "5:25".
fn minutes(s: &str) -> Option<u32> {
    let (h, m) = s.trim().split_once(':')?;
    if !(1..=2).contains(&h.len()) || m.len() != 2 {
        return None;
    }
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    (h < 24 && m < 60).then_some(h * 60 + m)
}

/// A window as `(from, to)` minutes past midnight, UTC: "05:00-06:00", "23:30-00:30" or "05:00-06:00 UTC".
fn parse_window(s: &str) -> Option<(u32, u32)> {
    let s = s.trim();
    let s = s.strip_suffix("UTC").or_else(|| s.strip_suffix("utc")).unwrap_or(s);
    let (a, b) = s.split_once('-')?;
    Some((minutes(a)?, minutes(b)?))
}

/// Whether `minute` past midnight falls in the window, both ends in; a window may run past midnight.
fn in_window((from, to): (u32, u32), minute: u32) -> bool {
    if from <= to {
        (from..=to).contains(&minute)
    } else {
        minute >= from || minute <= to
    }
}

/// A body's `nightly_window`: the UTC time of day a run that counts started in ("05:00-06:00"). Null, "",
/// none or any: every run.
pub fn clean_window(v: &Value) -> Result<Option<String>> {
    let s = match v {
        Value::Null => return Ok(None),
        Value::String(s) => s.trim(),
        _ => return err(400, "nightly_window is a UTC time of day like 05:00-06:00, or none."),
    };
    if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("any") {
        return Ok(None);
    }
    let Some((from, to)) = parse_window(s) else {
        return err(400, format!("nightly_window is a UTC time of day like 05:00-06:00, not {s}."));
    };
    Ok(Some(format!("{:02}:{:02}-{:02}:{:02}", from / 60, from % 60, to / 60, to % 60)))
}

/// A body's `nightly_by`: who asks for the runs that count (the CI's requester: a name, email or account).
/// Null, "", none or anyone: anyone.
pub fn clean_by(v: &Value) -> Result<Option<String>> {
    let s = match v {
        Value::Null => return Ok(None),
        Value::String(s) => s.trim(),
        _ => return err(400, "nightly_by is who asks for the nightly runs, or none."),
    };
    if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("anyone") {
        return Ok(None);
    }
    if s.chars().count() > SOURCE_MAX || s.chars().any(char::is_control) {
        return err(400, format!("nightly_by is a name, email or account, {SOURCE_MAX} characters at most."));
    }
    Ok(Some(s.to_string()))
}

/// Why the line doesn't count this default-branch run as a nightly: it started outside the line's
/// window, or someone else asked for it. None when it counts.
fn filtered(l: &Row, r: &Row) -> Option<String> {
    if let Some((w, win)) = l.s("nightly_window").and_then(|w| Some((w, parse_window(w)?))) {
        let at = r.s("started_at").or(r.s("made_at")).and_then(parse_iso).map(iso)?;
        let minute = minutes(&at[11..16])?;
        if !in_window(win, minute) {
            return Some(format!("started at {} UTC, outside {w} UTC", &at[11..16]));
        }
    }
    if let Some(by) = l.s("nightly_by") {
        match r.s("requested_by").filter(|x| !x.trim().is_empty()) {
            Some(x) if same_requester(x, by) => {}
            Some(x) => return Some(format!("asked for by {x}, not {by}")),
            None => return Some(format!("no requester known, and only {by}'s runs count")),
        }
    }
    None
}

/// Whether the CI's requester is `by`, in any case: the whole of it, or the name or the account of a
/// requester kept as "Dana Lee <dana@acme.dev>" (Azure's display name and unique name).
fn same_requester(x: &str, by: &str) -> bool {
    let (x, by) = (x.trim(), by.trim());
    if x.eq_ignore_ascii_case(by) {
        return true;
    }
    match x.strip_suffix('>').and_then(|x| x.rsplit_once('<')) {
        Some((name, account)) => name.trim().eq_ignore_ascii_case(by) || account.trim().eq_ignore_ascii_case(by),
        None => false,
    }
}

/// A nightly run as the CI tells it.
#[derive(Debug, Clone, Default)]
pub struct Run {
    pub id: String,
    pub sha: String,
    /// When it finished, or when the CI said it passed.
    pub made_at: Option<String>,
    /// When it was queued or started.
    pub started_at: Option<String>,
    /// The CI's build number, when it looks like one ("20261203.1").
    pub name: Option<String>,
    pub url: Option<String>,
    /// Who asked for it: the CI's requester.
    pub requested_by: Option<String>,
}

/// The run's name on this line: its day and run id, with the line's name when another line of the
/// project has a run by that name, so a name finds one build.
fn run_name(app: &App, line: i64, day: &str, run: &str) -> Result<String> {
    let name = nightly_name(day, run);
    let taken = app.db.count(
        "SELECT COUNT(*) FROM line_runs r JOIN release_lines l ON l.id = r.line_id
         WHERE l.project = (SELECT project FROM release_lines WHERE id = ?) AND r.line_id != ? AND r.name = ? COLLATE NOCASE",
        p![line, line, name],
    )?;
    if taken == 0 {
        return Ok(name);
    }
    let line_name = lines::line_name(app, line)?.unwrap_or_default();
    Ok(format!("{day} (run {run}, {line_name})"))
}

/// Keeps a passed run of the line's nightly, named; false when the line has it already (then it only
/// fills in its requester and start, if they weren't known).
pub fn record(app: &App, line: i64, run: &Run) -> Result<bool> {
    if run.id.is_empty() || run.sha.is_empty() {
        return Ok(false);
    }
    let clean = |s: &Option<String>| s.as_deref().map(str::trim).filter(|s| !s.is_empty()).map(str::to_string);
    let (by, started) = (clean(&run.requested_by), run.started_at.as_deref().and_then(parse_iso).map(iso));
    // The same build from the stream and from the CI's own list: by its id, else by its commit and its link
    // or build number (a relay that sent no build id).
    let alias = run.name.as_deref().map(str::trim).filter(|n| BUILD_RE.is_match(n));
    let url = run.url.as_deref().map(str::trim).filter(|u| !u.is_empty());
    let had = app.db.q1(
        "SELECT id FROM line_runs WHERE line_id = ? AND (run = ? OR (sha = ? AND ((url IS NOT NULL AND url = ?) OR (alias IS NOT NULL AND alias = ?))))
          ORDER BY run = ? DESC LIMIT 1",
        p![line, run.id, run.sha.trim(), url, alias, run.id],
    )?;
    if let Some(had) = had {
        app.db.x(
            "UPDATE line_runs SET requested_by = COALESCE(requested_by, ?), started_at = COALESCE(started_at, ?) WHERE id = ?",
            p![by, started, had.id()],
        )?;
        return Ok(false);
    }
    let made_at = run.made_at.as_deref().and_then(parse_iso).map(iso).unwrap_or_else(now_iso);
    let day = started.as_deref().unwrap_or(&made_at)[..10].to_string();
    let name = run_name(app, line, &day, &run.id)?;
    app.db.insert(
        "line_runs",
        fields!["line_id" => line, "run" => run.id, "sha" => run.sha.trim(), "name" => name, "alias" => alias, "made_at" => made_at,
                "started_at" => started, "requested_by" => by, "url" => run.url],
    )?;
    Ok(true)
}

/// A CI's reason for a run that says a pull request asked for it: Azure's `pullRequest`, GitHub's
/// `pull_request` and `pull_request_target`.
fn pr_reason(reason: &str) -> bool {
    reason.to_ascii_lowercase().replace(['_', '-', ' '], "").starts_with("pullrequest")
}

/// A branch as a CI names it, without `refs/heads/`.
fn short_branch(b: &str) -> &str {
    let b = b.trim();
    b.strip_prefix("refs/heads/").unwrap_or(b)
}

/// The checkout's default branch: origin's HEAD, else main or master.
fn default_name(repo: &str) -> Option<String> {
    crate::default_sync::default_branch(repo)
        .or_else(|| default_ref(repo, has_origin(repo)).map(|r| r.strip_prefix("origin/").unwrap_or(&r).to_string()))
}

/// Reads the line's nightly runs from the project's CI, when it has a nightly: Azure Pipelines when that
/// is the project's CI ([`poll_azure`]), else GitHub Actions when the checkout's origin is GitHub. The
/// newest [`RUNS_MAX`], or [`BACKFILL_MAX`] on the line's first read. How many runs were new.
pub fn poll(app: &App, l: &Row, repo: &str) -> Result<usize> {
    let Some(source) = l.s("nightly") else { return Ok(0) };
    let first = l.s("nightly_backfill").is_none();
    let limit = if first { BACKFILL_MAX } else { RUNS_MAX };
    let read = if crate::prbuilds::project_ci(app, l.s("project"), &[]) == Some("azure") {
        poll_azure(app, l, repo, source, limit)
    } else {
        poll_github(app, l, repo, source, limit)
    };
    let Some(runs) = read else { return Ok(0) };
    let mut n = 0;
    for run in &runs {
        n += app.db.tx(|| record(app, l.id(), run))? as usize;
    }
    if first {
        app.db.update("release_lines", &json!(l.id()), fields!["nightly_backfill" => now_iso()])?;
    }
    Ok(n)
}

/// The line's nightly runs on GitHub, oldest first, when the checkout's origin is GitHub: the default
/// branch's passed runs, by the line's requester when it has one, but no pull request's. None: GitHub
/// wasn't read.
fn poll_github(app: &App, l: &Row, repo: &str, workflow: &str, limit: usize) -> Option<Vec<Run>> {
    let origin = git(repo, &["remote", "get-url", "origin"], 5.0).unwrap_or_default();
    if !origin.contains("github.com") {
        return None;
    }
    let branch = crate::default_sync::default_branch(repo)?;
    let limit = limit.to_string();
    let mut args = vec!["run", "list", "--workflow", workflow, "--branch", &branch, "--status", "success", "--limit", &limit];
    let by = l.s("nightly_by");
    if let Some(by) = by {
        args.extend(["--user", by]);
    }
    args.extend(["--json", "databaseId,headSha,createdAt,startedAt,url,displayTitle,event,headBranch"]);
    let runs = crate::release_run::gh(app, repo, &args)?;
    let mut out = vec![];
    for r in runs.as_array().into_iter().flatten().rev() {
        if pr_reason(r["event"].as_str().unwrap_or_default()) || r["headBranch"].as_str().is_some_and(|b| short_branch(b) != branch) {
            continue;
        }
        out.push(Run {
            id: r["databaseId"].as_i64().map(|n| n.to_string()).unwrap_or_default(),
            sha: r["headSha"].as_str().unwrap_or_default().to_string(),
            made_at: r["createdAt"].as_str().map(str::to_string),
            started_at: r["startedAt"].as_str().or(r["createdAt"].as_str()).map(str::to_string),
            name: r["displayTitle"].as_str().map(str::to_string),
            url: r["url"].as_str().map(str::to_string),
            requested_by: by.map(str::to_string),
        });
    }
    Some(out)
}

/// The line's nightly runs on Azure Pipelines, oldest first: the passed builds of its pipeline on the
/// default branch, read from the project's `azure_project` with the board's CI token, through the Azure
/// DevOps rate-limit gate ("Release line nightlies"). Every requester's: the line's filter is applied
/// when they're read, so a changed filter needs no new read. None: Azure wasn't read (no project, no
/// token, no such pipeline, or Azure refused, which the log says).
fn poll_azure(app: &App, l: &Row, repo: &str, pipeline: &str, limit: usize) -> Option<Vec<Run>> {
    let rules = crate::projects::pr_rules(app, l.s("project"));
    let base = crate::prhost::ci::azure_project_base(rules.azure_project.as_deref()?)?;
    let branch = default_name(repo)?;
    let http = crate::azure_checks::http_for(app)?;
    let read = crate::prhost::limit::reader("Release line nightlies", || -> crate::prhost::HostResult<Option<Vec<Run>>> {
        let Some(def) = azure_definition(http.as_ref(), &base, pipeline, rules.azure_pipelines.as_ref())? else { return Ok(None) };
        azure_runs(http.as_ref(), &base, def, &branch, limit).map(Some)
    });
    match read {
        Ok(Some(runs)) => Some(runs),
        Ok(None) => {
            app.info(format!("release lines: {}/{}: Azure DevOps has no pipeline named {pipeline}", l.st("project"), l.st("name")));
            None
        }
        Err(e) => {
            app.info(format!("release lines: {}/{}: couldn't read {pipeline}'s nightly runs from Azure DevOps: {e}", l.st("project"), l.st("name")));
            None
        }
    }
}

/// The Azure Pipelines definition a line's nightly names: its id ("16"), the id the project's
/// `azure_pipelines` gives that name, else the pipeline Azure has by that name. None: Azure has none.
fn azure_definition(http: &dyn Http, base: &str, pipeline: &str, pipes: Option<&std::collections::BTreeMap<String, i64>>) -> crate::prhost::HostResult<Option<i64>> {
    let pipeline = pipeline.trim();
    if let Ok(id) = pipeline.parse::<i64>() {
        return Ok(Some(id));
    }
    if let Some(id) = pipes.into_iter().flatten().find(|(n, _)| n.trim().eq_ignore_ascii_case(pipeline)).map(|(_, id)| *id) {
        return Ok(Some(id));
    }
    let url = format!("{base}/_apis/build/definitions?name={}&api-version=7.1", crate::prhost::ci::query_value(pipeline));
    let v = http.call("GET", &url, None).map_err(|e| crate::prhost::ci::azure_error(e, "the project's pipelines", "Build (read)"))?;
    Ok(v["value"].as_array().into_iter().flatten().find(|d| d["name"].as_str().is_some_and(|n| n.eq_ignore_ascii_case(pipeline))).and_then(|d| d["id"].as_i64()))
}

/// Pipeline `def`'s newest `limit` passed builds of `branch`, oldest first, but a pull request's.
fn azure_runs(http: &dyn Http, base: &str, def: i64, branch: &str, limit: usize) -> crate::prhost::HostResult<Vec<Run>> {
    let url = format!(
        "{base}/_apis/build/builds?definitions={def}&branchName={}&statusFilter=completed&resultFilter=succeeded,partiallySucceeded&queryOrder=finishTimeDescending&$top={limit}&api-version=7.1",
        crate::prhost::ci::query_value(&format!("refs/heads/{branch}"))
    );
    let v = http.call("GET", &url, None).map_err(|e| crate::prhost::ci::azure_error(e, "the nightly pipeline's builds", "Build (read)"))?;
    let mut out = vec![];
    for b in v["value"].as_array().into_iter().flatten().rev() {
        let passed = crate::prhost::ci::AzureRun::of(b).is_some_and(|r| r.state == "passed");
        let on_branch = b["sourceBranch"].as_str().is_none_or(|s| short_branch(s) == branch);
        if !passed || !on_branch || pr_reason(b["reason"].as_str().unwrap_or_default()) {
            continue;
        }
        let at = |k: &str| b[k].as_str().filter(|s| !s.is_empty()).map(str::to_string);
        out.push(Run {
            id: b["id"].as_i64().map(|n| n.to_string()).unwrap_or_default(),
            sha: b["sourceVersion"].as_str().unwrap_or_default().to_string(),
            made_at: at("finishTime").or_else(|| at("startTime")),
            started_at: at("startTime").or_else(|| at("queueTime")),
            name: at("buildNumber"),
            url: b["_links"]["web"]["href"].as_str().map(str::to_string),
            requested_by: azure_requester(&b["requestedFor"]),
        });
    }
    Ok(out)
}

/// An Azure identity as the board keeps a requester: "Dana Lee <dana@acme.dev>", or whichever of its
/// display and unique name it has.
fn azure_requester(who: &Value) -> Option<String> {
    let part = |k: &str| who[k].as_str().map(str::trim).filter(|s| !s.is_empty());
    match (part("displayName"), part("uniqueName")) {
        (Some(n), Some(u)) if !n.eq_ignore_ascii_case(u) => Some(format!("{n} <{u}>")),
        (n, u) => n.or(u).map(str::to_string),
    }
}

/// A stream `build` event that passed on a line's nightly, on the default branch and not for a pull
/// request: kept as the line's run. The lines it was for.
pub fn stream_build(app: &App, ev: &Value) -> Result<Vec<String>> {
    let pipeline = body_str(ev, "pipeline");
    if body_str(ev, "state") != "passed" || pipeline.trim().is_empty() {
        return Ok(vec![]);
    }
    if ev.get("pr").is_some_and(|v| !v.is_null()) || pr_reason(&body_str(ev, "reason")) {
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
        if !branch.is_empty() && default_name(&dir).is_some_and(|b| b != short_branch(&branch)) {
            continue;
        }
        let url = body_str(ev, "url");
        let id = Some(body_str(ev, "build_id"))
            .filter(|s| !s.is_empty())
            .or_else(|| crate::prhost::ci::azure_build(&url).map(|(_, id)| id))
            .or_else(|| last_number(&url))
            .unwrap_or_else(|| body_str(ev, "id"));
        let started = ["started_at", "queued_at"].iter().map(|k| body_str(ev, k)).find(|s| !s.is_empty());
        let by = ["requested_by", "author"].iter().map(|k| body_str(ev, k)).find(|s| !s.is_empty());
        let run = Run {
            id,
            sha: body_str(ev, "head"),
            made_at: Some(body_str(ev, "at")),
            started_at: started,
            name: Some(body_str(ev, "name")),
            url: Some(url).filter(|u| !u.is_empty()),
            requested_by: by,
        };
        if app.db.tx(|| record(app, l.id(), &run))? {
            out.push(l.st("name"));
        }
    }
    Ok(out)
}

fn last_number(url: &str) -> Option<String> {
    url.split(['?', '#']).next()?.rsplit('/').find(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit())).map(str::to_string)
}

/// Whether the commit is on the default branch: None when the checkout has no default branch to ask.
fn on_default(repo: &str, default: Option<&str>, sha: &str) -> Option<bool> {
    let d = default?;
    let git_bin = crate::proc::which("git")?;
    let args: Vec<String> = ["-C", repo, "merge-base", "--is-ancestor", sha, d].iter().map(|s| s.to_string()).collect();
    match crate::proc::run(&git_bin, &args, None, 10.0).ok()?.code {
        Some(0) => Some(true),
        Some(1) => Some(false),
        _ => None,
    }
}

/// Gives the line's runs named the old way ("20261203.1", a board counter) their CI names, keeping the
/// old name as another the run and its release answer to.
fn rename_old(app: &App, line: i64) -> Result<()> {
    for r in app.db.q("SELECT * FROM line_runs WHERE line_id = ? AND alias IS NULL ORDER BY made_at, id", p![line])? {
        let old = r.st("name");
        if !BUILD_RE.is_match(&old) {
            continue;
        }
        let day = r.s("started_at").or(r.s("made_at")).filter(|d| d.len() >= 10).map(|d| d[..10].to_string()).unwrap_or_default();
        let name = run_name(app, line, &day, &r.st("run"))?;
        app.db.update("line_runs", &json!(r.id()), fields!["name" => name, "alias" => old])?;
        if let Some(rid) = r.i("release_id") {
            app.db.update("releases", &json!(rid), fields!["name" => name, "alias" => old])?;
        }
    }
    Ok(())
}

/// Asks of the line's runs read before the board checked the branch whether their commits are on the
/// default branch. When one that made a nightly isn't (a pull request's run, say), the line's nightlies are
/// made again without it.
fn recheck(app: &App, line: i64, repo: &str, default: Option<&str>) -> Result<()> {
    let old = app.db.q("SELECT * FROM line_runs WHERE line_id = ? AND (scanned_at IS NOT NULL OR release_id IS NOT NULL) AND on_default IS NULL AND skipped IS NULL", p![line])?;
    let mut again = false;
    for r in &old {
        let Some(on) = on_default(repo, default, &r.st("sha")) else { continue };
        app.db.update("line_runs", &json!(r.id()), fields!["on_default" => on as i64])?;
        again |= !on && r.i("release_id").is_some();
    }
    if again {
        rederive(app, line)?;
    }
    Ok(())
}

/// Drops the line's nightly releases and reads its runs again, as they are now: its nightly's filter
/// changed, or a run that made one isn't a nightly after all.
pub fn rederive(app: &App, line: i64) -> Result<()> {
    app.db.x("DELETE FROM release_tasks WHERE line_id = ? AND channel = ?", p![line, NIGHTLY])?;
    app.db.x("DELETE FROM releases WHERE line_id = ? AND channel = ?", p![line, NIGHTLY])?;
    app.db.x("UPDATE line_runs SET release_id = NULL, scanned_at = NULL, skipped = NULL WHERE line_id = ?", p![line])?;
    Ok(())
}

/// Reads the line's runs not read yet, oldest first: each becomes a nightly release holding the tasks
/// its commit has. A run read before is read again into its own release. How many it read.
pub fn scan(app: &App, l: &Row, repo: &str, origin: Option<&str>) -> Result<usize> {
    let default = default_ref(repo, has_origin(repo));
    rename_old(app, l.id())?;
    recheck(app, l.id(), repo, default.as_deref())?;
    let todo = app.db.q("SELECT * FROM line_runs WHERE line_id = ? AND scanned_at IS NULL ORDER BY made_at, id", p![l.id()])?;
    let takes = jloads_arr(l.s("takes"));
    let mut read = 0;
    for r in &todo {
        let sha = r.st("sha");
        if git(repo, &["cat-file", "-e", &format!("{sha}^{{commit}}")], 10.0).is_none() {
            if wall_age_secs(r.s("made_at")).is_some_and(|a| a > MISSING_SECS) {
                app.db.update("line_runs", &json!(r.id()), fields!["skipped" => "its commit never reached the checkout", "scanned_at" => now_iso()])?;
            }
            continue;
        }
        // The default branch may not have the commit yet when the checkout fetched first; a pull
        // request's run never will.
        let on = on_default(repo, default.as_deref(), &sha);
        if on == Some(false) && wall_age_secs(r.s("made_at")).is_some_and(|a| a <= MISSING_SECS) {
            continue;
        }
        let why = if on == Some(false) { Some("its commit isn't on the default branch".to_string()) } else { filtered(l, r) };
        if let Some(why) = why {
            app.db.update("line_runs", &json!(r.id()), fields!["on_default" => on.map(|o| o as i64), "skipped" => why, "scanned_at" => now_iso()])?;
            continue;
        }
        if let Some(on) = on {
            app.db.update("line_runs", &json!(r.id()), fields!["on_default" => on as i64])?;
        }
        let made_at = r.st("made_at");
        let again = r.i("release_id").filter(|id| app.db.count("SELECT COUNT(*) FROM releases WHERE id = ?", p![id]).unwrap_or(0) > 0);
        let tasks: Vec<Row> = lines::candidates(app, &l.st("project"), l.id(), NIGHTLY, &made_at, &takes, again)?.into_iter().filter(merged).collect();
        let tasks = untagged(app, l.id(), &made_at, again, tasks)?;
        let held = lines::holds(repo, &sha, &tasks, origin, false);
        app.db.tx(|| put_run(app, l, r, again, &held))?;
        read += 1;
    }
    Ok(read)
}

/// Once: the runs read while a ticket key in a message could put a task in a build are read again, by
/// commit ancestry (`scan`), and a tag no longer holds a task by key while its PR is open.
pub fn reread_once(app: &App) -> Result<()> {
    if app.db.get_setting(REREAD)?.is_some() {
        return Ok(());
    }
    app.db.tx(|| {
        app.db.x("UPDATE line_runs SET scanned_at = NULL WHERE release_id IS NOT NULL", p![])?;
        app.db.x(
            "DELETE FROM release_tasks WHERE how = 'key' AND task_id IN (SELECT id FROM tasks
               WHERE (pr_num IS NOT NULL OR COALESCE(pr_url, '') != '') AND COALESCE(pr_phase, '') != 'merged')",
            p![],
        )?;
        app.db.set_setting(REREAD, Some(&now_iso()))
    })
}

/// Of these tasks, those no release of the line made by `made_at` holds on any channel, but the one
/// read `again`.
fn untagged(app: &App, line: i64, made_at: &str, again: Option<i64>, tasks: Vec<Row>) -> Result<Vec<Row>> {
    let held: std::collections::HashSet<i64> = app
        .db
        .q("SELECT DISTINCT rt.task_id FROM release_tasks rt JOIN releases r ON r.id = rt.release_id WHERE rt.line_id = ? AND COALESCE(r.made_at, '') <= ? AND r.id != ?", p![line, made_at, again.unwrap_or(0)])?
        .iter()
        .filter_map(|r| r.i("task_id"))
        .collect();
    Ok(tasks.into_iter().filter(|t| !held.contains(&t.id())).collect())
}

/// Makes the run's nightly release (or reads it `again`) and puts in it the tasks it holds that no
/// earlier nightly does, moving those a later one held. A task is told only when it's new to the release.
fn put_run(app: &App, l: &Row, r: &Row, again: Option<i64>, held: &[(i64, &str)]) -> Result<()> {
    let line = l.id();
    let (rid, before) = match again {
        Some(rid) => {
            let before: std::collections::HashSet<i64> =
                app.db.q("SELECT task_id FROM release_tasks WHERE release_id = ?", p![rid])?.iter().filter_map(|t| t.i("task_id")).collect();
            app.db.x("DELETE FROM release_tasks WHERE release_id = ?", p![rid])?;
            (rid, before)
        }
        None => {
            let rid = app.db.insert(
                "releases",
                fields!["project" => l.st("project"), "name" => r.st("name"), "line_id" => line, "channel" => NIGHTLY,
                        "made_at" => r.v("made_at"), "source" => "ci", "run_url" => r.v("url"), "alias" => r.v("alias"), "cut_by" => board::BOARD, "updated_at" => now_iso()],
            )?;
            (rid, Default::default())
        }
    };
    app.db.update("line_runs", &json!(r.id()), fields!["release_id" => rid, "scanned_at" => now_iso()])?;
    let text = format!("In {} {} ({}) of {}", lines::channel_label(NIGHTLY), r.st("name"), rf("release", rid), l.st("name"));
    let made_at = r.st("made_at");
    for (task, how) in held {
        let had = app.db.q1(
            "SELECT r.made_at FROM release_tasks rt JOIN releases r ON r.id = rt.release_id WHERE rt.task_id = ? AND rt.line_id = ? AND rt.channel = ?",
            p![task, line, NIGHTLY],
        )?;
        match had {
            None => {
                app.db.insert("release_tasks", fields!["task_id" => task, "line_id" => line, "channel" => NIGHTLY, "release_id" => rid, "how" => how, "at" => now_iso()])?;
                if !before.contains(task) {
                    board::log_event(app, *task, board::BOARD, "release", &text)?;
                }
            }
            Some(h) if h.s("made_at").is_none_or(|m| m > made_at.as_str()) => {
                app.db.x("UPDATE release_tasks SET release_id = ?, how = ?, at = ? WHERE task_id = ? AND line_id = ? AND channel = ?", p![rid, how, now_iso(), task, line, NIGHTLY])?;
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// The line's releases went (`release_lines::forget`): its runs are read again on the next sweep.
pub fn forget(app: &App, line: i64) -> Result<()> {
    app.db.x("UPDATE line_runs SET release_id = NULL, scanned_at = NULL, skipped = NULL WHERE line_id = ?", p![line])?;
    Ok(())
}

/// Drops the line's runs and nightly releases: the line went, or its nightly is another workflow now.
pub fn drop_runs(app: &App, line: i64) -> Result<()> {
    app.db.x("DELETE FROM release_tasks WHERE line_id = ? AND channel = ?", p![line, NIGHTLY])?;
    app.db.x("DELETE FROM releases WHERE line_id = ? AND channel = ?", p![line, NIGHTLY])?;
    app.db.x("DELETE FROM line_runs WHERE line_id = ?", p![line])?;
    app.db.x("UPDATE release_lines SET nightly_backfill = NULL WHERE id = ?", p![line])?;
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
    let product = app
        .db
        .q1(&format!("SELECT {} AS line_product FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id WHERE t.id = ?", lines::TASK_PRODUCT), p![t.id()])?
        .and_then(|r| r.s("line_product").map(str::to_string));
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
        &format!(
            "SELECT t.*, {} AS line_product FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id
              WHERE t.project = ? AND COALESCE(t.lost, 0) = 0 AND (t.pr_phase = 'merged' OR COALESCE(t.landed, '') != '')
              ORDER BY COALESCE(t.finished_at, '') DESC, t.id DESC",
            lines::TASK_PRODUCT
        ),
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
    for t in rows.iter().filter(|t| lines::takes_task(&takes, t.s("line_product"), t.s("area"))) {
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
        assert_eq!(nightly_name("2026-12-07", "2026341001"), "2026-12-07 (run 2026341001)");
        assert!(BUILD_RE.is_match("20261203.12"));
        assert!(!BUILD_RE.is_match("Nightly build"));
        assert_eq!(last_number("https://ci.example.com/build/results/38?view=logs"), Some("38".into()));
        assert_eq!(clean_source(&json!("none")).unwrap(), None);
        assert_eq!(clean_source(&json!(" nightly.yml ")).unwrap(), Some("nightly.yml".into()));
        assert!(clean_source(&json!(3)).is_err());
    }

    #[test]
    fn a_window_is_a_utc_time_of_day_that_may_pass_midnight() {
        assert_eq!(clean_window(&json!("5:00-6:30 UTC")).unwrap(), Some("05:00-06:30".into()));
        assert_eq!(clean_window(&json!("none")).unwrap(), None);
        assert_eq!(clean_window(&Value::Null).unwrap(), None);
        for bad in ["05:00", "25:00-06:00", "5-6", "05:0-06:00", "morning"] {
            assert!(clean_window(&json!(bad)).is_err(), "{bad}");
        }
        let w = parse_window("05:00-06:00").unwrap();
        assert!(in_window(w, 5 * 60 + 25) && in_window(w, 6 * 60) && !in_window(w, 6 * 60 + 1) && !in_window(w, 14 * 60));
        let night = parse_window("23:30-00:30").unwrap();
        assert!(in_window(night, 23 * 60 + 45) && in_window(night, 10) && !in_window(night, 12 * 60));
        assert_eq!(clean_by(&json!(" svc-nightly ")).unwrap(), Some("svc-nightly".into()));
        assert_eq!(clean_by(&json!("anyone")).unwrap(), None);
    }

    #[test]
    fn pull_request_runs_and_other_branches_are_told_apart() {
        for r in ["pullRequest", "pull_request", "pull_request_target", "PullRequest"] {
            assert!(pr_reason(r), "{r}");
        }
        for r in ["manual", "schedule", "individualCI", ""] {
            assert!(!pr_reason(r), "{r}");
        }
        assert_eq!(short_branch("refs/heads/main"), "main");
        assert_eq!(short_branch("refs/heads/feature/x"), "feature/x");
        assert_eq!(short_branch(" main "), "main");
    }

    #[test]
    fn a_requester_matches_by_its_whole_name_its_name_or_its_account() {
        let kept = azure_requester(&json!({"displayName": "Nightly Service", "uniqueName": "svc-nightly@acme.dev"})).unwrap();
        assert_eq!(kept, "Nightly Service <svc-nightly@acme.dev>");
        for by in ["nightly service", "SVC-nightly@acme.dev", "Nightly Service <svc-nightly@acme.dev>"] {
            assert!(same_requester(&kept, by), "{by}");
        }
        assert!(!same_requester(&kept, "Dana") && !same_requester(&kept, "svc-nightly"));
        assert_eq!(azure_requester(&json!({"displayName": "Dana", "uniqueName": "dana"})).as_deref(), Some("Dana"));
        assert_eq!(azure_requester(&json!({"uniqueName": "svc@acme.dev"})).as_deref(), Some("svc@acme.dev"));
        assert_eq!(azure_requester(&Value::Null), None);
    }

    #[test]
    fn a_line_filters_runs_by_window_and_requester() {
        let row = |v: Value| -> Row { serde_json::from_value(v).unwrap() };
        let line = row(json!({"nightly_window": "05:00-06:00", "nightly_by": "svc-nightly"}));
        let cron = row(json!({"started_at": "2026-12-07T05:25:00Z", "made_at": "2026-12-07T06:10:00Z", "requested_by": "SVC-Nightly"}));
        assert_eq!(filtered(&line, &cron), None, "started in the window, by the requester (any case)");
        let day = row(json!({"started_at": "2026-12-07T14:02:00Z", "requested_by": "svc-nightly"}));
        assert_eq!(filtered(&line, &day).unwrap(), "started at 14:02 UTC, outside 05:00-06:00 UTC");
        let dana = row(json!({"made_at": "2026-12-07T05:40:00Z", "requested_by": "Dana"}));
        assert_eq!(filtered(&line, &dana).unwrap(), "asked for by Dana, not svc-nightly", "no start: its finish counts");
        let unknown = row(json!({"started_at": "2026-12-07T05:25:00Z"}));
        assert!(filtered(&line, &unknown).unwrap().starts_with("no requester known"));
        assert_eq!(filtered(&row(json!({})), &day), None, "a line without a filter takes every default-branch run");
    }
}

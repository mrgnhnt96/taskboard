//! Release lines: the separate products one project (a monorepo) ships, each from its own tags
//! (`tb release line add mobile --tags 'mobile_*' --takes product:Mobile`). A line's tags may sit on any
//! branch (`release/*` included), and each goes out on a channel:
//!
//! - nightly beta: a scheduled CI build of the default branch, with no tag, named after its build
//!   ("20261203.1"; `release_stages.rs`);
//! - early access: `mobile_earlyaccess_1.88-build.3`, a release of its own named "1.88 build 3";
//! - official: `mobile_production_1.87-RC.1`, one release per version named after its newest candidate
//!   ("1.87 RC 1") until a tag with no candidate (`mobile_production_1.87`) ships it as "1.87".
//!
//! A task is in one release on each channel of each line it reached, all at once (`release_tasks`): the
//! first one whose tag holds it. A tag holds a task when its commit has the task's merged work (the
//! commit that merged its PR into the default branch, or the one it landed in, is an ancestor), or its
//! history merged the PR or names the ticket key, so cherry-picks onto a release branch count. Work on a
//! branch whose PR is still open is in no release.
//! A line takes the project's tasks whose product is one of its products or whose area is one of its
//! areas; with none named, every task of the project. A task's product is its own when it has one
//! (`tb task set --product`, none for no product), else its goal's, so a tooling task in an app's goal
//! keeps off the app's line. A take may also skip (`!area:tooling`): a task it matches is never taken.
//! A task a line no longer takes leaves the line's releases at its next look (`prune`).
//!
//! The channel and name come from the tag: the stage word after the tag pattern's fixed part
//! (`earlyaccess`, `production`, …; none means official), then the version and candidate. A line can
//! name its own early access and official patterns instead, regexes with a `version` group and
//! optional `kind` and `num` groups. A project with no lines keeps its one line of releases cut by
//! `tb release cut` (`releases.rs`), whose releases have no line and are official.

use std::collections::{HashMap, HashSet};
use std::path::Path;

use once_cell::sync::Lazy;
use regex::Regex;
use serde_json::{json, Value};

use crate::app::App;
use crate::release_tags::{git, has_origin, pr_number, repo_slug, PR_RE};
use crate::util::*;
use crate::{board, fields, p};

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS release_lines(
  id INTEGER PRIMARY KEY, project TEXT NOT NULL, name TEXT NOT NULL, tags TEXT NOT NULL,
  takes TEXT DEFAULT '[]', early_access TEXT, official TEXT, checked_at TEXT, created_at TEXT, updated_at TEXT);
CREATE INDEX IF NOT EXISTS release_lines_project ON release_lines(project);
CREATE TABLE IF NOT EXISTS line_tags(
  id INTEGER PRIMARY KEY, line_id INT NOT NULL, tag TEXT NOT NULL, sha TEXT, made_at TEXT,
  channel TEXT, version TEXT, kind TEXT, num INT, release_id INT, scanned_at TEXT);
CREATE UNIQUE INDEX IF NOT EXISTS line_tags_tag ON line_tags(line_id, tag);
CREATE TABLE IF NOT EXISTS release_tasks(
  task_id INT NOT NULL, line_id INT NOT NULL, channel TEXT NOT NULL, release_id INT NOT NULL,
  how TEXT, at TEXT, PRIMARY KEY(task_id, line_id, channel));
CREATE INDEX IF NOT EXISTS release_tasks_release ON release_tasks(release_id);
"#;

/// A line's release keeps its line and channel; `version` groups an official release's candidates and
/// `shipped` says one went out. `made_at` is its first tag's date (a line release is never cut, so
/// `cut_at` stays null), `source` where it came from: `tag`, or `ci` for a nightly run.
pub const ADDED: &[(&str, &str, &str)] = &[
    ("releases", "line_id", "INT"),
    ("releases", "channel", "TEXT"),
    ("releases", "version", "TEXT"),
    ("releases", "shipped", "INT"),
    ("releases", "made_at", "TEXT"),
    ("releases", "source", "TEXT"),
    ("release_tasks", "untold", "INT"),
    // The task's own product for release lines: null for its goal's, empty for none.
    ("tasks", "product", "TEXT"),
];

pub const INDEXES: &str = "CREATE INDEX IF NOT EXISTS releases_line ON releases(line_id, channel, version);";

pub const NIGHTLY: &str = "nightly";
pub const EARLY_ACCESS: &str = "early_access";
pub const OFFICIAL: &str = "official";
/// The channels in the order work reaches them.
pub const CHANNELS: [&str; 3] = [NIGHTLY, EARLY_ACCESS, OFFICIAL];

/// How often a line's tags are looked at.
const EVERY_SECS: f64 = 300.0;
/// Tags whose history one look reads (and any more of the same date), newest first; the older ones fill in on the next sweeps.
const SCAN_MAX: i64 = 25;
const NAME_MAX: usize = 40;
const REGEX_MAX: usize = 200;

/// After the tag pattern's fixed part: an optional stage word, the version and an optional candidate
/// (`earlyaccess_1.88-build.3`, `production_1.87-RC.1`, `1.4.0`).
static DEFAULT_RE: Lazy<Regex> = Lazy::new(|| {
    Regex::new(r"^(?:(?P<stage>[A-Za-z][A-Za-z_-]*?)[_/-])?[vV]?(?P<version>\d+(?:\.\d+)*)(?:[-_.+](?P<kind>[A-Za-z]+)[-_.]?(?P<num>\d+))?$").unwrap()
});
static NAME_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[A-Za-z0-9][A-Za-z0-9_.-]*$").unwrap());
/// A ticket key in a commit message: `KEY-123`.
static KEY_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"(?i)\b([A-Z][A-Z0-9]+-\d+)\b").unwrap());
static WHOLE_KEY_RE: Lazy<Regex> = Lazy::new(|| Regex::new(r"^[A-Z][A-Z0-9]+-\d+$").unwrap());

/// Whether the text is a ticket key and nothing else: `KEY-123`.
pub fn is_key(s: &str) -> bool {
    WHOLE_KEY_RE.is_match(s)
}

/// "nightly beta", "early access" or "official".
pub fn channel_label(c: &str) -> &'static str {
    match c {
        NIGHTLY => "nightly beta",
        EARLY_ACCESS => "early access",
        _ => "official",
    }
}

/// A channel as people write it: nightly, early access (ea, early-access) or official (production).
pub fn clean_channel(s: &str) -> Result<&'static str> {
    match s.trim().to_lowercase().replace(['-', ' '], "_").as_str() {
        "nightly" | "nightly_beta" => Ok(NIGHTLY),
        "early_access" | "earlyaccess" | "ea" => Ok(EARLY_ACCESS),
        "official" | "production" | "prod" => Ok(OFFICIAL),
        _ => err(400, "The channel is nightly, early_access or official."),
    }
}

/// The furthest of these channels work reached.
pub fn furthest<'a>(channels: impl IntoIterator<Item = &'a str>) -> Option<&'static str> {
    let have: Vec<&str> = channels.into_iter().collect();
    CHANNELS.iter().rev().find(|c| have.contains(c)).copied()
}

/// An early access build's name: "1.88 build 3".
pub fn early_access_name(version: &str, kind: Option<&str>, num: Option<i64>) -> String {
    match num {
        Some(n) => format!("{version} {} {n}", kind_label(kind.unwrap_or("build"))),
        None => version.to_string(),
    }
}

/// An official release's name: its newest candidate's ("1.87 RC 1"), or the version once it shipped.
pub fn official_name(version: &str, candidate: Option<(&str, i64)>) -> String {
    match candidate {
        Some((kind, n)) => format!("{version} {} {n}", kind_label(kind)),
        None => version.to_string(),
    }
}

fn kind_label(kind: &str) -> String {
    if kind.eq_ignore_ascii_case("rc") {
        "RC".into()
    } else {
        kind.to_lowercase()
    }
}

/// What a tag says: its channel, version and candidate.
#[derive(Debug, Clone, PartialEq)]
pub struct TagParts {
    pub channel: &'static str,
    pub version: String,
    pub kind: Option<String>,
    pub num: Option<i64>,
}

impl TagParts {
    fn from(channel: &'static str, c: &regex::Captures) -> Option<TagParts> {
        let version = c.name("version")?.as_str().to_string();
        let num = c.name("num").and_then(|m| m.as_str().parse().ok());
        let kind = c.name("kind").map(|m| m.as_str().to_string()).or_else(|| num.map(|_| "build".to_string()));
        Some(TagParts { channel, version, kind, num })
    }
}

fn stage_channel(stage: Option<&str>) -> Option<&'static str> {
    let Some(s) = stage else { return Some(OFFICIAL) };
    match s.to_lowercase().replace(['-', '_'], "").as_str() {
        "earlyaccess" | "ea" => Some(EARLY_ACCESS),
        "production" | "prod" | "release" | "official" => Some(OFFICIAL),
        "nightly" => Some(NIGHTLY),
        _ => None,
    }
}

/// The tag pattern's fixed start: `mobile_` of `mobile_*`.
fn fixed_part(pattern: &str) -> &str {
    &pattern[..pattern.find(['*', '?', '[']).unwrap_or(pattern.len())]
}

/// What the tag says under a line's patterns: its own early access and official ones first, then the
/// stage word after the tag pattern's fixed part. None for a tag on no channel.
pub fn parse_tag(tag: &str, pattern: &str, early_access: Option<&Regex>, official: Option<&Regex>) -> Option<TagParts> {
    for (re, channel) in [(early_access, EARLY_ACCESS), (official, OFFICIAL)] {
        if let Some(c) = re.and_then(|re| re.captures(tag)) {
            if let Some(p) = TagParts::from(channel, &c) {
                return Some(p);
            }
        }
    }
    let rest = tag.strip_prefix(fixed_part(pattern)).unwrap_or(tag);
    let c = DEFAULT_RE.captures(rest)?;
    TagParts::from(stage_channel(c.name("stage").map(|m| m.as_str()))?, &c)
}

fn clean_line_name(s: &str) -> Result<String> {
    let s = s.trim();
    if s.is_empty() || s.chars().count() > NAME_MAX || !NAME_RE.is_match(s) {
        return err(400, format!("A release line's name is letters, digits, dots, dashes or underscores, {NAME_MAX} at most (like mobile)."));
    }
    Ok(s.to_string())
}

/// A line's own pattern for a channel: a regex with a `version` group. Null, "", none or default: none.
fn clean_regex(v: &Value, what: &str) -> Result<Option<String>> {
    let s = match v {
        Value::Null => return Ok(None),
        Value::String(s) => s.trim(),
        _ => return err(400, format!("{what} is a regex with a version group, or default.")),
    };
    if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("default") {
        return Ok(None);
    }
    if s.chars().count() > REGEX_MAX {
        return err(400, format!("{what} is {REGEX_MAX} characters at most."));
    }
    let re = Regex::new(s).map_err(|e| ApiError::new(400, format!("{what} isn't a regex: {e}")))?;
    if !re.capture_names().any(|n| n == Some("version")) {
        return err(400, format!("{what} needs a (?P<version>…) group, and may have kind and num groups."));
    }
    Ok(Some(s.to_string()))
}

/// The tasks a line takes, from a body's `takes`: `product:<name>` or `area:<name>` each, or one of
/// those after `!` for tasks it skips; all or none for every task of the project.
fn clean_takes(app: &App, project: &str, v: Option<&Value>) -> Result<Vec<Value>> {
    let mut out: Vec<Value> = vec![];
    for t in str_list(v) {
        let t = t.trim();
        if t.eq_ignore_ascii_case("all") || t.eq_ignore_ascii_case("none") {
            continue;
        }
        let (skip, take) = match t.strip_prefix('!') {
            Some(rest) => (true, rest.trim()),
            None => (false, t),
        };
        let (by, name) = take.split_once(':').map(|(a, b)| (a.trim().to_lowercase(), b.trim())).unwrap_or_default();
        let name = match by.as_str() {
            "product" => crate::jira::clean_product(app, name)?,
            "area" => crate::areas::clean(app, project, &json!(name))?.as_str().map(str::to_string),
            _ => return err(400, format!("takes is product:<name> or area:<name>, or !area:<name> to skip, not {t:?}.")),
        };
        let Some(name) = name else { return err(400, format!("takes {t:?} names nothing.")) };
        let item = if skip { json!({"by": by, "name": name, "skip": true}) } else { json!({"by": by, "name": name}) };
        if !out.contains(&item) {
            out.push(item);
        }
    }
    Ok(out)
}

fn takes_text(takes: &[Value]) -> Vec<String> {
    takes
        .iter()
        .map(|t| format!("{}{}:{}", if t["skip"] == true { "!" } else { "" }, t["by"].as_str().unwrap_or(""), t["name"].as_str().unwrap_or("")))
        .collect()
}

/// SQL for the product a line reads for task `t` with its goal joined as `g`: the task's own (empty
/// for none), else its goal's. Selected `AS line_product` (the task's own `product` column is in `t.*`).
pub(crate) const TASK_PRODUCT: &str = "CASE WHEN t.product IS NULL THEN g.product ELSE NULLIF(t.product, '') END";

/// A task's own product from a body: `goal` or nothing for its goal's (null), `none` for none (empty),
/// else one of the products.
pub fn clean_task_product(app: &App, v: &Value) -> Result<Option<String>> {
    let s = match v {
        Value::Null => return Ok(None),
        v => v.as_str().map(str::trim).unwrap_or_default().to_string(),
    };
    if s.is_empty() || s.eq_ignore_ascii_case("goal") {
        return Ok(None);
    }
    if s.eq_ignore_ascii_case("none") {
        return Ok(Some(String::new()));
    }
    crate::jira::clean_product(app, &s).map(|p| Some(p.unwrap_or_default()))
}

/// Whether a line taking these takes a task with this product and area: one of its takes matches (or it
/// names none) and none of its skips does.
pub(crate) fn takes_task(takes: &[Value], product: Option<&str>, area: Option<&str>) -> bool {
    let matches = |t: &Value| {
        let want = t["name"].as_str().unwrap_or("");
        let have = match t["by"].as_str() {
            Some("product") => product,
            Some("area") => area,
            _ => None,
        };
        have.is_some_and(|h| h.eq_ignore_ascii_case(want))
    };
    let (skips, picks): (Vec<&Value>, Vec<&Value>) = takes.iter().partition(|t| t["skip"] == true);
    (picks.is_empty() || picks.iter().any(|t| matches(t))) && !skips.iter().any(|t| matches(t))
}

/// Drops the line's hold on tasks it no longer takes (their product, area or project changed), from
/// every channel's release. How many tasks left it.
pub(crate) fn prune(app: &App, line: &Row) -> Result<usize> {
    let takes = jloads_arr(line.s("takes"));
    let rows = app.db.q(
        &format!(
            "SELECT DISTINCT t.id, t.project, t.area, {TASK_PRODUCT} AS line_product FROM release_tasks rt JOIN tasks t ON t.id = rt.task_id
               LEFT JOIN goals g ON g.id = t.goal_id WHERE rt.line_id = ?"
        ),
        p![line.id()],
    )?;
    let gone: Vec<i64> = rows
        .iter()
        .filter(|t| t.s("project") != line.s("project") || !takes_task(&takes, t.s("line_product"), t.s("area")))
        .map(|t| t.id())
        .collect();
    for id in &gone {
        app.db.x("DELETE FROM release_tasks WHERE line_id = ? AND task_id = ?", p![line.id(), id])?;
    }
    Ok(gone.len())
}

/// Prunes each of the project's lines: after a task's or goal's product, area or project changed.
pub(crate) fn prune_project(app: &App, project: &str) -> Result<()> {
    for l in lines_of(app, project)? {
        prune(app, &l)?;
    }
    Ok(())
}

pub fn lines_of(app: &App, project: &str) -> Result<Vec<Row>> {
    app.db.q("SELECT * FROM release_lines WHERE project = ? ORDER BY id", p![project])
}

pub(crate) fn find(app: &App, project: &str, name: &str) -> Result<Row> {
    app.db
        .q1("SELECT * FROM release_lines WHERE project = ? AND name = ? COLLATE NOCASE", p![project, name.trim()])?
        .ok_or_else(|| ApiError::new(404, format!("{project} has no release line called {}. See them with: tb release line list", name.trim())))
}

pub fn line_name(app: &App, id: i64) -> Result<Option<String>> {
    Ok(app.db.q1("SELECT name FROM release_lines WHERE id = ?", p![id])?.map(|r| r.st("name")))
}

fn dict(app: &App, l: &Row) -> Result<Value> {
    let mut channels = serde_json::Map::new();
    for c in CHANNELS {
        let latest = app.db.q1("SELECT * FROM releases WHERE line_id = ? AND channel = ? ORDER BY COALESCE(made_at, '') DESC, id DESC LIMIT 1", p![l.id(), c])?;
        let n = app.db.count("SELECT COUNT(*) FROM releases WHERE line_id = ? AND channel = ?", p![l.id(), c])?;
        channels.insert(c.into(), json!({"releases": n, "latest": latest.map(|r| json!({"ref": rf("release", r.id()), "name": r.v("name"), "made_at": r.v("made_at")}))}));
    }
    Ok(json!({
        "name": l.v("name"), "project": l.v("project"), "tags": l.v("tags"),
        "takes": takes_text(&jloads_arr(l.s("takes"))), "early_access": l.v("early_access"), "official": l.v("official"),
        "nightly": l.v("nightly"), "nightly_window": l.v("nightly_window"), "nightly_by": l.v("nightly_by"), "channels": channels,
        "waiting_tags": app.db.count("SELECT COUNT(*) FROM line_tags WHERE line_id = ? AND scanned_at IS NULL", p![l.id()])?,
        "checked_at": l.v("checked_at"),
    }))
}

/// `GET /releases/lines`: the project's lines.
pub fn list(app: &App, project: &str) -> Result<Value> {
    let lines = lines_of(app, project)?.iter().map(|l| dict(app, l)).collect::<Result<Vec<_>>>()?;
    Ok(json!({"project": project, "lines": lines}))
}

/// `POST /releases/lines`: a new line, looked at on the board's next sweep.
pub fn add(app: &App, project: &str, body: &Value) -> Result<Value> {
    let name = clean_line_name(&body_str(body, "name"))?;
    if app.db.count("SELECT COUNT(*) FROM release_lines WHERE project = ? AND name = ? COLLATE NOCASE", p![project, name])? > 0 {
        return err(409, format!("{project} already has a release line called {name}."));
    }
    let Some(tags) = crate::release_tags::clean_pattern(&body_str(body, "tags"))? else {
        return err(400, "Say the line's tag pattern (--tags 'mobile_*').");
    };
    let takes = clean_takes(app, project, body.get("takes"))?;
    let ea = clean_regex(&body["early_access"], "early_access")?;
    let official = clean_regex(&body["official"], "official")?;
    let nightly = crate::release_stages::clean_source(&body["nightly"])?;
    let window = crate::release_stages::clean_window(&body["nightly_window"])?;
    let by = crate::release_stages::clean_by(&body["nightly_by"])?;
    let now = now_iso();
    let id = app.db.insert(
        "release_lines",
        fields!["project" => project, "name" => name, "tags" => tags, "takes" => jdumps(&json!(takes)),
                "early_access" => ea, "official" => official, "nightly" => nightly, "nightly_window" => window, "nightly_by" => by,
                "created_at" => now, "updated_at" => now],
    )?;
    dict(app, &app.db.q1("SELECT * FROM release_lines WHERE id = ?", p![id])?.unwrap())
}

/// `POST /releases/lines/<name>`: rename it or change what it reads. A new tag pattern, takes or channel
/// pattern drops what the line found, and the next sweep finds it again.
pub fn set(app: &App, project: &str, name: &str, body: &Value) -> Result<Value> {
    let l = find(app, project, name)?;
    let mut f = fields![];
    if body.get("rename").is_some_and(|v| !v.is_null()) {
        let to = clean_line_name(&body_str(body, "rename"))?;
        if app.db.count("SELECT COUNT(*) FROM release_lines WHERE project = ? AND name = ? COLLATE NOCASE AND id != ?", p![project, to, l.id()])? > 0 {
            return err(409, format!("{project} already has a release line called {to}."));
        }
        f.push(("name", json!(to)));
    }
    let mut again = false;
    if body.get("tags").is_some() {
        let Some(tags) = crate::release_tags::clean_pattern(&body_str(body, "tags"))? else {
            return err(400, "A release line needs a tag pattern (--tags 'mobile_*').");
        };
        again |= l.s("tags") != Some(tags.as_str());
        f.push(("tags", json!(tags)));
    }
    if body.get("takes").is_some() {
        let takes = jdumps(&json!(clean_takes(app, project, body.get("takes"))?));
        again |= l.st("takes") != takes;
        f.push(("takes", json!(takes)));
    }
    for k in ["early_access", "official"] {
        if body.get(k).is_some() {
            let re = clean_regex(&body[k], k)?;
            again |= l.s(k) != re.as_deref();
            f.push((k, json!(re)));
        }
    }
    if body.get("nightly").is_some() {
        let nightly = crate::release_stages::clean_source(&body["nightly"])?;
        if l.s("nightly") != nightly.as_deref() {
            crate::release_stages::drop_runs(app, l.id())?;
            f.push(("checked_at", Value::Null));
        }
        f.push(("nightly", json!(nightly)));
    }
    let mut refilter = false;
    if body.get("nightly_window").is_some() {
        let window = crate::release_stages::clean_window(&body["nightly_window"])?;
        refilter |= l.s("nightly_window") != window.as_deref();
        f.push(("nightly_window", json!(window)));
    }
    if body.get("nightly_by").is_some() {
        let by = crate::release_stages::clean_by(&body["nightly_by"])?;
        refilter |= l.s("nightly_by") != by.as_deref();
        f.push(("nightly_by", json!(by)));
    }
    if f.is_empty() {
        return err(400, "Say what to change: rename, tags, takes, early_access, official, nightly, nightly_window or nightly_by.");
    }
    if refilter {
        crate::release_stages::rederive(app, l.id())?;
        f.push(("checked_at", Value::Null));
    }
    if again {
        forget(app, l.id())?;
        f.push(("checked_at", Value::Null));
    }
    f.push(("updated_at", json!(now_iso())));
    app.db.update("release_lines", &json!(l.id()), f)?;
    dict(app, &app.db.q1("SELECT * FROM release_lines WHERE id = ?", p![l.id()])?.unwrap())
}

/// `POST /releases/lines/<name>/remove`: the line goes, and with it its releases.
pub fn remove(app: &App, project: &str, name: &str) -> Result<Value> {
    let l = find(app, project, name)?;
    forget(app, l.id())?;
    crate::release_stages::drop_runs(app, l.id())?;
    app.db.x("DELETE FROM release_lines WHERE id = ?", p![l.id()])?;
    Ok(json!({"project": project, "name": l.v("name"), "removed": true}))
}

/// Drops what the line found from tags: its releases, which tasks they hold, and its tags.
fn forget(app: &App, line: i64) -> Result<()> {
    app.db.x("DELETE FROM release_tasks WHERE line_id = ?", p![line])?;
    app.db.x("DELETE FROM releases WHERE line_id = ?", p![line])?;
    app.db.x("DELETE FROM line_tags WHERE line_id = ?", p![line])?;
    crate::release_stages::forget(app, line)
}

/// The releases a task is in, one per channel of each line it reached, and its furthest channel on each.
pub fn task_releases(app: &App, task_id: i64) -> Result<Vec<Value>> {
    let rows = app.db.q(
        "SELECT rt.line_id, rt.channel, rt.how, r.id AS rid, r.name AS rname, l.name AS lname FROM release_tasks rt
           JOIN releases r ON r.id = rt.release_id JOIN release_lines l ON l.id = rt.line_id
          WHERE rt.task_id = ? ORDER BY l.id",
        p![task_id],
    )?;
    let mut by: Vec<(String, Vec<&Row>)> = vec![];
    for r in &rows {
        match by.iter_mut().find(|(n, _)| *n == r.st("lname")) {
            Some((_, v)) => v.push(r),
            None => by.push((r.st("lname"), vec![r])),
        }
    }
    Ok(by
        .into_iter()
        .map(|(line, rs)| {
            let mut releases: Vec<Value> = rs
                .iter()
                .map(|r| json!({"channel": r.st("channel"), "release": rf("release", r.i("rid").unwrap_or(0)), "name": r.v("rname"), "how": r.v("how")}))
                .collect();
            releases.sort_by_key(|v| CHANNELS.iter().position(|c| v["channel"] == *c));
            let furthest = furthest(rs.iter().map(|r| r.s("channel").unwrap_or("")));
            json!({"line": line, "releases": releases, "furthest": furthest})
        })
        .collect())
}

/// Looks at each due line of each project with releases on. Outside a transaction: git may take a while.
pub fn sweep(app: &App) -> Result<()> {
    let lines = app.db.q("SELECT * FROM release_lines ORDER BY project, id", p![])?;
    crate::release_stages::reread_once(app)?;
    let mut fetched: HashSet<String> = HashSet::new();
    for l in lines {
        let project = l.st("project");
        if !crate::releases::on(app, &project) {
            continue;
        }
        let due = age_secs(l.s("checked_at")).is_none_or(|a| a >= EVERY_SECS);
        let behind = app.db.count("SELECT COUNT(*) FROM line_tags WHERE line_id = ? AND scanned_at IS NULL", p![l.id()])? > 0;
        if !due && !behind {
            continue;
        }
        // One fetch per project a sweep, but each due line reads its own nightly runs from the CI.
        let fetch = due && fetched.insert(project.clone());
        if let Err(e) = look_line(app, l.id(), fetch, due) {
            app.info(format!("release lines: {project}/{}: {e}", l.st("name")));
        }
    }
    Ok(())
}

/// One of the project's tags as git lists it.
struct Tag {
    name: String,
    sha: String,
    made_at: Option<String>,
}

fn list_tags(repo: &str, pattern: &str) -> Vec<Tag> {
    let fmt = "--format=%(refname:strip=2)%09%(creatordate:iso-strict)%09%(*objectname)%09%(objectname)";
    let out = git(repo, &["for-each-ref", "--sort=creatordate", fmt, &format!("refs/tags/{pattern}")], 15.0).unwrap_or_default();
    out.lines()
        .filter_map(|l| {
            let p: Vec<&str> = l.split('\t').collect();
            let name = p.first()?.trim().to_string();
            let sha = p.get(2).filter(|s| !s.is_empty()).or(p.get(3))?.trim().to_string();
            (!name.is_empty() && !sha.is_empty()).then(|| Tag { name, sha, made_at: p.get(1).and_then(|s| parse_iso(s)).map(iso) })
        })
        .collect()
}

/// Looks at one line's tags now: notes new ones and drops gone ones, then reads the history of the
/// `SCAN_MAX` newest tags not read yet, putting each in its release with the tasks it holds.
/// How many tags it read.
pub fn look(app: &App, line_id: i64, fetch: bool) -> Result<usize> {
    look_line(app, line_id, fetch, fetch)
}

/// [`look`], fetching the checkout when `fetch` and reading the line's nightly runs from its CI when `poll`
/// (once its tags are read).
pub fn look_line(app: &App, line_id: i64, fetch: bool, poll: bool) -> Result<usize> {
    let Some(l) = app.db.q1("SELECT * FROM release_lines WHERE id = ?", p![line_id])? else { return Ok(0) };
    let project = l.st("project");
    let Some(repo) = crate::projects::project_path(app, Some(&project))?.filter(|p| Path::new(p).is_dir()) else { return Ok(0) };
    app.db.tx(|| prune(app, &l))?;
    if fetch && has_origin(&repo) {
        let _ = git(&repo, &["fetch", "--quiet", "--tags", "origin"], 60.0);
    }
    let pattern = l.st("tags");
    let re = |k: &str| l.s(k).and_then(|s| Regex::new(s).ok());
    let (ea, official) = (re("early_access"), re("official"));
    let tags = list_tags(&repo, &pattern);
    app.db.tx(|| note_tags(app, line_id, &tags, &pattern, ea.as_ref(), official.as_ref()))?;

    let origin = git(&repo, &["remote", "get-url", "origin"], 5.0).and_then(|u| repo_slug(&u));
    // The newest unread tags, read oldest first among themselves. Tags of one date stay in one look, so
    // which of them holds a task first doesn't depend on where the batch ends.
    let todo = app.db.q(
        "SELECT * FROM line_tags WHERE line_id = ?1 AND scanned_at IS NULL AND COALESCE(made_at, '') >= COALESCE(
           (SELECT COALESCE(made_at, '') FROM line_tags WHERE line_id = ?1 AND scanned_at IS NULL ORDER BY 1 DESC LIMIT 1 OFFSET ?2), '')
          ORDER BY COALESCE(made_at, ''), id",
        p![line_id, SCAN_MAX - 1],
    )?;
    let takes = jloads_arr(l.s("takes"));
    for t in &todo {
        let Some(channel) = t.s("channel").and_then(|c| CHANNELS.iter().find(|x| **x == c).copied()) else {
            app.db.update("line_tags", &json!(t.id()), fields!["scanned_at" => now_iso()])?;
            continue;
        };
        // An official release dates from its version's first tag, read or not.
        let made_at = match channel {
            OFFICIAL => app.db.q1("SELECT MIN(made_at) AS first FROM line_tags WHERE line_id = ? AND channel = ? AND version = ?", p![line_id, channel, t.st("version")])?.map(|r| r.st("first")).unwrap_or_default(),
            _ => t.st("made_at"),
        };
        let tasks = candidates(app, &project, line_id, channel, &made_at, &takes, None)?;
        let held = holds(&repo, &t.st("sha"), &tasks, origin.as_deref(), true);
        app.db.tx(|| put_tag(app, &l, t, channel, &made_at, &held))?;
    }
    let left = app.db.count("SELECT COUNT(*) FROM line_tags WHERE line_id = ? AND scanned_at IS NULL", p![line_id])?;
    let mut runs = 0;
    if left == 0 {
        app.db.tx(|| tell(app, &l))?;
        // Nightly builds once the tags are read, so a task a tag already holds keeps out of them.
        if poll {
            crate::release_stages::poll(app, &l, &repo)?;
        }
        runs = crate::release_stages::scan(app, &l, &repo, origin.as_deref())?;
        app.db.update("release_lines", &json!(line_id), fields!["checked_at" => now_iso()])?;
    }
    Ok(todo.len() + runs)
}

/// Notes the line's new tags and drops those gone, with a release no tag holds any more.
fn note_tags(app: &App, line: i64, tags: &[Tag], pattern: &str, ea: Option<&Regex>, official: Option<&Regex>) -> Result<()> {
    let have: HashMap<String, i64> = app.db.q("SELECT id, tag FROM line_tags WHERE line_id = ?", p![line])?.iter().map(|r| (r.st("tag"), r.id())).collect();
    let now: HashSet<&str> = tags.iter().map(|t| t.name.as_str()).collect();
    for (tag, id) in &have {
        if !now.contains(tag.as_str()) {
            let rel = app.db.q1("SELECT release_id FROM line_tags WHERE id = ?", p![id])?.and_then(|r| r.i("release_id"));
            app.db.x("DELETE FROM line_tags WHERE id = ?", p![id])?;
            if let Some(rel) = rel {
                if app.db.count("SELECT COUNT(*) FROM line_tags WHERE release_id = ?", p![rel])? == 0 {
                    app.db.x("DELETE FROM release_tasks WHERE release_id = ?", p![rel])?;
                    app.db.x("DELETE FROM releases WHERE id = ?", p![rel])?;
                }
            }
        }
    }
    for t in tags.iter().filter(|t| !have.contains_key(&t.name)) {
        let parts = parse_tag(&t.name, pattern, ea, official);
        app.db.insert(
            "line_tags",
            fields!["line_id" => line, "tag" => t.name, "sha" => t.sha, "made_at" => t.made_at,
                    "channel" => parts.as_ref().map(|p| p.channel), "version" => parts.as_ref().map(|p| p.version.clone()),
                    "kind" => parts.as_ref().and_then(|p| p.kind.clone()), "num" => parts.as_ref().and_then(|p| p.num)],
        )?;
    }
    Ok(())
}

/// The project's tasks the line takes that may be in a release on the channel made at `made_at`: those
/// with a PR, ticket key or landed commit, and not yet in an earlier one on that channel. A release being
/// read again (`again`) doesn't count as an earlier one.
pub(crate) fn candidates(app: &App, project: &str, line: i64, channel: &str, made_at: &str, takes: &[Value], again: Option<i64>) -> Result<Vec<Row>> {
    let rows = app.db.q(
        &format!(
            "SELECT t.*, {TASK_PRODUCT} AS line_product FROM tasks t LEFT JOIN goals g ON g.id = t.goal_id
              WHERE t.project = ? AND COALESCE(t.lost, 0) = 0
                AND (t.pr_num IS NOT NULL OR COALESCE(t.pr_url, '') != '' OR COALESCE(t.jira_key, '') != '' OR COALESCE(t.landed, '') != '')
                AND NOT EXISTS (SELECT 1 FROM release_tasks rt JOIN releases r ON r.id = rt.release_id
                                 WHERE rt.task_id = t.id AND rt.line_id = ? AND rt.channel = ? AND COALESCE(r.made_at, '') <= ? AND r.id != ?)"
        ),
        p![project, line, channel, made_at, again.unwrap_or(0)],
    )?;
    Ok(rows.into_iter().filter(|t| takes_task(takes, t.s("line_product"), t.s("area"))).collect())
}

/// A commit may be dated this far after a later commit whose history has it (clocks disagree).
const SKEW_SECS: i64 = 86_400;

/// Whether the task's PR is still open: its work is on a branch, in no build yet.
fn open_pr(t: &Row) -> bool {
    pr_number(t).is_some() && t.s("pr_phase") != Some("merged")
}

/// The task's PR number when the PR is in this repository (or either side doesn't say).
fn pr_here(t: &Row, origin: Option<&str>) -> Option<i64> {
    pr_number(t).filter(|_| match (origin, t.s("pr_url").and_then(repo_slug)) {
        (Some(o), Some(r)) => o == r,
        _ => true,
    })
}

/// A commit's hash and commit time, when the checkout has it.
fn commit_at(repo: &str, rev: &str) -> Option<(String, i64)> {
    let out = git(repo, &["log", "-1", "--format=%H%x1f%ct", &format!("{rev}^{{commit}}")], 5.0)?;
    let (h, at) = out.trim().split_once('\x1f')?;
    Some((h.to_string(), at.trim().parse().ok()?))
}

/// The commit that brought each task's work into the default branch, with its commit time: the oldest
/// there whose subject names the task's PR (a merge, squash or rebase merge says "pull request #12" or
/// "(#12)"), else the commit the task landed in.
pub(crate) fn merge_commits(repo: &str, tasks: &[Row], origin: Option<&str>) -> HashMap<i64, (String, i64)> {
    let mut out = HashMap::new();
    let with_pr: Vec<(&Row, i64)> = tasks.iter().filter_map(|t| pr_here(t, origin).map(|n| (t, n))).collect();
    if !with_pr.is_empty() {
        let base = crate::release_tags::default_ref(repo, has_origin(repo)).unwrap_or_else(|| "HEAD".into());
        let mut args = vec!["log".to_string(), base, "--format=%H%x1f%ct%x1f%s".to_string()];
        // A PR merges after its task was made, so the log only needs the commits since the oldest one.
        let since = with_pr.iter().filter_map(|(t, _)| t.s("created_at").and_then(parse_iso)).fold(f64::MAX, f64::min);
        if since < f64::MAX {
            args.push(format!("--since={}", iso(since - SKEW_SECS as f64)));
        }
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let mut merged: HashMap<i64, (String, i64)> = HashMap::new();
        // Newest first: the last one naming a PR is the oldest, the merge itself rather than a revert.
        for line in git(repo, &args, 60.0).unwrap_or_default().lines() {
            let mut f = line.splitn(3, '\x1f');
            let (Some(h), Some(at), Some(subject)) = (f.next(), f.next(), f.next()) else { continue };
            let Ok(at) = at.trim().parse::<i64>() else { continue };
            for c in PR_RE.captures_iter(subject) {
                if let Some(n) = c.get(1).or(c.get(2)).and_then(|m| m.as_str().parse::<i64>().ok()) {
                    merged.insert(n, (h.trim().to_string(), at));
                }
            }
        }
        for (t, n) in with_pr {
            if let Some(m) = merged.get(&n) {
                out.insert(t.id(), m.clone());
            }
        }
    }
    for t in tasks {
        if out.contains_key(&t.id()) {
            continue;
        }
        let landed = t.s("landed").map(str::trim).filter(|s| s.len() >= 7 && s.chars().all(|c| c.is_ascii_hexdigit()));
        if let Some(m) = landed.and_then(|l| commit_at(repo, l)) {
            out.insert(t.id(), m);
        }
    }
    out
}

/// The tasks whose merged work the commit's history holds, and how. `commit` when the commit that merged
/// the task's PR into the default branch, or the one it landed in, is an ancestor of it (`git merge-base
/// --is-ancestor`), so work on an open branch is in no build and work merged long ago is in every later
/// one. With `cherry_picks` (a tag, which may sit on a release branch), also `commit` when a commit
/// there merged the PR, and `key` when a message there names the task's ticket key, unless its PR is
/// still open.
pub(crate) fn holds(repo: &str, sha: &str, tasks: &[Row], origin: Option<&str>, cherry_picks: bool) -> Vec<(i64, &'static str)> {
    if tasks.is_empty() {
        return vec![];
    }
    let built_at = commit_at(repo, sha).map(|c| c.1);
    let merges = merge_commits(repo, tasks, origin);
    let mut held: Vec<(i64, &'static str)> = tasks
        .iter()
        .filter(|t| {
            merges.get(&t.id()).is_some_and(|(m, at)| {
                // Merged after the build: not in it, without asking git.
                built_at.is_none_or(|b| *at <= b + SKEW_SECS) && git(repo, &["merge-base", "--is-ancestor", m, sha], 10.0).is_some()
            })
        })
        .map(|t| (t.id(), "commit"))
        .collect();
    let rest: Vec<&Row> = tasks.iter().filter(|t| !held.iter().any(|h| h.0 == t.id())).collect();
    if !cherry_picks || rest.is_empty() {
        return held;
    }
    let mut args = vec!["log".to_string(), sha.to_string(), "--format=%H%x1f%B%x1e".to_string()];
    let since = rest.iter().filter_map(|t| t.s("created_at").and_then(parse_iso)).fold(f64::MAX, f64::min);
    if since < f64::MAX {
        args.push(format!("--since={}", iso(since - SKEW_SECS as f64)));
    }
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let log = git(repo, &args, 60.0).unwrap_or_default();
    let (mut prs, mut keys) = (HashSet::new(), HashSet::new());
    for c in log.split('\x1e') {
        let Some((_, msg)) = c.trim_start().split_once('\x1f') else { continue };
        let subject = msg.lines().next().unwrap_or("");
        for m in PR_RE.captures_iter(subject) {
            if let Some(n) = m.get(1).or(m.get(2)).and_then(|m| m.as_str().parse::<i64>().ok()) {
                prs.insert(n);
            }
        }
        for m in KEY_RE.captures_iter(msg) {
            keys.insert(m[1].to_uppercase());
        }
    }
    for t in rest {
        if pr_here(t, origin).is_some_and(|n| prs.contains(&n)) {
            held.push((t.id(), "commit"));
            continue;
        }
        let key = t.s("jira_key").map(|k| k.trim().to_uppercase()).filter(|k| !k.is_empty());
        if !open_pr(t) && key.is_some_and(|k| keys.contains(&k)) {
            held.push((t.id(), "key"));
        }
    }
    held
}

/// Puts a read tag in its release, making it first, and the tasks it holds in that release unless they're
/// in an earlier one on the channel.
fn put_tag(app: &App, l: &Row, t: &Row, channel: &'static str, first_at: &str, held: &[(i64, &str)]) -> Result<()> {
    let line = l.id();
    let version = t.st("version");
    let made_at = Some(first_at).filter(|m| !m.is_empty());
    let existing = match channel {
        OFFICIAL => app.db.q1("SELECT * FROM releases WHERE line_id = ? AND channel = ? AND version = ?", p![line, channel, version])?,
        _ => None,
    };
    let rid = match existing {
        Some(r) => {
            if made_at.is_some_and(|m| r.s("made_at").is_none_or(|have| m < have)) {
                app.db.update("releases", &json!(r.id()), fields!["made_at" => made_at])?;
            }
            r.id()
        }
        None => {
            let name = early_access_name(&version, t.s("kind"), t.i("num"));
            app.db.insert(
                "releases",
                fields!["project" => l.st("project"), "name" => name, "line_id" => line, "channel" => channel, "version" => version,
                        "made_at" => made_at, "source" => "tag", "cut_by" => board::BOARD, "updated_at" => now_iso()],
            )?
        }
    };
    app.db.update("line_tags", &json!(t.id()), fields!["release_id" => rid, "scanned_at" => now_iso()])?;
    if channel == OFFICIAL {
        name_official(app, rid, &version)?;
    }
    let rel = app.db.q1("SELECT * FROM releases WHERE id = ?", p![rid])?.unwrap();
    for (task, how) in held {
        let had = app.db.q1(
            "SELECT rt.release_id, r.made_at FROM release_tasks rt JOIN releases r ON r.id = rt.release_id WHERE rt.task_id = ? AND rt.line_id = ? AND rt.channel = ?",
            p![task, line, channel],
        )?;
        match had {
            None => {
                app.db.insert("release_tasks", fields!["task_id" => task, "line_id" => line, "channel" => channel, "release_id" => rid, "how" => how, "at" => now_iso(), "untold" => 1])?;
            }
            Some(h) if h.i("release_id") != Some(rid) && rel.s("made_at").is_some_and(|m| h.s("made_at").is_none_or(|have| m < have)) => {
                app.db.x("UPDATE release_tasks SET release_id = ?, how = ?, at = ? WHERE task_id = ? AND line_id = ? AND channel = ?", p![rid, how, now_iso(), task, line, channel])?;
            }
            Some(_) => {}
        }
    }
    Ok(())
}

/// Says on each task newly in a release which one, once every tag is read: until then an older tag may
/// still move it to an earlier one.
fn tell(app: &App, l: &Row) -> Result<()> {
    let rows = app.db.q(
        "SELECT rt.task_id, rt.channel, r.id AS rid, r.name AS rname FROM release_tasks rt JOIN releases r ON r.id = rt.release_id
          WHERE rt.line_id = ? AND rt.untold = 1 ORDER BY r.made_at, r.id, rt.task_id",
        p![l.id()],
    )?;
    for t in &rows {
        let text = format!("In {} {} ({}) of {}", channel_label(&t.st("channel")), t.st("rname"), rf("release", t.i("rid").unwrap_or(0)), l.st("name"));
        board::log_event(app, t.i("task_id").unwrap_or(0), board::BOARD, "release", &text)?;
    }
    app.db.x("UPDATE release_tasks SET untold = NULL WHERE line_id = ?", p![l.id()])?;
    Ok(())
}

/// An official release's name from its tags: the version once a tag with no candidate shipped it, else
/// its newest candidate's.
fn name_official(app: &App, rid: i64, version: &str) -> Result<()> {
    let tags = app.db.q("SELECT kind, num FROM line_tags WHERE release_id = ?", p![rid])?;
    let shipped = tags.iter().any(|t| t.i("num").is_none());
    let newest = tags.iter().filter_map(|t| t.i("num").map(|n| (t.st("kind"), n))).max_by_key(|(_, n)| *n);
    let name = if shipped { official_name(version, None) } else { official_name(version, newest.as_ref().map(|(k, n)| (k.as_str(), *n))) };
    app.db.update("releases", &json!(rid), fields!["name" => name, "shipped" => shipped as i64, "updated_at" => now_iso()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parts(tag: &str, pattern: &str) -> Option<(String, String, Option<String>, Option<i64>)> {
        parse_tag(tag, pattern, None, None).map(|p| (p.channel.to_string(), p.version, p.kind, p.num))
    }

    #[test]
    fn tags_name_their_channel_and_build() {
        assert_eq!(parts("app_earlyaccess_2.76-build.2", "app_*"), Some(("early_access".into(), "2.76".into(), Some("build".into()), Some(2))));
        assert_eq!(parts("app_production_2.76-RC.1", "app_*"), Some(("official".into(), "2.76".into(), Some("RC".into()), Some(1))));
        assert_eq!(parts("mobile_production_1.87", "mobile_*"), Some(("official".into(), "1.87".into(), None, None)));
        assert_eq!(parts("v1.4.0", "v*"), Some(("official".into(), "1.4.0".into(), None, None)));
        assert_eq!(parts("release/early-access-3.1", "release/*"), Some(("early_access".into(), "3.1".into(), None, None)));
        assert_eq!(parts("app_staging_2.76", "app_*"), None, "a stage on no channel");
        assert_eq!(parts("app_notes", "app_*"), None);
    }

    #[test]
    fn a_lines_own_patterns_come_first() {
        let ea = Regex::new(r"^m-beta-(?P<version>[\d.]+)\+(?P<num>\d+)$").unwrap();
        let p = parse_tag("m-beta-1.9+4", "m-*", Some(&ea), None).unwrap();
        assert_eq!((p.channel, p.version.as_str(), p.kind.as_deref(), p.num), (EARLY_ACCESS, "1.9", Some("build"), Some(4)));
        assert!(clean_regex(&json!("^x-(?P<v>.*)$"), "official").is_err(), "needs a version group");
        assert!(clean_regex(&json!("(unclosed"), "official").is_err());
        assert_eq!(clean_regex(&json!("default"), "official").unwrap(), None);
    }

    #[test]
    fn channels_name_their_releases() {
        assert_eq!(early_access_name("1.88", Some("build"), Some(3)), "1.88 build 3");
        assert_eq!(official_name("1.87", Some(("rc", 1))), "1.87 RC 1");
        assert_eq!(official_name("1.87", None), "1.87");
        assert_eq!(furthest(["nightly", "official", "early_access"]), Some(OFFICIAL));
        assert_eq!(furthest(["nightly"]), Some(NIGHTLY));
        assert_eq!(clean_channel("Early access").unwrap(), EARLY_ACCESS);
    }

    #[test]
    fn keys_match_whole_keys() {
        let keys: Vec<String> = KEY_RE.captures_iter("fix: KEY-123 and abc-9, not KEY-1234x").map(|c| c[1].to_uppercase()).collect();
        assert_eq!(keys, vec!["KEY-123", "ABC-9"]);
    }

    #[test]
    fn lines_take_by_product_or_area() {
        let takes = vec![json!({"by": "product", "name": "Mobile"}), json!({"by": "area", "name": "Quill"})];
        assert!(takes_task(&takes, Some("mobile"), None));
        assert!(takes_task(&takes, None, Some("Quill")));
        assert!(!takes_task(&takes, Some("Desktop"), Some("Art")));
        assert!(takes_task(&[], None, None));
    }

    #[test]
    fn a_skip_keeps_out_what_the_takes_would_take() {
        let skip = json!({"by": "area", "name": "Tooling", "skip": true});
        let takes = vec![json!({"by": "product", "name": "Mobile"}), skip.clone()];
        assert!(takes_task(&takes, Some("Mobile"), Some("Screens")));
        assert!(!takes_task(&takes, Some("Mobile"), Some("tooling")));
        assert!(!takes_task(&takes, None, Some("Screens")));
        assert!(takes_task(std::slice::from_ref(&skip), None, None), "only skips: every task but those");
        assert!(!takes_task(&[skip], None, Some("Tooling")));
    }
}

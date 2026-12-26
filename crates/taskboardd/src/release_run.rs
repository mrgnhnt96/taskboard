//! The CI run a release started. Once the board records a release of a GitHub project, whether `tb
//! release cut`, a pending cut or a release tag cut it, it looks for the run its tag started for a few
//! minutes and keeps the run's job page on the release: `tb release cut` prints it and `tb release show`
//! lists it. A project off GitHub, or a release whose tag starts no run, has none. A run started by hand
//! (`gh workflow run`, whose branch is the one it ran from) is the tag's when its title names the tag.
//!
//! A GitHub project's release also keeps its release page (`…/releases/tag/<tag>`), which `tb release
//! cut`, `status` and `show` print with the run. Its tag is the one the release really got, which may
//! not be its name (a release 0.18.0 tagged v0.18.0): the board looks it up in the checkout's git, and
//! without it there goes by the project's tag format (`tb project set --release-tag-format v{version}`),
//! its `--release-tags` pattern, or how its newest tag is named.

use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use serde_json::{json, Value};

use crate::app::App;
use crate::util::*;
use crate::{fields, p};

pub const ADDED: &[(&str, &str, &str)] = &[
    ("releases", "run_url", "TEXT"),
    ("releases", "run_dir", "TEXT"),
    ("releases", "run_since", "TEXT"),
    ("releases", "page_url", "TEXT"),
    ("releases", "tag", "TEXT"),
];

/// `tb project set --release-tag-format`: name → how its release tags are named, `{version}` standing
/// for the release's name without its `v` (`v{version}`).
const FORMAT_SETTING: &str = "project_release_tag_format";
const FORMAT_MAX: usize = 100;
/// Set once the links recorded before releases kept their tag have been looked at.
const PAGES_FIXED: &str = "release_pages_tagged";

/// How long after the cut the board keeps looking for the run.
pub const LOOK_SECS: f64 = 300.0;
/// A run made a little before the board's `since` still counts: the clocks may be apart.
const SLACK_SECS: f64 = 10.0;

static LOOKING: AtomicBool = AtomicBool::new(false);

fn formats(app: &App) -> Result<Row> {
    Ok(jloads_obj(app.db.get_setting(FORMAT_SETTING)?.as_deref()))
}

/// How the project's release tags are named, if it says.
pub fn tag_format(app: &App, project: &str) -> Result<Option<String>> {
    Ok(formats(app)?.get(project).and_then(|v| v.as_str()).map(str::to_string))
}

/// Sets a project's tag format from a body's `release_tag_format` (null, "", "none" or "default": none),
/// then mends its releases' links by it. False when the body doesn't name it.
pub fn set_tag_format(app: &App, project: &str, body: &Value) -> Result<bool> {
    let Some(v) = body.get("release_tag_format") else { return Ok(false) };
    let bad = || err(400, "release_tag_format is a tag name with {version} in it, like v{version}, or none.");
    let to = match v {
        Value::Null => None,
        Value::String(s) => {
            let s = s.trim();
            if s.is_empty() || s.eq_ignore_ascii_case("none") || s.eq_ignore_ascii_case("default") {
                None
            } else if !s.contains("{version}") || s.chars().count() > FORMAT_MAX || s.chars().any(char::is_whitespace) || s.starts_with('-') || s.contains("..") {
                return bad();
            } else {
                Some(s.trim_start_matches("refs/tags/").to_string())
            }
        }
        _ => return bad(),
    };
    let mut all = formats(app)?;
    match to {
        Some(f) => all.insert(project.into(), json!(f)),
        None => all.remove(project),
    };
    app.db.set_setting(FORMAT_SETTING, Some(&jdumps(&Value::Object(all))))?;
    fix_pages(app, Some(project))?;
    Ok(true)
}

/// A release's version: its name without a `v` before a digit.
fn version(name: &str) -> &str {
    match name.strip_prefix(['v', 'V']) {
        Some(rest) if rest.starts_with(|c: char| c.is_ascii_digit()) => rest,
        _ => name,
    }
}

/// What a `--release-tags` pattern's tags start with: `v` of `v*`.
fn pattern_prefix(pattern: Option<&str>) -> Option<&str> {
    pattern?.strip_suffix('*').filter(|p| !p.is_empty() && !p.contains(['*', '?', '[']))
}

/// Whether the tag ends with the version, as a whole: `app-v1.2` and `v1.2` with 1.2, not `11.2`.
fn ends_with_version(tag: &str, version: &str) -> bool {
    tag.strip_suffix(version).is_some_and(|before| match before.chars().last() {
        None => true,
        Some(c) => matches!(c, 'v' | 'V') || !(c.is_ascii_alphanumeric() || c == '.'),
    })
}

/// The tag the release `name` got, of the repository's `tags` and the ones on the release commit
/// (`at_head`): the name, its tag format's or `--release-tags` pattern's tag, `v` and its version, or its
/// version, the first that's a tag; else a tag on the release commit that ends with its version.
fn found_tag(name: &str, tags: &[String], at_head: &[String], format: Option<&str>, pattern: Option<&str>) -> Option<String> {
    let v = version(name);
    let mut tried = vec![name.to_string()];
    tried.extend(format.map(|f| f.replace("{version}", v)));
    tried.extend(pattern_prefix(pattern).filter(|p| !name.starts_with(p)).map(|p| format!("{p}{name}")));
    tried.extend([format!("v{v}"), v.to_string()]);
    tried.into_iter().find(|t| tags.contains(t)).or_else(|| at_head.iter().find(|t| ends_with_version(t, v)).cloned())
}

/// The tag the release `name` got (`found_tag`), else what it would be: by the project's tag format, its
/// `--release-tags` pattern, or how the newest of `tags` is named (`v1.2` before `1.3`: `v1.3`), else its name.
fn tag_of(name: &str, tags: &[String], at_head: &[String], format: Option<&str>, pattern: Option<&str>) -> String {
    if let Some(t) = found_tag(name, tags, at_head, format, pattern) {
        return t;
    }
    let v = version(name);
    if let Some(f) = format {
        return f.replace("{version}", v);
    }
    if let Some(p) = pattern_prefix(pattern).filter(|p| !name.starts_with(p)) {
        return format!("{p}{name}");
    }
    let newest_has_v = tags.first().is_some_and(|t| t.strip_prefix('v').is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit())));
    if v == name && newest_has_v && name.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("v{v}");
    }
    name.to_string()
}

/// The repository's tags, newest first.
fn tags(dir: &str) -> Vec<String> {
    let out = crate::release_tags::git(dir, &["tag", "--list", "--sort=-creatordate"], 10.0).unwrap_or_default();
    out.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect()
}

/// The checkout's origin URL when it's on GitHub, the one host whose runs the board can look up.
fn github_origin(dir: &str) -> Option<String> {
    let git = crate::proc::which("git")?;
    let args: Vec<String> = ["-C", dir, "remote", "get-url", "origin"].iter().map(|a| a.to_string()).collect();
    let o = crate::proc::run(&git, &args, None, 5.0).ok().filter(|o| o.code == Some(0))?;
    Some(o.stdout.trim().to_string()).filter(|u| u.contains("github.com"))
}

/// The GitHub release page of the tag `name` in the repository at `origin`.
fn page_url(origin: &str, name: &str) -> Option<String> {
    let path = origin.trim().trim_end_matches('/').trim_end_matches(".git");
    let path = path.rsplit_once("github.com").map(|(_, p)| p.trim_start_matches([':', '/']))?;
    let mut parts = path.split('/').filter(|s| !s.is_empty());
    let (owner, repo) = (parts.next()?, parts.next()?);
    Some(format!("https://github.com/{owner}/{repo}/releases/tag/{name}"))
}

/// Has the board look for the release's run in `dir`: one the tag started since `since`, or with no
/// `since` (the tag was pushed before the board heard of it), the tag's newest. Keeps its release page too.
pub fn track(app: &App, id: i64, dir: Option<&str>, since: Option<f64>) -> Result<()> {
    let Some(dir) = dir.filter(|d| Path::new(d).is_dir()) else { return Ok(()) };
    let Some(origin) = github_origin(dir) else { return Ok(()) };
    let Some(r) = app.db.q1("SELECT name, project FROM releases WHERE id = ?", p![id])? else { return Ok(()) };
    let (name, project) = (r.st("name"), r.st("project"));
    if name.is_empty() {
        return Ok(());
    }
    let at_head = crate::release_tags::git(dir, &["tag", "--points-at", "HEAD"], 5.0).unwrap_or_default();
    let at_head: Vec<String> = at_head.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
    let format = tag_format(app, &project)?;
    let pattern = crate::release_tags::pattern(app, &project)?;
    let tag = tag_of(&name, &tags(dir), &at_head, format.as_deref(), pattern.as_deref());
    let page = page_url(&origin, &tag);
    app.db.update("releases", &json!(id), fields!["run_dir" => dir, "run_since" => since.map(iso), "page_url" => page, "tag" => tag])?;
    Ok(())
}

/// Mends the release pages recorded under the wrong tag: those of releases recorded before they kept
/// their tag, once, or with `project`, that project's after its tag format changed. A release moves to
/// the tag its project's checkout has for it, else to its tag format's; with neither it stays as it was.
pub fn fix_pages(app: &App, project: Option<&str>) -> Result<()> {
    let rows = match project {
        Some(p) => app.db.q("SELECT id, project, name, page_url FROM releases WHERE project = ? AND page_url IS NOT NULL", p![p])?,
        None => app.db.q("SELECT id, project, name, page_url FROM releases WHERE page_url IS NOT NULL AND tag IS NULL", p![])?,
    };
    let mut by_project: std::collections::BTreeMap<String, Vec<crate::util::Row>> = Default::default();
    for r in rows {
        by_project.entry(r.st("project")).or_default().push(r);
    }
    for (project, rows) in by_project {
        let dir = crate::projects::project_path(app, Some(&project))?.filter(|d| Path::new(d).is_dir());
        let tags = dir.as_deref().map(tags).unwrap_or_default();
        let format = tag_format(app, &project)?;
        let pattern = crate::release_tags::pattern(app, &project)?;
        for r in rows {
            let name = r.st("name");
            let Some(tag) = found_tag(&name, &tags, &[], format.as_deref(), pattern.as_deref()).or_else(|| format.as_ref().map(|f| f.replace("{version}", version(&name)))) else { continue };
            let Some((base, _)) = r.st("page_url").rsplit_once("/releases/tag/").map(|(b, t)| (b.to_string(), t.to_string())) else { continue };
            app.db.update("releases", &json!(r.id()), fields!["page_url" => format!("{base}/releases/tag/{tag}"), "tag" => tag])?;
        }
    }
    Ok(())
}

/// Whether the board is still looking for the release's run.
pub fn looking(r: &crate::util::Row) -> bool {
    r.s("run_url").is_none()
        && r.s("run_dir").is_some()
        && r.s("failed_at").is_none()
        && r.s("cut_at").and_then(parse_iso).is_some_and(|at| now_ts() - at < LOOK_SECS)
}

pub(crate) fn gh(app: &App, dir: &str, args: &[&str]) -> Option<Value> {
    let gh = crate::proc::which(&app.cfg.pr.gh)?;
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    let o = crate::proc::run_with(&gh, &args, Some(Path::new(dir)), 20.0, &crate::accounts::gh_env(&app.cfg), None).ok()?;
    if o.code != Some(0) {
        return None;
    }
    serde_json::from_str(&o.stdout).ok()
}

/// Whether the run is the tag's: one the tag's push started (its branch is the tag), or one started by hand
/// whose title names the tag (`run-name: Release ${{ inputs.tag }}`).
fn tag_run(r: &Value, tag: &str) -> bool {
    r["headBranch"] == tag
        || r["displayTitle"].as_str().is_some_and(|t| t.split(|c: char| c.is_whitespace() || matches!(c, '(' | ')' | '[' | ']' | ',' | ':')).any(|w| w == tag))
}

/// Of `gh run list`'s runs, newest first, the newest the tag started since `since`: its id and page.
fn pick(runs: &Value, tag: &str, since: Option<f64>) -> Option<(i64, String)> {
    runs.as_array()?
        .iter()
        .filter(|r| tag_run(r, tag))
        .filter(|r| since.is_none_or(|s| r["createdAt"].as_str().and_then(parse_iso).is_some_and(|at| at >= s - SLACK_SECS)))
        .find_map(|r| Some((r["databaseId"].as_i64()?, r["url"].as_str().unwrap_or_default().to_string())))
}

/// A run's page for the release: its job's, which shows when the build is done, unless it has several
/// (one per platform), which only the run's own page shows together.
fn page(run: &str, jobs: &Value) -> Option<String> {
    let job = jobs.as_array().filter(|j| j.len() == 1).and_then(|j| j[0]["url"].as_str());
    job.filter(|u| !u.is_empty()).or(Some(run).filter(|u| !u.is_empty())).map(str::to_string)
}

/// The release's run ([`page`]).
fn find(app: &App, r: &crate::util::Row) -> Option<String> {
    let (dir, tag) = (r.s("run_dir")?, r.s("tag").map(str::to_string).unwrap_or_else(|| r.st("name")));
    // Not `--branch <tag>`: a run started by hand ran from a branch, so only its title names the tag.
    let runs = gh(app, dir, &["run", "list", "--limit", "30", "--json", "databaseId,createdAt,headBranch,displayTitle,url"])?;
    let (id, url) = pick(&runs, &tag, r.s("run_since").and_then(parse_iso))?;
    let jobs = gh(app, dir, &["run", "view", &id.to_string(), "--json", "jobs"]).unwrap_or_default();
    page(&url, &jobs["jobs"])
}

/// The runner's step: looks for the runs of the releases the board is still looking for, on one thread
/// of its own so gh doesn't hold up the board.
pub fn sweep(app: &Arc<App>) -> Result<()> {
    if app.db.get_setting(PAGES_FIXED)?.is_none() {
        app.db.tx(|| {
            fix_pages(app, None)?;
            app.db.set_setting(PAGES_FIXED, Some(&now_iso()))
        })?;
    }
    let since = iso(now_ts() - LOOK_SECS);
    let rows = app.db.q("SELECT * FROM releases WHERE run_url IS NULL AND run_dir IS NOT NULL AND failed_at IS NULL AND cut_at >= ?", p![since])?;
    let rows: Vec<_> = rows.into_iter().filter(looking).collect();
    if rows.is_empty() || LOOKING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let app = Arc::clone(app);
    std::thread::spawn(move || {
        for r in rows {
            if let Some(url) = find(&app, &r) {
                app.info(format!("release run: {} {}: {url}", r.st("project"), r.st("name")));
                if let Err(e) = app.db.update("releases", &json!(r.id()), fields!["run_url" => url]) {
                    app.info(format!("release run: {e}"));
                }
            }
        }
        LOOKING.store(false, Ordering::SeqCst);
    });
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_run_the_tag_started_since_the_push_is_picked() {
        let runs = json!([
            {"databaseId": 4, "headBranch": "main", "createdAt": "2026-10-20T10:05:00Z", "url": "u4"},
            {"databaseId": 3, "headBranch": "v2", "createdAt": "2026-10-20T10:04:00Z", "url": "u3"},
            {"databaseId": 2, "headBranch": "v2", "createdAt": "2026-10-20T10:03:00Z", "url": "u2"},
            {"databaseId": 1, "headBranch": "v2", "createdAt": "2026-10-19T10:00:00Z", "url": "u1"},
        ]);
        let since = parse_iso("2026-10-20T10:00:00Z");
        assert_eq!(pick(&runs, "v2", since), Some((3, "u3".into())));
        assert_eq!(pick(&runs, "v2", None), Some((3, "u3".into())));
        assert_eq!(pick(&runs, "v3", None), None, "another tag's runs aren't the release's");
        assert_eq!(pick(&runs, "v2", parse_iso("2026-10-21T00:00:00Z")), None, "a run from before the push is an older release's");
    }

    #[test]
    fn a_run_started_by_hand_is_the_tags_when_its_title_names_it() {
        let runs = json!([
            {"databaseId": 7, "headBranch": "main", "displayTitle": "Release v1.0.0-beta.10", "createdAt": "2026-10-20T10:06:00Z", "url": "u7"},
            {"databaseId": 6, "headBranch": "main", "displayTitle": "Release v1.0.0-beta.1", "createdAt": "2026-10-20T10:05:00Z", "url": "u6"},
            {"databaseId": 5, "headBranch": "main", "displayTitle": "Release", "createdAt": "2026-10-20T10:04:00Z", "url": "u5"},
        ]);
        assert_eq!(pick(&runs, "v1.0.0-beta.1", None), Some((6, "u6".into())), "beta.10's run isn't beta.1's");
        assert_eq!(pick(&runs, "v1.0.0-beta.2", None), None, "an untitled run started by hand names no tag");
    }

    fn strs(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn a_run_of_one_job_opens_that_job_and_of_several_the_run() {
        let (mac, win) = (json!({"url": "run/1/job/2"}), json!({"url": "run/1/job/3"}));
        assert_eq!(page("run/1", &json!([mac])).as_deref(), Some("run/1/job/2"));
        assert_eq!(page("run/1", &json!([mac, win])).as_deref(), Some("run/1"));
        assert_eq!(page("run/1", &Value::Null).as_deref(), Some("run/1"));
        assert_eq!(page("", &Value::Null), None);
    }

    #[test]
    fn a_release_links_the_tag_it_really_got() {
        let tags = strs(&["v0.18.0", "v0.17.0"]);
        assert_eq!(tag_of("0.18.0", &tags, &[], None, None), "v0.18.0", "the script tagged v<version>");
        assert_eq!(tag_of("v0.18.0", &tags, &[], None, None), "v0.18.0");
        assert_eq!(tag_of("0.17.0", &strs(&["0.17.0", "v0.17.0"]), &[], None, None), "0.17.0", "the name itself first");
        assert_eq!(tag_of("v2.0", &strs(&["2.0"]), &[], None, None), "2.0");
        assert_eq!(tag_of("1.2", &strs(&["app-1.2"]), &[], Some("app-{version}"), None), "app-1.2");
        assert_eq!(tag_of("1.2", &[], &strs(&["other", "app-v1.2"]), None, None), "app-v1.2", "a tag on the release commit");
        assert_eq!(tag_of("1.2", &[], &strs(&["11.2"]), None, None), "1.2", "11.2 isn't 1.2's");
    }

    #[test]
    fn without_the_tag_the_project_says_how_it_tags() {
        assert_eq!(tag_of("0.19.0", &[], &[], Some("v{version}"), None), "v0.19.0");
        assert_eq!(tag_of("v0.19.0", &[], &[], Some("v{version}"), None), "v0.19.0");
        assert_eq!(tag_of("0.19.0", &[], &[], None, Some("v*")), "v0.19.0");
        assert_eq!(tag_of("v0.19.0", &[], &[], None, Some("v*")), "v0.19.0");
        assert_eq!(tag_of("0.19.0", &strs(&["v0.18.0", "0.1.0"]), &[], None, None), "v0.19.0", "the newest tag has a v");
        assert_eq!(tag_of("0.19.0", &strs(&["0.18.0", "v0.1.0"]), &[], None, None), "0.19.0");
        assert_eq!(tag_of("2026.10", &[], &[], None, None), "2026.10");
        assert_eq!(found_tag("0.19.0", &strs(&["v0.18.0"]), &[], None, None), None, "a guess isn't a found tag");
    }

    #[test]
    fn release_pages_come_from_the_origin() {
        let page = |o| page_url(o, "v1.2");
        let want = Some("https://github.com/me/app/releases/tag/v1.2".to_string());
        assert_eq!(page("git@github.com:me/app.git"), want);
        assert_eq!(page("https://github.com/me/app.git"), want);
        assert_eq!(page("https://github.com/me/app/"), want);
        assert_eq!(page("ssh://git@github.com/me/app.git"), want);
        assert_eq!(page("git@github.com:me"), None);
    }
}

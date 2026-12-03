//! The CI run a release started. Once the board records a release of a GitHub project, whether `tb
//! release cut`, a pending cut or a release tag cut it, it looks for the run its tag started for a few
//! minutes and keeps the run's job page on the release: `tb release cut` prints it and `tb release show`
//! lists it. A project off GitHub, or a release whose tag starts no run, has none. A run started by hand
//! (`gh workflow run`, whose branch is the one it ran from) is the tag's when its title names the tag.
//!
//! A GitHub project's release also keeps its release page (`…/releases/tag/<name>`), which `tb release
//! cut`, `status` and `show` print with the run.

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
];

/// How long after the cut the board keeps looking for the run.
pub const LOOK_SECS: f64 = 300.0;
/// A run made a little before the board's `since` still counts: the clocks may be apart.
const SLACK_SECS: f64 = 10.0;

static LOOKING: AtomicBool = AtomicBool::new(false);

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
    let name = app.db.q("SELECT name FROM releases WHERE id = ?", p![id])?.first().map(|r| r.st("name")).unwrap_or_default();
    let page = page_url(&origin, &name).filter(|_| !name.is_empty());
    app.db.update("releases", &json!(id), fields!["run_dir" => dir, "run_since" => since.map(iso), "page_url" => page])?;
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

/// The release's run: its first job's page, which shows when the build is done, else the run's.
fn find(app: &App, r: &crate::util::Row) -> Option<String> {
    let (dir, tag) = (r.s("run_dir")?, r.st("name"));
    // Not `--branch <tag>`: a run started by hand ran from a branch, so only its title names the tag.
    let runs = gh(app, dir, &["run", "list", "--limit", "30", "--json", "databaseId,createdAt,headBranch,displayTitle,url"])?;
    let (id, url) = pick(&runs, &tag, r.s("run_since").and_then(parse_iso))?;
    let job = gh(app, dir, &["run", "view", &id.to_string(), "--json", "jobs"])
        .and_then(|v| v["jobs"][0]["url"].as_str().map(str::to_string))
        .filter(|u| !u.is_empty());
    job.or(Some(url).filter(|u| !u.is_empty()))
}

/// The runner's step: looks for the runs of the releases the board is still looking for, on one thread
/// of its own so gh doesn't hold up the board.
pub fn sweep(app: &Arc<App>) -> Result<()> {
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

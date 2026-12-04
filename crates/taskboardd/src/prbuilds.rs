//! PR builds stopped: a board-wide switch, set on the owner's word (`tb pr-builds stop|resume`,
//! recording who), for when CI time is scarce. While it's on:
//!
//! - every build on one of the owner's PRs or the owner's own pushes (an event's `author` one of
//!   `owner_emails` or `[reviewers] me`, or a roster alias of one of those, `mine: true`, or its branch
//!   one of those PRs') is cancelled as soon as the board hears of it: a
//!   build event on the feed (`POST /prs/event`, `kind: build`), or a running check on a poll. The
//!   owner's PRs are the ones a board task made and the ones the owner opened by hand: the board
//!   reads the owner's open PRs on each repo it knows every `owner_prs_secs` (120) while builds are
//!   stopped, and notes the ones the feed's PR events say are the owner's (`author` the owner's, as
//!   above, or `mine: true`). A build on one of those is cancelled by its PR's number too
//!   (pull-request pipelines);
//! - a cancel goes only through the CI that runs the project's builds: its `ci` in
//!   `[projects.<name>.pr_builds]`, else (auto) the one most of its checks link to, else azure when it
//!   sets `azure_project`, else the PR host's own ([`project_ci`]). It runs that CI's command from
//!   `[pr_builds.cancel]` (by provider: `github`, `bitbucket`, `azure`, or any name an event gives),
//!   else the PR host's own (`gh run cancel`, Pipelines' `stopPipeline`); a failed one (its stderr in
//!   the cancel log) is tried again after each of `retry_secs` (0, 10, 30, 60 and 120
//!   seconds by default), then raises an alert. A host cancel while the host has the account
//!   rate-limited waits for the limit to end, without counting a try. Every try is logged in server.log;
//! - a poll's running checks are cancelled build by build when they name one (an Azure link's
//!   `buildId`, `TB_BUILD_ID`), else once per push;
//! - after a cancel the same push is swept again after each of `follow_up_secs` (10, 30, 60 and 120
//!   seconds by default), for builds queued just after it;
//! - the PRs' checks count as passed ("Builds stopped"): a cancelled build reads as failed on the
//!   host, and neither it nor a running one holds the stage or `tb pr merge`.
//!
//! The status bar shows a "PR builds stopped" pill. `stop` and `resume` take down the give-up alerts;
//! `resume` drops the cancels still waiting.
//!
//! Build events also fire the owner's `pr.checks` (a build started) and `pr.fix` (a build failed)
//! hooks for PRs on hosts the board doesn't watch (GitLab, …), once per push; a skip counts that
//! push's checks as passed, as it does for watched PRs.
//!
//! # State
//!
//! The setting `pr_builds` is `{stopped, by, at, reason}` (and `resumed_by`, `resumed_at`); the
//! setting `pr_build_cancels` is the queue: `[{key, task_id, repo, host, num, url, head, branch,
//! provider, build_url, build_id, pipeline, tries, next_at, error, round, first_at}]` (`round`: 0 for the
//! first cancel, then each follow-up); `pr_build_recent` the last cancels, one per build stopped (with
//! its pipeline's name, `build`), newest first; `pr_builds_owner_prs` the owner's open PRs off the
//! board, `{read_at, prs: [{host, repo, num, branch, url, from: "host"|"feed"}]}`; `project_ci` and
//! `project_auto_cancel` what `tb project set --ci / --auto-cancel-builds` put on each project. A task's
//! `pr_flow.builds_cancelled` maps a head (and `head:build` for one build) to when its builds were
//! cancelled, and `pr_flow.hooked` the build hooks already asked.

use std::collections::BTreeMap;
use std::path::Path;

use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::config::CiChoice;
use crate::prhost::{self, Cancelled, PrRef};
use crate::util::*;
use crate::{board, dispatch, hooks, p, prflow};

/// `[pr_builds]` in config.toml.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct PrBuildsConfig {
    /// Seconds before each try to cancel a build: the first, then each retry. After the last, an alert.
    pub retry_secs: Vec<f64>,
    /// The command that cancels builds, by CI provider. Run with `/bin/sh -c`, with TB_PROVIDER,
    /// TB_PR_URL, TB_PR_REPO, TB_PR_NUM (and TB_PR), TB_HEAD (and TB_SHA), TB_BRANCH, TB_BUILD_URL,
    /// TB_BUILD_ID and TB_CANCEL_REASON set; exit 0 when it cancelled them. It may write the builds it stopped, a name per line, to $TB_CANCELLED.
    /// Unset for github or bitbucket: the PR host's own.
    pub cancel: BTreeMap<String, String>,
    /// How long a cancel command may run.
    pub timeout_secs: f64,
    /// Seconds after a push's first cancel at which it's swept again, for builds queued after it.
    pub follow_up_secs: Vec<f64>,
    /// While builds are stopped, how often the owner's open PRs are read on each repo the board knows,
    /// for the ones opened by hand. 0: never (only the feed's PR events name them).
    pub owner_prs_secs: f64,
    /// `[pr_builds.auto_cancel]`: cancels one PR's builds when it no longer needs them.
    pub auto_cancel: AutoCancel,
}

impl Default for PrBuildsConfig {
    fn default() -> Self {
        PrBuildsConfig {
            retry_secs: vec![0.0, 10.0, 30.0, 60.0, 120.0],
            cancel: BTreeMap::new(),
            timeout_secs: 30.0,
            follow_up_secs: vec![10.0, 30.0, 60.0, 120.0],
            owner_prs_secs: 120.0,
            auto_cancel: AutoCancel::default(),
        }
    }
}

/// `[pr_builds.auto_cancel]`: while `on`, a PR's running and queued builds are cancelled on each of
/// the `when` triggers ([`TRIGGERS`]), whether or not PR builds are stopped.
#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct AutoCancel {
    pub on: bool,
    pub when: Vec<String>,
}

impl Default for AutoCancel {
    fn default() -> Self {
        AutoCancel { on: false, when: TRIGGERS.iter().map(|t| t.to_string()).collect() }
    }
}

impl AutoCancel {
    /// Whether builds are auto-cancelled on `trigger`.
    pub fn on_for(&self, trigger: &str) -> bool {
        self.on && self.when.iter().any(|w| w.trim().eq_ignore_ascii_case(trigger))
    }
}

/// What auto-cancels a PR's builds: it merged, a reviewer requested changes, it was declined or
/// closed, a newer push superseded a commit's builds, or its task failed.
pub const TRIGGERS: [&str; 5] = ["merged", "changes_requested", "declined", "superseded", "task_failed"];

/// A trigger as the board tells it: "PR merged", "changes requested", ….
pub fn trigger_label(trigger: &str) -> &'static str {
    match trigger {
        "merged" => "PR merged",
        "changes_requested" => "changes requested",
        "declined" => "PR declined",
        "superseded" => "superseded by a newer push",
        "task_failed" => "task failed",
        _ => "auto-cancel",
    }
}

/// `tb project set --ci`: project name → the CI its builds run on, over `[projects.<name>.pr_builds] ci`.
const CI_SETTING: &str = "project_ci";
/// `tb project set --auto-cancel-builds`: project name → `{on, when?}`, over `[pr_builds.auto_cancel]`
/// (`when` left out: its triggers).
const AUTO_SETTING: &str = "project_auto_cancel";

fn obj_setting(app: &App, key: &str) -> Row {
    jloads_obj(app.db.get_setting(key).ok().flatten().as_deref())
}

/// What `tb project set --ci` put on a project, if anything.
pub fn ci_set(app: &App, project: &str) -> Option<CiChoice> {
    obj_setting(app, CI_SETTING).get(project).and_then(|v| v.as_str()).and_then(CiChoice::parse)
}

/// The CI a project says its builds run on: `tb project set --ci`, else config.toml's; auto when neither says.
pub fn ci_choice(app: &App, project: &str) -> CiChoice {
    ci_set(app, project).unwrap_or_else(|| app.cfg.projects.get(project).map(|c| c.pr_builds.ci).unwrap_or_default())
}

/// The CI a project names for its builds; None on auto.
fn configured_ci(app: &App, project: Option<&str>) -> Option<&'static str> {
    project.filter(|n| !n.is_empty()).and_then(|n| ci_choice(app, n).provider())
}

/// What `tb project set --auto-cancel-builds` put on a project, if anything: its own on/off and triggers.
pub fn auto_cancel_set(app: &App, project: &str) -> Option<AutoCancel> {
    let v = obj_setting(app, AUTO_SETTING).get(project).cloned()?;
    let on = v["on"].as_bool()?;
    let when = match v["when"].as_array() {
        Some(a) => a.iter().filter_map(|w| w.as_str()).map(str::to_string).collect(),
        None => app.cfg.pr_builds.auto_cancel.when.clone(),
    };
    Some(AutoCancel { on, when })
}

/// A project's auto-cancel: its own, else `[pr_builds.auto_cancel]`.
pub fn auto_cancel_for(app: &App, project: Option<&str>) -> AutoCancel {
    project.filter(|n| !n.is_empty()).and_then(|n| auto_cancel_set(app, n)).unwrap_or_else(|| app.cfg.pr_builds.auto_cancel.clone())
}

/// Its triggers in the board's order, the known ones only.
pub fn when_of(a: &AutoCancel) -> Vec<&'static str> {
    TRIGGERS.iter().copied().filter(|t| a.when.iter().any(|w| w.trim().eq_ignore_ascii_case(t))).collect()
}

fn auto_json(a: &AutoCancel) -> Value {
    json!({"on": a.on, "when": when_of(a)})
}

/// Reads `auto_cancel_builds` from `tb project set`: on, off, default (config.toml's), or the
/// triggers to auto-cancel on, comma-separated (on, for those only). None: config.toml's.
fn parse_auto(v: &Value) -> Result<Option<Value>> {
    const SAY: &str = "auto_cancel_builds is on, off, default, or the triggers to cancel on: merged, changes_requested, declined, superseded, task_failed.";
    let s = match v {
        Value::Null => return Ok(None),
        Value::Bool(b) => return Ok(Some(json!({"on": b}))),
        Value::String(s) => s.trim().to_lowercase(),
        _ => return err(400, SAY),
    };
    match s.as_str() {
        "" | "default" => Ok(None),
        "on" => Ok(Some(json!({"on": true}))),
        "off" => Ok(Some(json!({"on": false}))),
        list => {
            let mut when = vec![];
            for w in list.split([',', ' ']).map(|w| w.trim().replace('-', "_")).filter(|w| !w.is_empty()) {
                let Some(t) = TRIGGERS.iter().find(|t| **t == w) else { return err(400, format!("“{w}” isn't an auto-cancel trigger. {SAY}")) };
                if !when.contains(t) {
                    when.push(*t);
                }
            }
            let when: Vec<&str> = TRIGGERS.iter().copied().filter(|t| when.contains(t)).collect();
            Ok(Some(json!({"on": true, "when": when})))
        }
    }
}

/// `tb project set --ci / --auto-cancel-builds`: a project's own CI and auto-cancel, from a body's
/// `ci` (auto, azure, bitbucket, github, or default/null: config.toml's) and `auto_cancel_builds`
/// ([`parse_auto`]). False when the body names neither.
pub fn set_project(app: &App, project: &str, body: &Value) -> Result<bool> {
    let mut any = false;
    if let Some(v) = body.get("ci") {
        let to = match v {
            Value::Null => None,
            Value::String(s) if s.trim().is_empty() || s.trim().eq_ignore_ascii_case("default") => None,
            Value::String(s) => match CiChoice::parse(s) {
                Some(c) => Some(c),
                None => return err(400, format!("“{}” isn't a CI the board cancels through: give auto, azure, bitbucket, github or default.", s.trim())),
            },
            _ => return err(400, "ci is auto, azure, bitbucket, github or default."),
        };
        let mut all = obj_setting(app, CI_SETTING);
        match to {
            Some(c) => all.insert(project.into(), json!(c.name())),
            None => all.remove(project),
        };
        app.db.set_setting(CI_SETTING, Some(&jdumps(&Value::Object(all))))?;
        any = true;
    }
    if let Some(v) = body.get("auto_cancel_builds") {
        let to = parse_auto(v)?;
        let mut all = obj_setting(app, AUTO_SETTING);
        match to {
            Some(v) => all.insert(project.into(), v),
            None => all.remove(project),
        };
        app.db.set_setting(AUTO_SETTING, Some(&jdumps(&Value::Object(all))))?;
        any = true;
    }
    Ok(any)
}

/// A project's CI and auto-cancel for `tb project show`: `ci` (auto, azure, …), `ci_set` (its own,
/// else null: config.toml's), `ci_now` (on auto, the CI its rules alone pick, before any checks),
/// `auto_cancel` ({on, when}) and `auto_cancel_set` (whether it has its own).
pub fn describe_project(app: &App, project: &str) -> Value {
    let ci = ci_choice(app, project);
    json!({"ci": ci.name(), "ci_set": ci_set(app, project).map(CiChoice::name),
           "ci_now": if ci == CiChoice::Auto { json!(project_ci(app, Some(project), &[])) } else { Value::Null },
           "auto_cancel": auto_json(&auto_cancel_for(app, Some(project))), "auto_cancel_set": auto_cancel_set(app, project).is_some()})
}

const KEY: &str = "pr_builds";
const QUEUE: &str = "pr_build_cancels";
const RECENT: &str = "pr_build_recent";
const OWNER_PRS: &str = "pr_builds_owner_prs";
/// How many cancels `tb pr-builds` lists: one per build.
const RECENT_MAX: usize = 20;

fn setting(app: &App, key: &str) -> Value {
    app.db.get_setting(key).ok().flatten().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or(Value::Null)
}

fn queue(app: &App) -> Vec<Value> {
    setting(app, QUEUE).as_array().cloned().unwrap_or_default()
}

fn save_queue(app: &App, q: &[Value]) -> Result<()> {
    app.db.set_setting(QUEUE, if q.is_empty() { None } else { Some(jdumps(&Value::Array(q.to_vec()))) }.as_deref())
}

/// The board's PR builds are stopped (`tb pr-builds stop`).
pub fn stopped(app: &App) -> bool {
    setting(app, KEY)["stopped"] == true
}

/// `GET /pr-builds` (`tb pr-builds`), and `state.pr_builds`.
pub fn status(app: &App) -> Value {
    let s = setting(app, KEY);
    let q = queue(app);
    let cancelling = q.iter().filter(|x| x["round"].as_i64().unwrap_or(0) == 0).count();
    let mut auto = auto_json(&app.cfg.pr_builds.auto_cancel);
    // The projects with their own (`tb project set --auto-cancel-builds`).
    let own: serde_json::Map<String, Value> = obj_setting(app, AUTO_SETTING).keys().filter_map(|n| auto_cancel_set(app, n).map(|a| (n.clone(), auto_json(&a)))).collect();
    auto["projects"] = Value::Object(own);
    json!({"stopped": s["stopped"] == true, "auto_cancel": auto, "by": s.get("by"), "at": s.get("at"), "reason": s.get("reason"),
           "resumed_by": s.get("resumed_by"), "resumed_at": s.get("resumed_at"), "cancelling": cancelling,
           "recent": setting(app, RECENT).as_array().cloned().unwrap_or_default(),
           "owner_prs": owner_prs(app).iter().map(|p| json!({"repo": p["repo"], "num": p["num"], "branch": p["branch"], "url": p["url"]})).collect::<Vec<_>>()})
}

/// `POST /pr-builds {stopped, who, reason?}`: the owner's word.
pub fn set(app: &App, body: &Value) -> Result<Value> {
    if body.get("stopped").and_then(|v| v.as_bool()).is_none() {
        return err(400, "Say whether PR builds are stopped: {\"stopped\": true} or false.");
    }
    let stop = as_bool(body.get("stopped"), false);
    let who = { let w = one_line(&body_str(body, "who"), 80); if w.is_empty() { app.cfg.owner.clone() } else { w } };
    let reason = one_line(&body_str(body, "reason"), 200);
    let was = setting(app, KEY);
    if (was["stopped"] == true) == stop {
        return Ok(status(app));
    }
    let now = now_iso();
    let v = if stop {
        json!({"stopped": true, "by": who, "at": now, "reason": if reason.is_empty() { Value::Null } else { json!(reason) }})
    } else {
        json!({"stopped": false, "by": was.get("by"), "at": was.get("at"), "reason": was.get("reason"), "resumed_by": who, "resumed_at": now})
    };
    app.db.set_setting(KEY, Some(&jdumps(&v)))?;
    dispatch::clear_alert_prefix(app, "pr-builds:")?;
    // The owner's open PRs are read again on the next tick, every repo.
    let mut known = setting(app, OWNER_PRS);
    if known.is_object() {
        known["read_at"] = Value::Null;
        known["reads"] = Value::Null;
        app.db.set_setting(OWNER_PRS, Some(&jdumps(&known)))?;
    }
    if stop {
        app.info(format!("pr-builds: {who} stopped PR builds{}", if reason.is_empty() { String::new() } else { format!(": {reason}") }));
        sweep(app)?;
    } else {
        app.info(format!("pr-builds: {who} resumed PR builds"));
        // Auto-cancels go on: they don't hang on the switch.
        save_queue(app, &queue(app).into_iter().filter(is_auto).collect::<Vec<_>>())?;
    }
    Ok(status(app))
}

/// A build's CI from its link: github (Actions), bitbucket (Pipelines), azure, or none.
pub fn provider_of(url: &str) -> Option<&'static str> {
    prhost::ci::kind_of(url).and_then(|k| k.provider())
}

/// The CI that runs a project's builds, the only one the board cancels them through: the project's
/// `ci` (`[projects.<name>.pr_builds]`); on auto, the one most of `checks` link to, else azure when
/// it sets `azure_project` (`[pr.projects.<name>]`). None: auto, and nothing tells.
pub fn project_ci(app: &App, project: Option<&str>, checks: &[Value]) -> Option<&'static str> {
    let project = project.filter(|n| !n.is_empty());
    if let Some(ci) = configured_ci(app, project) {
        return Some(ci);
    }
    if let Some(ci) = prhost::ci::kind_by_checks(checks.iter().filter_map(|c| c["url"].as_str())).and_then(|k| k.provider()) {
        return Some(ci);
    }
    let azure = project.is_some_and(|n| crate::projects::pr_rules(app, Some(n)).azure_project.is_some_and(|a| !a.trim().is_empty()));
    azure.then_some("azure")
}

/// A board task's checks, as its last poll read them.
fn checks_of(t: &Row) -> Vec<Value> {
    flow(t).get("rec").and_then(|r| r["checks"].as_array()).cloned().unwrap_or_default()
}

/// The CI a board task's builds run on ([`project_ci`], by its project and its checks).
fn task_ci(app: &App, t: &Row) -> Option<&'static str> {
    project_ci(app, t.s("project"), &checks_of(t))
}

fn is_running(state: &str) -> bool {
    matches!(state, "started" | "running" | "queued" | "pending" | "in_progress" | "inprogress" | "created")
}

fn flow(t: &Row) -> Row {
    jloads_obj(t.s("pr_flow"))
}

/// Queues a cancel unless one for the same key is waiting.
fn enqueue(app: &App, item: Value) -> Result<bool> {
    let mut q = queue(app);
    if q.iter().any(|x| x["key"] == item["key"]) {
        return Ok(false);
    }
    q.push(item);
    save_queue(app, &q)?;
    app.wake_runner();
    Ok(true)
}

/// The build a cancel is for: its `build_id`, else the one its Azure link names. Empty: the whole push.
fn build_id(item: &Value) -> String {
    match &item["build_id"] {
        Value::String(s) if !s.trim().is_empty() => s.trim().to_string(),
        Value::Number(n) => n.to_string(),
        _ => prhost::ci::azure_build(item["build_url"].as_str().unwrap_or("")).map(|(_, id)| id).unwrap_or_default(),
    }
}

/// A board task's push, or one build of it: the key its cancel is queued and marked cancelled under.
fn push_key(head: &str, build: &str) -> String {
    if build.is_empty() { head.to_string() } else { format!("{head}:{build}") }
}

fn pr_item(app: &App, t: &Row, head: &str, provider: &str, body: &Value) -> Value {
    let build = build_id(body);
    // The event's branch, else the PR's as its last poll read it (a sweep's cancel).
    let branch = { let b = body_str(body, "branch"); if b.is_empty() { flow(t).get("rec").and_then(|r| r["branch"].as_str()).unwrap_or("").to_string() } else { b } };
    json!({"key": format!("T{}:{}", t.id(), push_key(head, &build)), "task_id": t.id(), "repo": t.v("pr_repo"), "host": t.v("pr_host"), "num": t.v("pr_num"),
           "url": t.v("pr_url"), "head": head, "branch": if branch.is_empty() { Value::Null } else { json!(branch) }, "provider": provider,
           "build_url": body.get("build_url").cloned().unwrap_or(Value::Null), "build_id": if build.is_empty() { Value::Null } else { json!(build) },
           "pipeline": pipeline_of(body), "tries": 0, "round": 0, "next_at": iso(now_ts() + app.cfg.pr_builds.retry_secs.first().copied().unwrap_or(0.0))})
}

/// The pipeline a build event names: `pipeline`, else Azure's `definition` (its `name`, or itself).
fn pipeline_of(body: &Value) -> Value {
    let p = body_str(body, "pipeline");
    let p = if p.is_empty() { body["definition"]["name"].as_str().or(body["definition"].as_str()).unwrap_or("").trim().to_string() } else { p };
    if p.is_empty() { Value::Null } else { json!(p) }
}

/// A build event on the feed for one of the board's PRs: cancels it while PR builds are stopped, and
/// asks the owner's build hooks for a PR on a host the board doesn't watch.
pub fn on_build_event(app: &App, t: &Row, body: &Value) -> Result<Value> {
    let state = body_str(body, "state").to_lowercase();
    let head = { let h = body_str(body, "head"); if h.is_empty() { flow(t).get("rec").and_then(|r| r["head"].as_str()).unwrap_or("").to_string() } else { h } };
    let mut out = json!({"state": state});
    if is_running(&state) && stopped(app) {
        let provider = provider_for(app, Some(t), body);
        out["cancel"] = json!(if enqueue(app, pr_item(app, t, &head, &provider, body))? { "queued" } else { "waiting" });
    }
    if !prhost::watched(t.s("pr_host")) {
        if let Some(d) = build_hooks(app, t, &state, &head)? {
            out["hook"] = json!(d);
        }
    }
    Ok(out)
}

/// The CI a build event's builds are cancelled through: the project's own `ci` when it names one,
/// else the event's `provider`, else the project's by its checks ([`project_ci`]), else its link's,
/// else the PR host's. `t`: the board task the build is for, or the last one in its repo.
fn provider_for(app: &App, t: Option<&Row>, body: &Value) -> String {
    if let Some(ci) = configured_ci(app, t.and_then(|t| t.s("project"))) {
        return ci.into();
    }
    let p = body_str(body, "provider").to_lowercase();
    if !p.is_empty() {
        return p;
    }
    if let Some(ci) = t.and_then(|t| task_ci(app, t)) {
        return ci.into();
    }
    if let Some(p) = provider_of(&body_str(body, "build_url")) {
        return p.into();
    }
    t.map(|t| t.st("pr_host")).unwrap_or_default()
}

/// The board's latest task with a PR in `repo` (on `host`, when it's known): whose project and checks
/// say which CI a PR opened by hand there builds on.
fn repo_task(app: &App, host: &str, repo: &str) -> Result<Option<Row>> {
    if repo.is_empty() {
        return Ok(None);
    }
    let tasks = app.db.q("SELECT * FROM tasks WHERE pr_repo IS NOT NULL AND pr_repo != '' ORDER BY id DESC", p![])?;
    let on: Vec<Row> = tasks.into_iter().filter(|t| host.is_empty() || t.s("pr_host").is_none_or(|h| h.eq_ignore_ascii_case(host))).collect();
    let Some(r) = pick_repo(on.iter().filter_map(|t| t.s("pr_repo")), repo) else { return Ok(None) };
    Ok(on.into_iter().find(|t| t.s("pr_repo").is_some_and(|x| x.eq_ignore_ascii_case(&r))))
}

/// The board's open PR in `repo` (any repo, when it's not given) from `branch`: one of the owner's PRs.
fn owner_pr_on(app: &App, repo: &str, branch: &str) -> Result<Option<Row>> {
    if branch.is_empty() {
        return Ok(None);
    }
    let tasks = app.db.q(
        "SELECT * FROM tasks WHERE pr_num IS NOT NULL AND pr_repo IS NOT NULL AND (pr_phase IS NULL OR pr_phase NOT IN ('merged', 'declined'))",
        p![],
    )?;
    let on: Vec<Row> = tasks.into_iter().filter(|t| flow(t).get("rec").and_then(|r| r["branch"].as_str()) == Some(branch)).collect();
    if repo.is_empty() {
        return Ok(on.into_iter().next());
    }
    let Some(r) = pick_repo(on.iter().filter_map(|t| t.s("pr_repo")), repo) else { return Ok(None) };
    Ok(on.into_iter().find(|t| t.s("pr_repo").is_some_and(|x| x.eq_ignore_ascii_case(&r))))
}

/// The owner's open PRs off the board (opened by hand), as last read or heard of.
fn owner_prs(app: &App) -> Vec<Value> {
    setting(app, OWNER_PRS)["prs"].as_array().cloned().unwrap_or_default()
}

/// Saves the owner's open PRs; `reads` (when each repo was last read, by [`repo_key`]) stays as it
/// was when None.
fn save_owner_prs(app: &App, read_at: Value, prs: Vec<Value>, reads: Option<Value>) -> Result<()> {
    let reads = reads.unwrap_or_else(|| setting(app, OWNER_PRS)["reads"].clone());
    app.db.set_setting(OWNER_PRS, Some(&jdumps(&json!({"read_at": read_at, "prs": prs, "reads": reads}))))
}

/// A tracked repo's key in the owner-PRs setting's `reads`.
fn repo_key(host: &str, repo: &str) -> String {
    format!("{host}:{repo}")
}

/// Two names for one repo: alike by their short names (after the last `/`), as the Python board
/// matched them, since a build event may name `org/repo` where a PR event names `repo`.
fn repo_is(a: &str, b: &str) -> bool {
    let short = |s: &str| s.trim().trim_end_matches('/').rsplit('/').next().unwrap_or("").to_lowercase();
    a.eq_ignore_ascii_case(b) || (!short(a).is_empty() && short(a) == short(b))
}

/// The one of the board's repos (`tracked`) that `wanted` names: the same name in any case, else the
/// only one with its short name when one of the two gives no org (`webapp` for `acme/webapp`). Two
/// orgs' repos never clash: `globex/webapp` isn't `acme/webapp`, and when the board has both, `webapp`
/// names neither.
pub fn pick_repo<'a>(tracked: impl IntoIterator<Item = &'a str>, wanted: &str) -> Option<String> {
    let wanted = wanted.trim().trim_end_matches('/');
    if wanted.is_empty() {
        return None;
    }
    let no_org = |s: &str| !s.trim().trim_end_matches('/').contains('/');
    let mut alike: Vec<&str> = Vec::new();
    for r in tracked {
        if r.eq_ignore_ascii_case(wanted) {
            return Some(r.to_string());
        }
        if (no_org(r) || no_org(wanted)) && repo_is(r, wanted) && !alike.iter().any(|a| a.eq_ignore_ascii_case(r)) {
            alike.push(r);
        }
    }
    match alike[..] {
        [one] => Some(one.to_string()),
        _ => None,
    }
}

/// Whether one of the owner's PRs off the board (`p`) is in `repo`, a name `pick_repo` chose.
fn same_repo(p: &Value, repo: &str) -> bool {
    p["repo"].as_str().is_some_and(|r| r.eq_ignore_ascii_case(repo))
}

/// Whether one of the owner's PRs off the board is on `host`, when that's known.
fn on_host(p: &Value, host: &str) -> bool {
    host.is_empty() || p["host"].as_str().is_none_or(|h| h.is_empty() || h.eq_ignore_ascii_case(host))
}

/// The repo, of the owner's PRs off the board (`prs`, on `host` and numbered `num` when they're known),
/// that `repo` names.
fn owner_repo(prs: &[Value], host: &str, num: Option<i64>, repo: &str) -> Option<String> {
    let on = prs.iter().filter(|p| on_host(p, host) && num.is_none_or(|n| p["num"].as_i64() == Some(n)));
    pick_repo(on.filter_map(|p| p["repo"].as_str()), repo)
}

/// One of the owner's open PRs off the board (on `host`, when it's known): by its number in `repo`,
/// else by its branch (in `repo`, or any repo when it's not given).
fn hand_pr_on(app: &App, host: &str, repo: &str, num: i64, branch: &str) -> Option<Value> {
    let prs: Vec<Value> = owner_prs(app).into_iter().filter(|p| on_host(p, host)).collect();
    if num > 0 && !repo.is_empty() {
        if let Some(r) = owner_repo(&prs, host, Some(num), repo) {
            return prs.iter().find(|p| same_repo(p, &r) && p["num"].as_i64() == Some(num)).cloned();
        }
    }
    if branch.is_empty() {
        return None;
    }
    let on: Vec<Value> = prs.into_iter().filter(|p| p["branch"].as_str() == Some(branch)).collect();
    if repo.is_empty() {
        return on.into_iter().next();
    }
    let r = owner_repo(&on, host, None, repo)?;
    on.into_iter().find(|p| same_repo(p, &r))
}

/// An event's `author` is the owner: one of `owner_emails` or `[reviewers] me`, or another name, email
/// or host id of a roster row that one of those names (its aliases), in any case.
pub fn owner_author(app: &App, author: &str) -> Result<bool> {
    let a = author.trim().to_lowercase();
    if a.is_empty() {
        return Ok(false);
    }
    let me: Vec<String> = app.cfg.owner_emails.iter().chain(app.cfg.reviewers.me.iter()).map(|s| s.trim().to_lowercase()).filter(|s| !s.is_empty()).collect();
    if me.contains(&a) {
        return Ok(true);
    }
    let rows = app.db.q("SELECT * FROM reviewers", p![])?;
    Ok(rows.iter().map(crate::reviewers::idents).any(|ids| ids.contains(&a) && ids.iter().any(|i| me.contains(i))))
}

/// The event is the owner's: `mine: true`, or its `author` is the owner (`owner_author`).
pub fn owners_event(app: &App, body: &Value) -> Result<bool> {
    Ok(as_bool(body.get("mine"), false) || owner_author(app, &body_str(body, "author"))?)
}

/// The host, repo and number an event names: by its PR link (`url`), else `host`, `repo` and `num`.
fn event_pr(body: &Value) -> (String, String, i64) {
    match find_pr(&body_str(body, "url")) {
        Some(l) => (l.host, l.repo, l.num),
        None => (body_str(body, "host"), body_str(body, "repo"), body["num"].as_i64().or_else(|| body_str(body, "num").parse().ok()).unwrap_or(0)),
    }
}

/// A PR event for no PR on the board: one of the owner's (`author` the owner's, or `mine: true`)
/// is noted while it's open, so builds on it are cancelled while PR builds are stopped.
pub fn on_pr_event(app: &App, body: &Value) -> Result<Value> {
    let mine = owners_event(app, body)?;
    let (host, repo, num) = event_pr(body);
    if !mine || repo.is_empty() || num <= 0 {
        return Ok(json!({"owners": mine}));
    }
    let open = !matches!(body_str(body, "state").to_lowercase().as_str(), "merged" | "declined" | "closed" | "superseded");
    let mut prs = owner_prs(app);
    // The entry it updates: the one this event's repo picks out, else one under the name it gives.
    let known = owner_repo(&prs, &host, Some(num), &repo).unwrap_or_else(|| repo.clone());
    let is_it = |p: &Value| on_host(p, &host) && same_repo(p, &known) && p["num"].as_i64() == Some(num);
    let was = prs.iter().find(|p| is_it(p)).cloned();
    prs.retain(|p| !is_it(p));
    // The event's word, else what an earlier one said.
    let given = |k: &str| { let v = body_str(body, k); if v.is_empty() { was.as_ref().and_then(|w| w[k].as_str()).unwrap_or("").to_string() } else { v } };
    let (branch, url, head, base) = (given("branch"), given("url"), given("head"), given("base"));
    let entry = json!({"host": host, "repo": repo, "num": num, "branch": branch, "url": url, "head": head, "base": base, "from": "feed"});
    if open {
        prs.push(entry.clone());
    }
    save_owner_prs(app, setting(app, OWNER_PRS)["read_at"].clone(), prs, None)?;
    // Without its base the PR's builds are cancelled sparing the usual default branches.
    let base = if base.is_empty() { "main".to_string() } else { base };
    let mut auto = vec![];
    let older = was.as_ref().and_then(|w| w["head"].as_str()).unwrap_or("");
    let pushed = body_str(body, "head");
    if !older.is_empty() && !pushed.is_empty() && !same_head(older, &pushed) && auto_cancel_hand(app, &entry, older, &base, "superseded")? {
        auto.push("superseded");
    }
    let ended = match body_str(body, "state").to_lowercase().as_str() {
        "merged" => Some("merged"),
        "declined" | "closed" | "superseded" => Some("declined"),
        _ => None,
    };
    if let Some(trigger) = ended.filter(|_| was.is_some()) {
        if auto_cancel_hand(app, &entry, &head, &base, trigger)? {
            auto.push(trigger);
        }
    }
    let mut out = json!({"owners": true, "open": open});
    if !auto.is_empty() {
        out["auto_cancel"] = json!(auto);
    }
    Ok(out)
}

/// While PR builds are stopped: the owner's open PRs on each repo the board knows, read every
/// `owner_prs_secs`, so builds on the ones opened by hand are cancelled too. Reads the hosts outside
/// any database transaction. Rests while the builds stream drives and is healthy. A repo a healthy PR
/// relay covers is read only to reconcile ([`crate::feed::covered_read_rests`]): its PR events keep
/// its owner PRs ([`on_pr_event`]).
pub fn read_owner_prs(app: &App) -> Result<()> {
    let every = app.cfg.pr_builds.owner_prs_secs;
    if every <= 0.0 || !stopped(app) || crate::feed::poll_rests(app, "builds") {
        return Ok(());
    }
    if setting(app, OWNER_PRS)["read_at"].as_str().and_then(parse_iso).is_some_and(|t| now_ts() - t < every) {
        return Ok(());
    }
    let repos = app.db.q(
        "SELECT pr_host, pr_repo, MAX(id) AS last FROM tasks WHERE pr_repo IS NOT NULL AND pr_repo != '' \
         AND pr_host IN ('github', 'bitbucket') GROUP BY pr_host, pr_repo ORDER BY last DESC",
        p![],
    )?;
    let mut prs = owner_prs(app);
    let mut reads = setting(app, OWNER_PRS)["reads"].as_object().cloned().unwrap_or_default();
    let tracked: Vec<(String, String)> = repos.iter().map(|r| (r.st("pr_host"), r.st("pr_repo"))).collect();
    for r in repos {
        let (host, repo) = (r.st("pr_host"), r.st("pr_repo"));
        let key = repo_key(&host, &repo);
        if crate::feed::covered_read_rests(app, &host, &repo, reads.get(&key).and_then(|v| v.as_str()).and_then(parse_iso)) {
            continue;
        }
        // The PRs noted in this repo: the ones whose name picks it out of the repos read on this host.
        let in_repo = |p: &Value| {
            let on_this_host = tracked.iter().filter(|(h, _)| *h == host).map(|(_, r)| r.as_str());
            p["host"].as_str() == Some(host.as_str()) && p["repo"].as_str().and_then(|n| pick_repo(on_this_host, n)).as_deref() == Some(repo.as_str())
        };
        match prhost::host_for(app, &host).and_then(|h| h.my_open_prs(&repo)) {
            Ok(list) => {
                // The host's list is the whole of them: ones the feed noted that aren't on it have closed.
                prs.retain(|p| !in_repo(p));
                prs.extend(list.into_iter().map(|o| json!({"host": host, "repo": repo, "num": o.num, "branch": o.branch, "url": o.url, "from": "host"})));
                reads.insert(key, json!(now_iso()));
            }
            Err(e) => app.info(format!("pr-builds: couldn't read the owner's open PRs in {repo}: {e}")),
        }
    }
    save_owner_prs(app, json!(now_iso()), prs, Some(Value::Object(reads)))
}

/// A build event for no PR on the board: one of the owner's pushes (by `author` or `mine: true`, or on the branch of
/// one of the owner's open PRs, whoever wrote the commit) is cancelled too, and so is a build on one of
/// the owner's PRs opened by hand (by its number or branch).
pub fn on_push_build(app: &App, body: &Value) -> Result<Value> {
    let state = body_str(body, "state").to_lowercase();
    let head = body_str(body, "head");
    let url = body_str(body, "url");
    let branch = body_str(body, "branch");
    let (host, repo, num) = event_pr(body);
    let by_owner = owner_author(app, &body_str(body, "author"))?;
    let pr = if by_owner { None } else { owner_pr_on(app, &repo, &branch)? };
    let hand = if pr.is_none() { hand_pr_on(app, &host, &repo, num, &branch) } else { None };
    let mine = by_owner || as_bool(body.get("mine"), false) || pr.is_some() || hand.is_some();
    if !is_running(&state) || !stopped(app) || !mine {
        return Ok(json!({"state": state, "owners": mine}));
    }
    if let Some(t) = pr {
        let provider = provider_for(app, Some(&t), body);
        let queued = enqueue(app, pr_item(app, &t, &head, &provider, body))?;
        return Ok(json!({"state": state, "owners": true, "task": rf("task", t.id()), "cancel": if queued { "queued" } else { "waiting" }}));
    }
    let item = match &hand {
        // Cancelled as that PR's, by its number (pull-request pipelines) as well as the push.
        Some(p) => {
            let (h, r, n) = (p["host"].as_str().unwrap_or("").to_string(), p["repo"].as_str().unwrap_or("").to_string(), p["num"].as_i64().unwrap_or(0));
            let provider = { let x = provider_for(app, repo_task(app, &h, &r)?.as_ref(), body); if x.is_empty() { h.clone() } else { x } };
            json!({"key": format!("{r}#{n}:{head}"), "task_id": null, "repo": r, "host": h, "num": n, "url": p["url"],
                   "head": head, "branch": if branch.is_empty() { p["branch"].clone() } else { json!(branch) }, "provider": provider,
                   "build_url": body.get("build_url"), "build_id": body.get("build_id"), "pipeline": pipeline_of(body), "tries": 0, "round": 0, "next_at": now_iso()})
        }
        None => {
            let provider = { let x = provider_for(app, repo_task(app, &host, &repo)?.as_ref(), body); if x.is_empty() { host.clone() } else { x } };
            json!({"key": format!("{repo}:{branch}:{head}"), "task_id": null, "repo": repo, "host": host, "num": 0,
                   "url": url, "head": head, "branch": body.get("branch"), "provider": provider, "build_url": body.get("build_url"),
                   "build_id": body.get("build_id"), "pipeline": pipeline_of(body), "tries": 0, "round": 0, "next_at": now_iso()})
        }
    };
    let queued = enqueue(app, item)?;
    let mut out = json!({"state": state, "owners": true, "cancel": if queued { "queued" } else { "waiting" }});
    if let Some(p) = hand {
        out["pr"] = p["num"].clone();
    }
    Ok(out)
}

/// After a poll: a watched PR with checks running while PR builds are stopped gets its builds cancelled
/// through its project's CI ([`project_ci`]), one cancel per running build that names its build (#799),
/// else one for the push. A running check another CI links to isn't the project's to cancel.
pub fn sweep(app: &App) -> Result<()> {
    if !stopped(app) {
        return Ok(());
    }
    let tasks = app.db.q(
        "SELECT * FROM tasks WHERE pr_num IS NOT NULL AND pr_repo IS NOT NULL AND (pr_phase IS NULL OR pr_phase NOT IN ('merged', 'declined'))",
        p![],
    )?;
    for t in tasks {
        let f = flow(&t);
        let Some(rec) = f.get("rec").filter(|r| r.is_object()) else { continue };
        let head = rec["head"].as_str().unwrap_or("");
        if head.is_empty() || rec["running"].as_i64().unwrap_or(0) == 0 {
            continue;
        }
        let done = |key: &str| f.get("builds_cancelled").and_then(|m| m.get(key)).is_some();
        let checks = rec["checks"].as_array().cloned().unwrap_or_default();
        let ci = project_ci(app, t.s("project"), &checks).map(str::to_string).unwrap_or_else(|| t.st("pr_host"));
        let mut running: Vec<Value> = checks.into_iter().filter(|c| c["state"] == "running").collect();
        if running.is_empty() {
            running.push(json!({}));
        }
        for c in running {
            let url = c["url"].as_str().unwrap_or("");
            if provider_of(url).is_some_and(|p| p != ci) {
                continue;
            }
            let body = json!({"build_url": url, "pipeline": c["name"]});
            if done(&push_key(head, &build_id(&body))) {
                continue;
            }
            enqueue(app, pr_item(app, &t, head, &ci, &body))?;
        }
    }
    Ok(())
}

/// A cancel the board queued on its own ([`AutoCancel`]), not for stopped PR builds: its `reason` is the trigger.
fn is_auto(item: &Value) -> bool {
    item["reason"].as_str().is_some_and(|r| !r.is_empty())
}

/// Same commit: one sha may be the other's short form.
fn same_head(a: &str, b: &str) -> bool {
    !a.is_empty() && !b.is_empty() && (a.starts_with(b) || b.starts_with(a))
}

/// Marks a queued cancel as an auto-cancel for `trigger`: its builds on the PR's base branch are left
/// alone (`spare`), and a superseded push's cancel stops only that commit's builds (`only_head`), never
/// a pull-request pipeline the PR's newest push runs.
fn auto_fields(item: &mut Value, trigger: &str, base: &str) {
    item["reason"] = json!(trigger);
    item["spare"] = if base.is_empty() { json!([]) } else { json!([base]) };
    if trigger == "superseded" {
        item["only_head"] = json!(true);
    }
}

/// A PR's builds the board may auto-cancel: they're on a branch of their own, not the base branch.
fn own_branch(branch: &str, base: &str) -> bool {
    !branch.is_empty() && !branch.eq_ignore_ascii_case(base)
}

/// Queues an auto-cancel of the running and queued builds of a board task's PR at `rec`'s head, for
/// `trigger`, when `[pr_builds.auto_cancel]` has it on. Nothing on a push whose checks posted and none
/// run, nor on a PR from its base branch. Returns the task's `pr_flow.auto_cancelled` with this head
/// noted, when it queued any: `{head: {reason, at, settled}}`, `settled` the checks that had already
/// finished, whose verdicts stand; every other check on that head the board stopped, and its cancel
/// counts as passed ([`auto_stopped`]).
pub fn auto_cancel(app: &App, t: &Row, f: &Row, rec: &Value, trigger: &str) -> Result<Option<Value>> {
    if !auto_cancel_for(app, t.s("project")).on_for(trigger) {
        return Ok(None);
    }
    let field = |k: &str| rec[k].as_str().unwrap_or("").trim().to_string();
    let (head, branch, base) = (field("head"), field("branch"), field("base"));
    if head.is_empty() || !own_branch(&branch, &base) {
        return Ok(None);
    }
    let checks = rec["checks"].as_array().cloned().unwrap_or_default();
    let running: Vec<&Value> = checks.iter().filter(|c| c["state"] == "running").collect();
    // No checks yet: its builds may be queued.
    if running.is_empty() && !checks.is_empty() {
        return Ok(None);
    }
    let mut targets: Vec<Value> = running.iter().map(|c| json!({"build_url": c["url"], "pipeline": c["name"], "branch": branch})).collect();
    if targets.is_empty() {
        targets.push(json!({"branch": branch}));
    }
    let mut queued = 0;
    for body in targets {
        let provider = provider_for(app, Some(t), &body);
        let mut item = pr_item(app, t, &head, &provider, &body);
        auto_fields(&mut item, trigger, &base);
        if enqueue(app, item)? {
            queued += 1;
        }
    }
    if queued == 0 {
        return Ok(None);
    }
    app.info(format!("pr-builds: auto-cancel ({}): cancelling the builds of {} PR #{} at {}", trigger_label(trigger), rf("task", t.id()), t.i0("pr_num"), head.chars().take(8).collect::<String>()));
    let mut noted = f.get("auto_cancelled").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    if !noted.contains_key(&head) {
        let settled: Vec<&Value> = checks.iter().filter(|c| c["state"] != "running").filter_map(|c| c.get("name")).collect();
        noted.insert(head, json!({"reason": trigger, "at": now_iso(), "settled": settled}));
    }
    Ok(Some(Value::Object(noted)))
}

/// The checks on `rec`'s head that an auto-cancel stopped (`pr_flow.auto_cancelled`), of `names`: any
/// that hadn't finished when it was queued. They count as passed, like builds stopped with PR builds.
pub fn auto_stopped(f: &Row, rec: &Value, names: &[String]) -> Vec<String> {
    let head = rec["head"].as_str().unwrap_or("");
    let Some(entry) = f.get("auto_cancelled").and_then(|m| m.as_object()).and_then(|m| m.iter().find(|(h, _)| same_head(h, head))).map(|(_, v)| v) else {
        return vec![];
    };
    let settled: Vec<&str> = entry["settled"].as_array().map(|a| a.iter().filter_map(|v| v.as_str()).collect()).unwrap_or_default();
    names.iter().filter(|n| !settled.iter().any(|s| s.eq_ignore_ascii_case(n))).cloned().collect()
}

/// A read of a board task's PR (`prflow::step`, `f` its flow before it, with the last read as `rec`):
/// auto-cancels the older commit's builds when a newer push superseded it, and the PR's builds when it
/// merged, was declined or closed, or a reviewer requested changes. Returns the `auto_cancelled` to save.
pub fn on_pr_step(app: &App, t: &Row, f: &Row, rec: &Value) -> Result<Option<Value>> {
    if !auto_cancel_for(app, t.s("project")).on {
        return Ok(None);
    }
    let prior = f.get("rec").filter(|r| r.is_object()).cloned().unwrap_or(Value::Null);
    if !prior.is_object() {
        return Ok(None);
    }
    let mut f = f.clone();
    let mut out = None;
    let mut take = |f: &mut Row, v: Option<Value>| {
        if let Some(v) = v {
            f.insert("auto_cancelled".into(), v.clone());
            out = Some(v);
        }
    };
    let (was, now) = (prior["head"].as_str().unwrap_or(""), rec["head"].as_str().unwrap_or(""));
    if !was.is_empty() && !now.is_empty() && !same_head(was, now) {
        let mut older = prior.clone();
        // A read that left these out still has them for the older push.
        for k in ["branch", "base"] {
            if older[k].as_str().unwrap_or("").is_empty() {
                older[k] = rec[k].clone();
            }
        }
        let v = auto_cancel(app, t, &f, &older, "superseded")?;
        take(&mut f, v);
    }
    let state = |r: &Value| r["state"].as_str().unwrap_or("OPEN").to_uppercase();
    let ended = |s: &str| match s {
        "MERGED" => Some("merged"),
        "CLOSED" | "DECLINED" | "SUPERSEDED" => Some("declined"),
        _ => None,
    };
    let finished = matches!(t.s("pr_phase"), Some("merged" | "landing" | "declined"));
    if let Some(trigger) = ended(&state(rec)).filter(|_| ended(&state(&prior)).is_none() && !finished) {
        let v = auto_cancel(app, t, &f, rec, trigger)?;
        take(&mut f, v);
    } else if ended(&state(rec)).is_none() {
        let (before, after) = (prflow::review_of(&f, &prior), prflow::review_of(&f, rec));
        let again = rec["changes_at"].as_str().is_some_and(|at| Some(at) != prior["changes_at"].as_str());
        if after.changes && (!before.changes || again) {
            let v = auto_cancel(app, t, &f, rec, "changes_requested")?;
            take(&mut f, v);
        }
    }
    Ok(out)
}

/// A board task with an open PR was deleted: its PR's builds are auto-cancelled as for a failed task,
/// by the PR's number and head, as a PR off the board.
pub fn on_task_deleted(app: &App, t: &Row) -> Result<()> {
    if !auto_cancel_for(app, t.s("project")).on_for("task_failed") || !board::pr_still_open(t) {
        return Ok(());
    }
    let f = flow(t);
    let Some(rec) = f.get("rec").filter(|r| r.is_object()) else { return Ok(()) };
    let base = rec["base"].as_str().unwrap_or("").to_string();
    if base.is_empty() {
        return Ok(());
    }
    let pr = json!({"host": t.v("pr_host"), "repo": t.v("pr_repo"), "num": t.v("pr_num"), "url": t.v("pr_url"), "branch": rec["branch"], "base": base});
    auto_cancel_hand(app, &pr, rec["head"].as_str().unwrap_or(""), &base, "task_failed")?;
    Ok(())
}

/// A board task failed (`tb fail`, or the owner's Fail): its open PR's builds are auto-cancelled.
pub fn on_task_failed(app: &App, t: &Row) -> Result<()> {
    if !auto_cancel_for(app, t.s("project")).on_for("task_failed") || t.i("pr_num").is_none() || !board::pr_still_open(t) {
        return Ok(());
    }
    let f = flow(t);
    let Some(rec) = f.get("rec").filter(|r| r.is_object()).cloned() else { return Ok(()) };
    if let Some(v) = auto_cancel(app, t, &f, &rec, "task_failed")? {
        prflow::merge_flow(app, t.id(), vec![("auto_cancelled", v)])?;
    }
    Ok(())
}

/// Auto-cancels the builds of one of the owner's PRs off the board (opened by hand), by its number and
/// head, for `trigger`.
fn auto_cancel_hand(app: &App, pr: &Value, head: &str, base: &str, trigger: &str) -> Result<bool> {
    let branch = pr["branch"].as_str().unwrap_or("").trim();
    let num = pr["num"].as_i64().unwrap_or(0);
    if !own_branch(branch, base) || (head.is_empty() && (num <= 0 || trigger == "superseded")) {
        return Ok(false);
    }
    let (host, repo) = (pr["host"].as_str().unwrap_or(""), pr["repo"].as_str().unwrap_or(""));
    // Its repo's project, by the board's latest task there, says whether and how.
    let known = repo_task(app, host, repo)?;
    if !auto_cancel_for(app, known.as_ref().and_then(|t| t.s("project"))).on_for(trigger) {
        return Ok(false);
    }
    let provider = { let x = provider_for(app, known.as_ref(), &json!({})); if x.is_empty() { host.to_string() } else { x } };
    let mut item = json!({"key": format!("{repo}#{num}:{head}"), "task_id": null, "repo": repo, "host": host, "num": num, "url": pr["url"],
                          "head": head, "branch": branch, "provider": provider, "build_url": null, "build_id": null, "pipeline": null,
                          "tries": 0, "round": 0, "next_at": now_iso()});
    auto_fields(&mut item, trigger, base);
    if pr["base"].as_str().unwrap_or("").is_empty() {
        item["spare"] = json!(["main", "master"]);
    }
    let queued = enqueue(app, item)?;
    if queued {
        app.info(format!("pr-builds: auto-cancel ({}): cancelling the builds of {repo} PR #{num}{}", trigger_label(trigger), if head.is_empty() { String::new() } else { format!(" at {}", head.chars().take(8).collect::<String>()) }));
    }
    Ok(queued)
}

/// Every runner tick: tries the cancels that are due.
pub fn tick(app: &App) -> Result<()> {
    read_owner_prs(app)?;
    let due: Vec<Value> = queue(app).into_iter().filter(|x| x["next_at"].as_str().map(|n| n <= now_iso().as_str()).unwrap_or(true)).collect();
    for item in due {
        if !is_auto(&item) && !stopped(app) {
            // Resumed: only the auto-cancels go on.
            save_queue(app, &queue(app).into_iter().filter(is_auto).collect::<Vec<_>>())?;
            continue;
        }
        let r = attempt(app, &item);
        let mut q = queue(app);
        let round = item["round"].as_i64().unwrap_or(0) as usize;
        let what_of = || format!("{} at {}{}", described(&item), short_head(&item), build_named(&item));
        let Some(pos) = q.iter().position(|x| x["key"] == item["key"]) else { continue };
        match r {
            Ok((what, builds)) => {
                q.remove(pos);
                // Swept again on the follow-up schedule, from the first cancel, for builds queued after it.
                let first_at = if round == 0 { now_ts() } else { item["first_at"].as_f64().unwrap_or_else(now_ts) };
                if let Some(wait) = app.cfg.pr_builds.follow_up_secs.get(round) {
                    let mut next = item.clone();
                    next["round"] = json!(round + 1);
                    next["first_at"] = json!(first_at);
                    next["tries"] = json!(0);
                    next["error"] = Value::Null;
                    next["next_at"] = json!(iso(first_at + wait));
                    q.push(next);
                }
                save_queue(app, &q)?;
                // A cancel is told, and kept in the recent list, only when it stopped something: the
                // host's own cancel or a cancel command that reported none (an empty $TB_CANCELLED)
                // stopped nothing, as on the Python board, and a follow-up that doesn't report what it
                // stopped stopped nothing anyone knows of. The push is still marked cancelled, so a poll doesn't cancel it again.
                let stopped_some = match &builds {
                    Some(b) => !b.is_empty(),
                    None => round == 0,
                };
                if stopped_some || round == 0 {
                    app.info(format!("pr-builds: {}cancelled the builds of {}{}: {what}", auto_said(&item), what_of(), if round > 0 { " again" } else { "" }));
                }
                if stopped_some {
                    cancelled(app, &item, &what, round, builds.as_deref().unwrap_or(&[]))?;
                } else if round == 0 {
                    mark_cancelled(app, &item)?;
                }
            }
            Err((why, again)) => {
                let tries = item["tries"].as_i64().unwrap_or(0) as usize + 1;
                let waits = &app.cfg.pr_builds.retry_secs;
                match again {
                    // Not a try: the host takes no calls until the limit ends.
                    Again::Held(until) => {
                        q[pos]["error"] = json!(why);
                        q[pos]["next_at"] = json!(iso(until.max(now_ts())));
                        save_queue(app, &q)?;
                        app.info(format!("pr-builds: couldn't cancel the builds of {} yet, trying again at {}: {why}", what_of(), local_clock(Some(&iso(until)))));
                    }
                    Again::Retry if tries < waits.len() => {
                        q[pos]["tries"] = json!(tries);
                        q[pos]["error"] = json!(why);
                        q[pos]["next_at"] = json!(iso(now_ts() + waits[tries]));
                        save_queue(app, &q)?;
                        app.info(format!("pr-builds: couldn't cancel the builds of {} (try {tries} of {}), trying again in {} seconds: {why}", what_of(), waits.len(), waits[tries]));
                    }
                    _ => {
                        q.remove(pos);
                        save_queue(app, &q)?;
                        app.info(format!("pr-builds: gave up cancelling the builds of {} after {}: {why}", what_of(), plural(tries as i64, "try")));
                        gave_up(app, &item, tries, &why)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// "auto-cancel (PR merged): " before an auto-cancel's log lines; nothing for a stopped-builds cancel.
fn auto_said(item: &Value) -> String {
    item["reason"].as_str().filter(|r| !r.is_empty()).map(|r| format!("auto-cancel ({}): ", trigger_label(r))).unwrap_or_default()
}

/// What a cancel did, and the builds it stopped when it knows them.
type Done = (String, Option<Vec<String>>);

/// Whether a failed cancel is tried again.
enum Again {
    Never,
    /// After the next of `retry_secs`.
    Retry,
    /// Once the host's rate limit ends (a time), without counting a try.
    Held(f64),
}

/// Cancels one queued item's builds: what it did, or why not and whether trying again could help.
fn attempt(app: &App, item: &Value) -> std::result::Result<Done, (String, Again)> {
    let s = |k: &str| item[k].as_str().unwrap_or("").to_string();
    let provider = s("provider");
    if let Some(cmd) = app.cfg.pr_builds.cancel.get(&provider).map(|c| c.trim()).filter(|c| !c.is_empty()) {
        // A superseded push's cancel goes by its commit alone, never the PR's number.
        let num = item["num"].as_i64().filter(|n| *n > 0 && item["only_head"] != true).map(|n| n.to_string()).unwrap_or_default();
        let env: Vec<(String, String)> = [
            ("TB_PROVIDER", provider.clone()),
            ("TB_PR_URL", s("url")),
            ("TB_PR_REPO", s("repo")),
            ("TB_PR_NUM", num.clone()),
            ("TB_PR", num),
            ("TB_HEAD", s("head")),
            ("TB_SHA", s("head")),
            ("TB_BRANCH", s("branch")),
            ("TB_BUILD_URL", s("build_url")),
            ("TB_BUILD_ID", build_id(item)),
            ("TB_CANCEL_REASON", reason(item)),
        ]
        .into_iter()
        .map(|(k, v)| (k.to_string(), v))
        .collect();
        // Where the command may write the builds it stopped, one name per line.
        let report = std::env::temp_dir().join(format!("tb-cancelled-{}-{}", std::process::id(), rand::random::<u32>()));
        let mut env = env;
        env.push(("TB_CANCELLED".into(), report.to_string_lossy().to_string()));
        let timeout = app.cfg.pr_builds.timeout_secs;
        let o = crate::proc::run_with(Path::new("/bin/sh"), &["-c".into(), cmd.to_string()], None, timeout, &env, None);
        let stopped = std::fs::read_to_string(&report).ok().map(|s| s.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect::<Vec<_>>());
        let _ = std::fs::remove_file(&report);
        let o = o.map_err(|_| (format!("the {provider} cancel command didn't finish in {timeout} seconds"), Again::Retry))?;
        if o.code != Some(0) {
            let why = command_said(&o.stderr, &o.stdout);
            // A command's guard on an empty build exits without a word: say which the board had no value for.
            let empty: Vec<&str> = env.iter().filter(|(k, v)| matches!(k.as_str(), "TB_BUILD_URL" | "TB_BUILD_ID") && v.is_empty()).map(|(k, _)| k.as_str()).collect();
            let empty = if empty.is_empty() { String::new() } else { format!(" ({} {} empty)", empty.join(" and "), if empty.len() == 1 { "was" } else { "were" }) };
            return Err((format!("the {provider} cancel command exited {}{empty}{}", o.code.unwrap_or(-1), if why.is_empty() { String::new() } else { format!(": {why}") }), Again::Retry));
        }
        return Ok(match stopped {
            Some(b) => (format!("the {provider} cancel command stopped {}", plural(b.len() as i64, "build")), Some(b)),
            None => (format!("the {provider} cancel command ran"), None),
        });
    }
    let host = s("host");
    if !prhost::watched(Some(&host)) || !(provider == host || provider.is_empty()) {
        let name = if provider.is_empty() { "this CI".to_string() } else { provider.clone() };
        return Err((format!("there's no cancel command for {name} in [pr_builds.cancel]"), Again::Never));
    }
    let h = prhost::host_for(app, &host).map_err(|e| (e, Again::Retry))?;
    let held = |e: String| match h.held_until() {
        Some(until) => (e, Again::Held(until)),
        None => (e, Again::Retry),
    };
    if let Some(until) = h.held_until() {
        return Err((format!("{} has the account rate-limited until {}", prhost::limit::label(&host), local_clock(Some(&iso(until)))), Again::Held(until)));
    }
    // A superseded push's cancel goes by its commit alone: by the PR's number it would stop the newest push's pull-request pipeline.
    let num = if item["only_head"] == true { 0 } else { item["num"].as_i64().unwrap_or(0) };
    let pr = PrRef { host: host.clone(), repo: s("repo"), num, url: s("url") };
    let spare = str_list(item.get("spare"));
    match h.cancel_builds(&pr, &s("head"), &spare) {
        // The host's own cancel says what it stopped: none stopped nothing, as on the Python board.
        Ok(Cancelled::Stopped(b)) => Ok((format!("stopped {}", plural(b.len() as i64, "build")), Some(b))),
        Ok(Cancelled::Unsupported(why)) => Err((why, Again::Never)),
        Err(e) => Err(held(e)),
    }
}

/// Why a cancel is asked for (`TB_CANCEL_REASON`): its `reason`, else "stopped" (`tb pr-builds stop`).
fn reason(item: &Value) -> String {
    item["reason"].as_str().map(str::trim).filter(|r| !r.is_empty()).unwrap_or("stopped").to_string()
}

/// What a failed cancel command said, for the cancel log: its stderr's last few lines (where curl, az
/// and the like say why), on one line; its stdout's when stderr is empty.
fn command_said(stderr: &str, stdout: &str) -> String {
    let lines = |t: &str| t.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect::<Vec<_>>();
    let out = { let e = lines(stderr); if e.is_empty() { lines(stdout) } else { e } };
    let last = &out[out.len().saturating_sub(CMD_LINES)..];
    one_line(&last.join(" · "), CMD_CHARS)
}

/// How many lines of a failed cancel command's output the cancel log keeps, and how many characters.
const CMD_LINES: usize = 5;
const CMD_CHARS: usize = 600;

fn short_head(item: &Value) -> String {
    item["head"].as_str().unwrap_or("").chars().take(8).collect()
}

/// The PR a cancel is for, as server.log and the give-up alert name it.
fn described(item: &Value) -> String {
    let num = item["num"].as_i64().unwrap_or(0);
    match item["task_id"].as_i64() {
        Some(t) => format!("{} PR #{num}", rf("task", t)),
        None if num > 0 => format!("{} PR #{num}", item["repo"].as_str().unwrap_or("")),
        None => format!("{} {}", item["repo"].as_str().unwrap_or(""), item["branch"].as_str().unwrap_or("")),
    }
}

/// ", build 123" for a cancel of one build.
fn build_named(item: &Value) -> String {
    let b = build_id(item);
    if b.is_empty() { String::new() } else { format!(", build {b}") }
}

/// Keeps a cancel (or a give-up, `ok: false`) in the recent list `tb pr-builds` shows: one entry per
/// build it stopped (`build`: its pipeline's name), else one for the cancel (`build`: the pipeline its
/// build event named, if any).
fn remember(app: &App, item: &Value, what: &str, ok: bool, builds: &[String]) -> Result<()> {
    let mut recent = setting(app, RECENT).as_array().cloned().unwrap_or_default();
    let entry = |build: Value| {
        json!({"at": now_iso(), "ok": ok, "what": what, "build": build, "task": item["task_id"].as_i64().map(|t| rf("task", t)),
               "repo": item["repo"], "num": item["num"], "branch": item["branch"], "head": item["head"],
               "follow_up": item["round"].as_i64().unwrap_or(0) > 0, "reason": item.get("reason").cloned().unwrap_or(Value::Null)})
    };
    if builds.is_empty() {
        recent.insert(0, entry(item.get("pipeline").cloned().unwrap_or(Value::Null)));
    } else {
        for b in builds.iter().rev() {
            recent.insert(0, entry(json!(b)));
        }
    }
    recent.truncate(RECENT_MAX);
    app.db.set_setting(RECENT, Some(&jdumps(&Value::Array(recent))))
}

fn cancelled(app: &App, item: &Value, what: &str, round: usize, builds: &[String]) -> Result<()> {
    remember(app, item, what, true, builds)?;
    let again = if round > 0 { " again" } else { "" };
    let Some(tid) = item["task_id"].as_i64() else { return Ok(()) };
    if round == 0 {
        mark_cancelled(app, item)?;
    }
    let t = board::get_task(app, tid)?;
    let why = match item["reason"].as_str().filter(|r| !r.is_empty()) {
        Some(r) => format!("Auto-cancel ({})", trigger_label(r)),
        None => "PR builds are stopped".to_string(),
    };
    board::log_event(app, tid, board::BOARD, "status", &format!("{why}: cancelled the builds of PR #{} at {}{}{again} ({what})", t.i0("pr_num"), short_head(item), build_named(item)))?;
    Ok(())
}

/// Notes a board task's push, and the build when it's one, as cancelled (`pr_flow.builds_cancelled`), so a
/// poll doesn't cancel it again.
fn mark_cancelled(app: &App, item: &Value) -> Result<()> {
    let Some(tid) = item["task_id"].as_i64() else { return Ok(()) };
    let t = board::get_task(app, tid)?;
    let mut done = flow(&t).get("builds_cancelled").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    let head = item["head"].as_str().unwrap_or("");
    done.insert(head.to_string(), json!(now_iso()));
    let build = build_id(item);
    if !build.is_empty() {
        done.insert(push_key(head, &build), json!(now_iso()));
    }
    prflow::merge_flow(app, tid, vec![("builds_cancelled", Value::Object(done))])?;
    Ok(())
}

fn gave_up(app: &App, item: &Value, tries: usize, why: &str) -> Result<()> {
    let task = item["task_id"].as_i64();
    let num = item["num"].as_i64().unwrap_or(0);
    let what = match task {
        Some(_) => format!("PR #{num}"),
        None if num > 0 => format!("{} PR #{num}", item["repo"].as_str().unwrap_or("")),
        None => format!("{} {}", item["repo"].as_str().unwrap_or(""), item["branch"].as_str().unwrap_or("")),
    };
    let lead = match item["reason"].as_str().filter(|r| !r.is_empty()) {
        Some(r) => format!("The board couldn't auto-cancel ({})", trigger_label(r)),
        None => "PR builds are stopped, but the board couldn't cancel".to_string(),
    };
    let text = format!(
        "{lead} the builds of {what} at {} after {}: {why}. Cancel them in the CI.",
        format!("{}{}", short_head(item), build_named(item)),
        if tries == 1 { "1 try".to_string() } else { format!("{tries} tries") }
    );
    remember(app, item, why, false, &[])?;
    if let Some(tid) = task {
        board::log_event(app, tid, board::BOARD, "status", &text)?;
    }
    let goal = match task {
        Some(t) => board::get_task(app, t)?.i("goal_id"),
        None => None,
    };
    dispatch::raise(app, &text, task, goal, Some(&format!("pr-builds:{}", item["key"].as_str().unwrap_or(""))), false)?;
    Ok(())
}

/// The owner's `pr.checks` / `pr.fix` hooks for a build on a PR the board doesn't read (GitLab, …),
/// once per push and event. A skip counts the push's checks as passed.
fn build_hooks(app: &App, t: &Row, state: &str, head: &str) -> Result<Option<String>> {
    let event = if is_running(state) {
        "pr.checks"
    } else if matches!(state, "failed" | "failure" | "error") {
        "pr.fix"
    } else {
        return Ok(None);
    };
    let key = format!("{event}:{head}");
    let f = flow(t);
    let mut hooked = f.get("hooked").and_then(|v| v.as_object()).cloned().unwrap_or_default();
    if hooked.contains_key(&key) || prflow::checks_skipped(&f, &json!({"head": head})).is_some() {
        return Ok(None);
    }
    let d = hooks::gate(app, event, t, json!({"head": head, "build_state": state}));
    hooked.insert(key, json!(now_iso()));
    let pr = format!("PR #{} for {}", t.i0("pr_num"), rf("task", t.id()));
    let mut changes = vec![("hooked", Value::Object(hooked))];
    let said = match &d {
        hooks::Decision::Go => "go",
        hooks::Decision::Skip { reason, .. } => {
            let mut skips = f.get("skip_checks").and_then(|v| v.as_object()).cloned().unwrap_or_default();
            skips.insert(if head.is_empty() { "*".into() } else { head.to_string() }, json!(reason));
            changes.push(("skip_checks", Value::Object(skips)));
            hooks::note(app, t.id(), &d.said(&format!("{pr}: its checks were skipped")))?;
            "skip"
        }
        hooks::Decision::Block { .. } => {
            let line = d.said(&format!("{pr} stopped at its failed build"));
            hooks::note(app, t.id(), &line)?;
            dispatch::add_alert(app, &line, Some(t.id()), t.i("goal_id"), None, Some("pr"))?;
            "block"
        }
    };
    prflow::merge_flow(app, t.id(), changes)?;
    Ok(Some(said.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_project_s_auto_cancel_reads_on_off_default_or_its_triggers() {
        assert_eq!(parse_auto(&json!("on")).unwrap(), Some(json!({"on": true})));
        assert_eq!(parse_auto(&json!(" OFF ")).unwrap(), Some(json!({"on": false})));
        assert_eq!(parse_auto(&json!("default")).unwrap(), None);
        assert_eq!(parse_auto(&Value::Null).unwrap(), None);
        assert_eq!(parse_auto(&json!("superseded, merged,changes-requested")).unwrap(), Some(json!({"on": true, "when": ["merged", "changes_requested", "superseded"]})), "in the board's order");
        assert!(parse_auto(&json!("merged,landed")).is_err());
        assert!(parse_auto(&json!(3)).is_err());
    }

    #[test]
    fn auto_cancel_triggers_toggle_one_by_one() {
        let c: PrBuildsConfig = toml::from_str("[auto_cancel]\non = true\nwhen = [\"Merged\", \"superseded\"]\n").unwrap();
        assert!(c.auto_cancel.on_for("merged") && c.auto_cancel.on_for("superseded"));
        assert!(!c.auto_cancel.on_for("task_failed"));
        let off = PrBuildsConfig::default().auto_cancel;
        assert_eq!(off.when.len(), TRIGGERS.len(), "every trigger by default");
        assert!(TRIGGERS.iter().all(|t| !off.on_for(t)), "but off until turned on");
    }

    #[test]
    fn an_auto_cancel_stops_only_the_checks_still_running_on_its_head() {
        let f: Row = serde_json::from_value(json!({"auto_cancelled": {"h1abc": {"reason": "merged", "settled": ["lint"]}}})).unwrap();
        let names = vec!["build".to_string(), "lint".to_string()];
        assert_eq!(auto_stopped(&f, &json!({"head": "h1abc"}), &names), vec!["build".to_string()]);
        assert_eq!(auto_stopped(&f, &json!({"head": "h1a"}), &names), vec!["build".to_string()], "a short sha is the same commit");
        assert!(auto_stopped(&f, &json!({"head": "h2"}), &names).is_empty(), "another push's checks count");
    }

    #[test]
    fn a_pr_s_own_branch_is_never_its_base() {
        assert!(own_branch("feat", "main"));
        assert!(!own_branch("main", "main") && !own_branch("Main", "main") && !own_branch("", "main"));
        assert!(same_head("abc123", "abc") && !same_head("", "abc") && !same_head("abd", "abc"));
    }

    #[test]
    fn reads_the_provider_from_a_build_link() {
        assert_eq!(provider_of("https://github.com/acme/web/actions/runs/123/job/4"), Some("github"));
        assert_eq!(provider_of("https://bitbucket.org/ws/repo/pipelines/results/77"), Some("bitbucket"));
        assert_eq!(provider_of("https://jenkins.example.com/job/x/1"), None);
        assert!(is_running("started") && !is_running("passed"));
        assert_eq!(provider_of("https://dev.azure.com/acme/web/_build/results?buildId=9"), Some("azure"));
    }

    #[test]
    fn a_cancel_s_reason_is_its_item_s_else_stopped() {
        assert_eq!(reason(&json!({"reason": "merged"})), "merged");
        assert_eq!(reason(&json!({"reason": "  "})), "stopped");
        assert_eq!(reason(&json!({"reason": null})), "stopped");
        assert_eq!(reason(&json!({})), "stopped");
    }

    #[test]
    fn a_failed_command_is_logged_by_its_stderr_s_last_lines() {
        assert_eq!(command_said("a\n\n b \nc\nd\ne\nf\n", "ignored"), "b · c · d · e · f");
        assert_eq!(command_said("", "only stdout\n"), "only stdout");
        assert_eq!(command_said(" \n", ""), "");
        assert!(command_said(&"x".repeat(2000), "").chars().count() <= CMD_CHARS);
    }
}

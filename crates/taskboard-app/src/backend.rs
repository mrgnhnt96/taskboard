//! The app's view of taskboardd.
//!
//! `Backend` is a thin seam over the board's JSON API (`crates/taskboardd/web/CONTRACT.md`
//! documents every shape). The real implementation (`Daemon`) speaks HTTP to the daemon on
//! `127.0.0.1:<port>/tasks/api`; the fake one (`TASKBOARD_BACKEND=fake`) runs the board itself
//! in-process on a seeded temp folder, with no runner, so the UI can be developed and
//! screenshotted without a daemon or Midna.
use serde_json::{Value, json};
use std::sync::Arc;
use std::time::Duration;
use taskboardd::api::{self, Query};
use taskboardd::app::App as Board;
use taskboardd::config::Config;

/// A failed call: the board's `{"error": …}` sentence, or why it couldn't be reached.
#[derive(Clone, Debug)]
pub struct CallError {
    /// The HTTP status (0: unreachable). The UI shows only `message`, as the web board did;
    /// tests check the status.
    #[cfg_attr(not(test), allow(dead_code))]
    pub status: u16,
    pub message: String,
    /// The board is up (it answered a quick check) but didn't answer this call in time.
    pub slow: bool,
}

impl std::fmt::Display for CallError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

pub type CallResult = Result<Value, CallError>;

pub trait Backend: Send + Sync + 'static {
    fn label(&self) -> &'static str;
    /// `GET /tasks/api/<path>?<query>`. Blocking; call from a background task.
    fn get(&self, path: &str, query: &[(&str, String)]) -> CallResult;
    /// `POST /tasks/api/<path>` with a JSON body. Blocking; call from a background task.
    fn post(&self, path: &str, body: Value) -> CallResult;
}

/// Pick the backend: `TASKBOARD_BACKEND=fake` for the in-process sample board, otherwise the daemon.
pub fn from_env() -> Arc<dyn Backend> {
    match std::env::var("TASKBOARD_BACKEND").as_deref() {
        Ok("fake") => Arc::new(Fake::new()),
        _ => Arc::new(Daemon::new()),
    }
}

// ------------------------------------------------------------------ daemon

pub struct Daemon {
    base: String,
    agent: ureq::Agent,
    /// Where the running daemon keeps this launch's app token (`taskboardd::apptoken`).
    token: Option<std::path::PathBuf>,
    /// The daemon's app socket (`taskboardd::apporigin`), where the app's posts go: a team-signed
    /// daemon takes them as the app's from the signed app only. None with `TASKBOARD_URL`.
    socket: Option<std::path::PathBuf>,
    /// Why the board was last out of reach (None: it answered). Logged when it changes, not on
    /// every poll.
    down: std::sync::Mutex<Option<String>>,
    /// For the quick check that tells a slow board from a down one (`GET /info`, no database).
    probe: ureq::Agent,
}

/// How long the quick check waits: the board's cheapest call, so a live board answers well inside it.
const PROBE: Duration = Duration::from_secs(3);

fn probe_agent() -> ureq::Agent {
    ureq::AgentBuilder::new().timeout_connect(PROBE).timeout(PROBE).build()
}

impl Daemon {
    #[cfg(test)]
    pub fn at(base: &str) -> Daemon {
        Daemon { base: base.into(), agent: ureq::AgentBuilder::new().timeout_connect(Duration::from_millis(300)).timeout(Duration::from_millis(500)).build(), token: None, socket: None, down: Default::default(), probe: probe_agent() }
    }

    pub fn new() -> Daemon {
        let cfg = Config::load().ok();
        let host = cfg.as_ref().map(|c| c.host.clone()).unwrap_or_else(|| "127.0.0.1".into());
        let port = cfg.as_ref().map(|c| c.port).unwrap_or(8792);
        let base = std::env::var("TASKBOARD_URL").ok().map(|u| u.trim_end_matches('/').trim_end_matches("/tasks").to_string());
        Daemon {
            socket: if base.is_some() { None } else { cfg.as_ref().map(taskboardd::apporigin::socket_path) },
            base: base.unwrap_or_else(|| format!("http://{host}:{port}")),
            agent: ureq::AgentBuilder::new().timeout_connect(Duration::from_secs(2)).timeout(Duration::from_secs(20)).build(),
            token: cfg.as_ref().map(taskboardd::apptoken::path),
            down: Default::default(),
            probe: probe_agent(),
        }
    }

    fn answer(&self, path: &str, r: Result<ureq::Response, ureq::Error>) -> CallResult {
        if !matches!(r, Err(ureq::Error::Transport(_))) {
            self.reached();
        }
        match r {
            // As the web board's `api()`: an OK answer that isn't JSON is just empty.
            Ok(resp) => Ok(resp.into_json::<Value>().unwrap_or(Value::Null)),
            Err(ureq::Error::Status(code, resp)) => {
                let msg = resp.into_json::<Value>().ok().and_then(|v| v["error"].as_str().map(str::to_string));
                Err(CallError { status: code, message: msg.unwrap_or_else(|| format!("The board answered {code}.")), slow: false })
            }
            Err(ureq::Error::Transport(t)) => {
                let mut why = t.kind().to_string();
                if let Some(m) = t.message() {
                    why += &format!(": {m}");
                }
                if let Some(s) = std::error::Error::source(&t) {
                    why += &format!(": {s}");
                }
                Err(if self.alive() { self.slow(path, why) } else { self.unreachable(path, why) })
            }
        }
    }

    /// The quick check: the board answers `GET /info` (any answer: it's serving).
    fn alive(&self) -> bool {
        match self.probe.get(&format!("{}/tasks/api/info", self.base)).call() {
            Ok(_) | Err(ureq::Error::Status(..)) => true,
            Err(ureq::Error::Transport(_)) => false,
        }
    }

    /// The board is up but this call timed out (or its connection broke): busy, not gone, so it
    /// isn't registered again as a down one would be.
    fn slow(&self, path: &str, why: String) -> CallError {
        let why = format!("slow: {why}");
        let mut down = self.down.lock().unwrap_or_else(|e| e.into_inner());
        if down.as_deref() != Some(why.as_str()) {
            crate::log::info(format!("the board at {} is up but slow to answer ({path}): {why}", self.base));
            *down = Some(why);
        }
        CallError { status: 0, message: "The board is running but slow to answer.".into(), slow: true }
    }

    /// The UI's "can't reach" error; the real reason goes to `app.log` when it's new.
    fn unreachable(&self, path: &str, why: String) -> CallError {
        let mut down = self.down.lock().unwrap_or_else(|e| e.into_inner());
        if down.as_deref() != Some(why.as_str()) {
            crate::log::info(format!("can't reach the board at {} ({path}): {why}", self.base));
            *down = Some(why);
        }
        crate::install::daemon_unreachable();
        CallError { status: 0, message: "Can’t reach the board.".into(), slow: false }
    }

    fn reached(&self) {
        if self.down.lock().unwrap_or_else(|e| e.into_inner()).take().is_some() {
            crate::log::info(format!("reached the board at {} again", self.base));
        }
    }
}

impl Backend for Daemon {
    fn label(&self) -> &'static str {
        "daemon"
    }


    fn get(&self, path: &str, query: &[(&str, String)]) -> CallResult {
        let mut req = self.agent.get(&format!("{}/tasks/api/{path}", self.base)).set("Accept", "application/json");
        for (k, v) in query {
            req = req.query(k, v);
        }
        self.answer(path, req.call())
    }

    fn post(&self, path: &str, body: Value) -> CallResult {
        // `X-Task-Board-From: app`: the owner's own click, which the board takes for what only the
        // owner may do (Start, a wave's review stop) when it comes from this signed app on the app
        // socket, or, from a daemon with no team signature, with this launch's app token. The token is
        // read each time, so a restarted daemon's new one is picked up.
        let token = self.token.as_deref().and_then(taskboardd::apptoken::read);
        if let Some(sock) = self.socket.as_deref().filter(|s| taskboardd::apporigin::is_there(s)) {
            let mut headers = vec![("X-Task-Board", "1"), ("X-Task-Board-From", "app")];
            if let Some(t) = token.as_deref() {
                headers.push(("X-Task-Board-Token", t));
            }
            let bytes = serde_json::to_vec(&body).unwrap_or_default();
            // A stale socket (nothing listens) falls back to the port; a post that got there doesn't
            // go twice.
            match taskboardd::apporigin::post(sock, path, &headers, &bytes, Duration::from_secs(20)) {
                Ok((status, answer)) => {
                    self.reached();
                    return socket_answer(status, &answer);
                }
                Err(e) if matches!(e.kind(), std::io::ErrorKind::NotFound | std::io::ErrorKind::ConnectionRefused) => {}
                Err(e) => {
                    let why = format!("app socket {}: {e}", sock.display());
                    return Err(if self.alive() { self.slow(path, why) } else { self.unreachable(path, why) });
                }
            }
        }
        let mut req = self.agent.post(&format!("{}/tasks/api/{path}", self.base)).set("X-Task-Board", "1").set("X-Task-Board-From", "app");
        if let Some(token) = token {
            req = req.set("X-Task-Board-Token", &token);
        }
        self.answer(path, req.send_json(body))
    }
}

/// An answer from the app socket, read as `Daemon::answer` reads one from the port.
fn socket_answer(status: u16, body: &[u8]) -> CallResult {
    let v = serde_json::from_slice::<Value>(body).ok();
    if (200..300).contains(&status) {
        return Ok(v.unwrap_or(Value::Null));
    }
    let msg = v.and_then(|v| v["error"].as_str().map(str::to_string));
    Err(CallError { status, message: msg.unwrap_or_else(|| format!("The board answered {status}.")), slow: false })
}

// ------------------------------------------------------------------ fake

/// The real board code on a throwaway seeded folder: every API call goes straight to
/// `api::dispatch`, so the fake can never drift from the daemon's shapes.
pub struct Fake {
    board: Arc<Board>,
    dir: std::path::PathBuf,
}

impl Fake {
    pub fn new() -> Fake {
        // One folder per board: tests open many in one process, in parallel.
        static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!("taskboard-fake-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("fake board folder");
        let mut cfg = Config::for_tests(&dir);
        cfg.owner = "Alex".into();
        let jira = std::env::var("TASKBOARD_FAKE_JIRA").is_ok();
        if jira {
            cfg.jira.site = "acme.atlassian.net".into();
            cfg.jira.project = "WEB".into();
        }
        let board = Board::new(cfg, false).expect("fake board");
        if let Err(e) = taskboardd::seed::seed(&board) {
            eprintln!("taskboard-app: seeding the fake board failed: {}", e.message);
        }
        seed_sessions(&board);
        seed_attachments(&board, &dir);
        if std::env::var("TASKBOARD_FAKE_RELEASES").is_ok() {
            seed_releases(&board);
        }
        if std::env::var("TASKBOARD_FAKE_LINES").is_ok() {
            seed_lines(&board);
        }
        // Dev: `TASKBOARD_FAKE_PLAN=B2,B3` plans the Backlog's new goal for those issues (waves by rule).
        if let Ok(ids) = std::env::var("TASKBOARD_FAKE_PLAN") {
            let ids: Vec<&str> = ids.split(',').map(str::trim).filter(|r| !r.is_empty()).collect();
            if let Err(e) = api::dispatch(&board, "POST", "backlog/plan", &Query::new(), &json!({"ids": ids})) {
                eprintln!("taskboard-app: planning the fake backlog failed: {}", e.message);
            }
        }
        if std::env::var("TASKBOARD_FAKE_PLAN_REVIEW").is_ok() {
            seed_plan_review(&board);
        }
        if std::env::var("TASKBOARD_FAKE_STOPPED").is_ok() {
            seed_stopped(&board);
        }
        if std::env::var("TASKBOARD_FAKE_NEEDS").is_ok() {
            seed_needs(&board);
        }
        if std::env::var("TASKBOARD_FAKE_STOPS").is_ok() {
            seed_stops(&board);
        }
        if std::env::var("TASKBOARD_FAKE_RECAPS").is_ok() {
            seed_recaps(&board);
        }
        if std::env::var("TASKBOARD_FAKE_PANEL").is_ok() {
            seed_panel(&board);
        }
        if std::env::var("TASKBOARD_FAKE_SLOTS").is_ok() {
            seed_slots(&board);
        }
        if std::env::var("TASKBOARD_FAKE_GRANTS").is_ok() {
            seed_grants(&board);
        }
        if std::env::var("TASKBOARD_FAKE_WAIT").is_ok() {
            seed_wait(&board);
        }
        if std::env::var("TASKBOARD_FAKE_BIG_GOAL").is_ok() {
            seed_big_goal(&board);
        }
        if std::env::var("TASKBOARD_FAKE_MANY").is_ok() {
            seed_many(&board);
        }
        if std::env::var("TASKBOARD_FAKE_ASKS").is_ok() {
            seed_asks(&board);
        }
        if jira {
            seed_jira(&board);
        }
        if std::env::var("TASKBOARD_FAKE_WIDGETS").is_ok() {
            seed_widgets(&board);
        }
        if std::env::var("TASKBOARD_FAKE_QUIET").is_ok() {
            let _ = taskboardd::dispatch::add_alert_keyed(&board, "T5: no update for 40 minutes", Some(5), None, "quiet:T5");
        }
        Fake { board, dir }
    }
}

#[cfg(test)]
impl Fake {
    /// The board itself, for setting up what the API can't (a long log).
    pub fn app(&self) -> &Board {
        &self.board
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Backend for Fake {
    fn label(&self) -> &'static str {
        "fake"
    }


    fn get(&self, path: &str, query: &[(&str, String)]) -> CallResult {
        if let Some(v) = canned_phones(path) {
            return Ok(v);
        }
        let q: Query = query.iter().map(|(k, v)| (k.to_string(), v.clone())).collect();
        api::dispatch(&self.board, "GET", path, &q, &json!({})).map_err(|e| CallError { status: e.status, message: e.message, slow: false })
    }

    fn post(&self, path: &str, body: Value) -> CallResult {
        if let Some(v) = canned_phones(path) {
            return Ok(v);
        }
        let q: Query = [(api::FROM.to_string(), "app".to_string())].into_iter().collect();
        api::dispatch(&self.board, "POST", path, &q, &body).map_err(|e| CallError { status: e.status, message: e.message, slow: false })
    }
}

/// Dev: `TASKBOARD_FAKE_PHONES=<file>` answers the phone routes from a JSON object of path to answer,
/// so Settings › Phones shows any state without this Mac listening for phones.
fn canned_phones(path: &str) -> Option<Value> {
    if !path.starts_with("phones") {
        return None;
    }
    let file = std::env::var("TASKBOARD_FAKE_PHONES").ok()?;
    serde_json::from_str::<Value>(&std::fs::read_to_string(file).ok()?).ok()?.get(path).cloned()
}

/// The sign-in goal's files: its own design and doc, and screenshots, a video and results on its
/// tasks (the images are drawn into the board's folder so their previews show).
fn seed_attachments(board: &Board, dir: &std::path::Path) {
    use taskboardd::board::{OWNER, add_attachment};
    let shot = |name: &str, tone: [u8; 3]| -> String {
        let path = dir.join(name);
        let img = image::RgbImage::from_fn(720, 450, |x, y| {
            let band = if y < 54 { 0.55 } else if x < 160 { 0.85 } else { 1.0 };
            image::Rgb(tone.map(|c| (c as f32 * band) as u8))
        });
        let _ = img.save(&path);
        path.to_string_lossy().into_owned()
    };
    let task = |title: &str| -> Option<i64> {
        let row = board.db.q1("SELECT id FROM tasks WHERE title = ?", taskboardd::p![title]).ok()??;
        row["id"].as_i64()
    };
    let Some(goal) = board.db.q1("SELECT id FROM goals WHERE name = 'Faster sign-in'", vec![]).ok().flatten().and_then(|r| r["id"].as_i64()) else {
        return;
    };
    let on_goal: [(&str, &str, &str, &str); 2] = [
        ("https://claude.ai/artifact/sign-in-concepts", "Sign-in concepts", "design", ""),
        ("https://example.com/docs/sign-in-budget", "Latency budget", "doc", "Where each of the 900 ms goes."),
    ];
    for (url, title, kind, summary) in on_goal {
        let _ = add_attachment(board, OWNER, url, title, kind, summary, None, Some(goal));
    }
    let before = shot("sign-in-before.png", [214, 222, 236]);
    let after = shot("sign-in-after.png", [206, 232, 220]);
    let on_tasks = [
        ("Measure the sign-in path", before.as_str(), "Sign-in before", "evidence", "2.4 s from tap to home."),
        ("Measure the sign-in path", "https://example.com/traces/sign-in.csv", "Trace timings", "results", ""),
        ("Batch the session writes", after.as_str(), "Sign-in after", "evidence", "0.8 s with the writes batched."),
        ("Batch the session writes", "~/Movies/sign-in-walkthrough.mov", "Walkthrough", "evidence", ""),
        ("Write up the numbers", "https://example.com/docs/sign-in-numbers", "The numbers", "doc", ""),
    ];
    for (t, url, title, kind, summary) in on_tasks {
        if let Some(id) = task(t) {
            let _ = add_attachment(board, OWNER, url, title, kind, summary, Some(id), None);
        }
    }
}

/// A few live terminals for search and the board's terminal strip.
fn seed_sessions(board: &Board) {
    use taskboardd::util::now_iso;
    let now = now_iso();
    let rows = [
        ("fake-s1", "T2 Sign in with a passkey", "webapp", "working", Some(2i64)),
        ("fake-s2", "T3 Settings page: manage passkeys", "webapp", "needs", Some(3)),
        ("fake-s3", "api shell", "api", "idle", None),
    ];
    for (id, name, project, status, task) in rows {
        let _ = board.db.insert(
            "sessions",
            taskboardd::fields!["id" => id, "name" => name, "project" => project, "project_path" => format!("/tmp/{project}"),
                                "status" => status, "agent" => "claude", "last_activity" => now.clone(), "seen_at" => now.clone(),
                                "branch" => "feature/passkeys"],
        );
        if let Some(t) = task {
            let _ = board.db.x("UPDATE tasks SET session_id = ?, session_name = ? WHERE id = ?", taskboardd::p![id, name, t]);
        }
    }
}

/// Dev (`TASKBOARD_FAKE_WIDGETS=1`): nine widgets of every kind on the Days page, each run once.
fn seed_widgets(board: &Board) {
    let series = r#"{"series":[{"label":"Mon","value":3},{"label":"Tue","value":5},{"label":"Wed","value":2},{"label":"Thu","value":6},{"label":"Fri","value":4}]}"#;
    let list = r#"[{"title":"Fix the login redirect","sub":"webapp #412"},{"title":"Bump the SDK","sub":"mobile #88"},{"title":"Retry flaky upload","sub":"webapp #415"}]"#;
    let widgets = [
        ("prs", "PRs I'm reviewing", "echo 3".to_string(), "count"),
        ("ci", "CI minutes today", "echo 42".to_string(), "count"),
        ("bugs", "Open bugs", "echo 17".to_string(), "count"),
        ("deploys", "Deploys this week", format!("echo '{series}'"), "bars"),
        ("latency", "p95 latency", format!("echo '{series}'"), "line"),
        ("queue", "Review queue", format!("echo '{list}'"), "list"),
        ("signups", "Signups", "echo 128".to_string(), "count"),
        ("errors", "Errors by day", format!("echo '{series}'"), "bars"),
        ("todo", "My open PRs", format!("echo '{list}'"), "list"),
    ];
    for (id, title, run, show) in widgets {
        let body = json!({"id": id, "title": title, "run": run, "every": "1h", "show": show});
        if let Err(e) = api::dispatch(board, "POST", "widgets", &Query::new(), &body) {
            eprintln!("taskboard-app: adding the fake {id} widget failed: {}", e.message);
        }
        let _ = api::dispatch(board, "POST", &format!("widgets/{id}/run"), &Query::new(), &json!({}));
    }
}

/// Dev (`TASKBOARD_FAKE_STOPPED=1`): the passkeys goal's T2 and T3 lose their terminals to a
/// close by hand, for Needs you's Stopped line.
fn seed_stopped(board: &Board) {
    use taskboardd::board::{self, CLOSED_BY_YOU, MIDNA};
    for t in [2, 3] {
        let _ = board::update_task(board, t, taskboardd::fields!["status" => "needs", "needs_reason" => "lost", "lost" => 1, "question" => null, "session_id" => null]);
        let _ = board::log_event(board, t, MIDNA, "status", &format!("Terminal ended ({CLOSED_BY_YOU}) before the task was done"));
    }
}

/// GitHub, Slack and Jira connected (the sandbox's sample answers), with QA comments on.
fn seed_jira(board: &Board) {
    let _ = board.db.set_setting("qa_on", Some("1"));
    for (id, body) in [("github", json!({"token": "ghp_sample"})), ("slack", json!({"token": "xoxp-sample"})), ("jira", json!({"email": "sample@example.com", "token": "ATATT-sample"}))] {
        if let Err(e) = api::dispatch(board, "POST", &format!("accounts/{id}"), &Query::new(), &body) {
            eprintln!("taskboard-app: connecting the fake {id} account failed: {}", e.message);
        }
    }
}

/// Dev (`TASKBOARD_FAKE_SLOTS=1`): webapp's worktree pool, keeping 1 to 4 slots: slot-1 held by
/// T2, slot-2 and slot-3 free.
fn seed_slots(board: &Board) {
    let now = taskboardd::util::now_iso();
    for (n, task) in [(1, Some(2i64)), (2, None), (3, None)] {
        let _ = board.db.insert(
            "worktree_slots",
            taskboardd::fields!["repo" => "/tmp/webapp", "n" => n, "path" => format!("/tmp/webapp/.claude/worktrees/slot-{n}"), "project" => "webapp", "task_id" => task, "made_at" => now.clone(), "used_at" => now.clone()],
        );
    }
    let _ = api::dispatch(board, "POST", "/projects/webapp", &Query::new(), &json!({"min_slots": 1, "max_slots": 4, "idle_trim_days": 3, "idle_remove_days": 7}));
}

/// Dev (`TASKBOARD_FAKE_WAIT=1`): webapp's "Re-measure and compare" parked until three hours from
/// now, and "Batch the session writes" past its resume time by the grace period, so it needs you.
fn seed_wait(board: &Board) {
    use taskboardd::{board as b, fields, util::RowExt};
    let at = |mins: i64| (chrono::Utc::now() + chrono::Duration::minutes(mins)).format("%Y-%m-%dT%H:%M:00Z").to_string();
    let id = |title: &str| board.db.q("SELECT * FROM tasks WHERE title = ?", taskboardd::p![title]).ok().and_then(|r| r.first().map(|t| t.id()));
    if let Some(t) = id("Re-measure and compare") {
        let _ = b::update_task(board, t, fields!["status" => "working", "started_at" => at(-52), "latest" => "Nothing more can be checked before the 5:00 PM benchmark run."]);
        let _ = board.db.x("UPDATE tasks SET waiting_until = ?, resume_plan = ? WHERE id = ?",
                           taskboardd::p![at(180), "Read the 5:00 PM benchmark run, then compare it with the numbers from before the change.", t]);
    }
    if let Some(t) = id("Batch the session writes") {
        let _ = board.db.x("UPDATE tasks SET waiting_until = ?, resume_plan = ? WHERE id = ?",
                           taskboardd::p![at(-20), "Read the overnight load test, then batch the remaining writes.", t]);
    }
    // Both in terminals left idle while they wait.
    let now = taskboardd::util::now_iso();
    for (sid, title) in [("fake-w1", "Re-measure and compare"), ("fake-w2", "Batch the session writes")] {
        let Some(t) = id(title) else { continue };
        let name = format!("T{t} {title}");
        let _ = board.db.insert("sessions", fields!["id" => sid, "name" => name.clone(), "project" => "webapp", "project_path" => "/tmp/webapp", "status" => "idle",
                                                    "agent" => "claude", "last_activity" => now.clone(), "seen_at" => now.clone(), "branch" => "feature/latency"]);
        let _ = board.db.x("UPDATE tasks SET session_id = ?, session_name = ? WHERE id = ?", taskboardd::p![sid, name, t]);
    }
    let _ = board.db.tx(|| taskboardd::wait_until::sweep(board));
}

/// Dev (`TASKBOARD_FAKE_GRANTS=1`): T5's Midna grants: a Slack post the owner confirmed, which its
/// terminal's rule let through three times, and a push an agent asked for, waiting on the owner.
fn seed_grants(board: &Board) {
    use taskboardd::task_grants::add;
    let _ = add(board, 5, &["tool:mcp__slack__chat_post*".into()], true, "");
    let _ = add(board, 5, &["command:git push origin *".into()], false, "");
    let now = taskboardd::util::now_iso();
    let _ = board.db.insert(
        "task_grant_rules",
        taskboardd::fields!["rule_id" => "r_seed", "grant_id" => 1, "session_id" => "s1", "at" => now.clone(), "fired" => 3, "last_fired_at" => now],
    );
}

/// Dev (`TASKBOARD_FAKE_PANEL=1`): the task panel's need boxes: a lost task that looks finished,
/// PRs waiting on your review, rebasing and stopped, one merged without its note for testers, and a human task waiting on a task with a PR.
fn seed_panel(board: &Board) {
    use taskboardd::{board as b, fields, human, util};
    let post = |body: Value| api::dispatch(board, "POST", "/tasks", &Query::new(), &body).ok().and_then(|v| v["id"].as_i64());
    let mk = |title: &str| post(json!({"title": title, "detail": "Sample work.", "project": "webapp", "pickup": "new"}));
    let now = util::now_iso();
    let ago = |mins: i64| (chrono::Utc::now() - chrono::Duration::minutes(mins)).format("%Y-%m-%dT%H:%M:%SZ").to_string();
    if let Some(t) = mk("Release v0.2.0") {
        let found = json!({"lost_at": ago(20), "found": [{"what": "Tag v0.2.0", "at": ago(30)},
                                                       {"what": "Release v0.2.0 published", "at": ago(25), "url": "https://github.com/acme/webapp/releases/tag/v0.2.0"}]});
        let _ = b::update_task(board, t, fields!["status" => "needs", "needs_reason" => "lost", "lost" => 1, "started_at" => ago(90),
                                                 "latest" => "Published the release notes.", "looks_finished" => found.to_string()]);
    }
    let checks = json!({"checks": [{"name": "ci", "state": "SUCCESS"}], "running": 0});
    let pr = |title: &str, num: i64, phase: &str, flow: Value| {
        let t = mk(title)?;
        let _ = b::update_task(board, t, fields!["status" => "done", "started_at" => ago(180), "finished_at" => ago(40), "summary" => "Ready for review.",
                                                 "pr_repo" => "acme/webapp", "pr_num" => num, "pr_url" => format!("https://github.com/acme/webapp/pull/{num}"),
                                                 "pr_state" => "OPEN", "pr_title" => title, "pr_phase" => phase, "pr_flow" => flow.to_string()]);
        Some(t)
    };
    pr("Passkey sign-in button", 44, "review", json!({"rec": checks}));
    pr("Rename the auth helpers", 45, "rebase", json!({"rec": checks}));
    pr("Fix the flaky login test", 46, "fix", json!({"rec": {"checks": [{"name": "e2e", "state": "FAILURE"}], "failed": ["e2e"], "running": 0},
                                                       "stopped": {"at": ago(8), "message": "Tests still fail on CI only. Should I skip the e2e suite for this PR?", "asked": true}}));
    // Merged without a note for testers, its ticket waiting for one: the panel offers Write the note.
    if let Some(t) = pr("Passkey sign-in on the account page", 48, "merged", json!({})) {
        let _ = b::update_task(board, t, fields!["pr_state" => "MERGED", "merged_note_wait" => ago(30)]);
    }
    let signing = mk("Set up signing");
    if let Some(s) = signing {
        let _ = b::update_task(board, s, fields!["status" => "working", "started_at" => ago(50), "pr_repo" => "acme/webapp", "pr_num" => 47,
                                                 "pr_url" => "https://github.com/acme/webapp/pull/47", "pr_state" => "OPEN", "pr_title" => "Set up signing"]);
    }
    if let (Some(h), Some(s)) = (mk("Upload the signing certificate"), signing) {
        let _ = b::update_task(board, h, fields!["kind" => human::KIND, "status" => "queued",
                                                 "detail" => "1. Open the developer account.\n2. Upload the certificate.", "waits_for" => json!([s]).to_string(), "updated_at" => now]);
    }
}

/// Dev (`TASKBOARD_FAKE_NEEDS=1`): Needs you's Decide and Your to-dos filled, and two items on Later.
fn seed_needs(board: &Board) {
    use taskboardd::{board as b, dispatch, fields, human, util};
    let post = |path: String, body: Value| api::dispatch(board, "POST", &path, &Query::new(), &body).unwrap_or(Value::Null);
    let goal = |name: &str| post("/goals".into(), json!({"name": name, "project": "webapp"}))["id"].as_i64();
    let miss = |g: i64, name: &str, title: &str| {
        let now = util::now_iso();
        let Ok(id) = board.db.insert("issues", fields!["project" => "webapp", "goal_id" => g, "kind" => "gap", "title" => title, "said" => title, "how" => "Found while checking the goal.",
                                                       "source" => "terminal", "state" => "open", "misses_goal" => 1, "created_at" => now, "updated_at" => now]) else { return };
        let _ = dispatch::add_alert_keyed(board, &format!("{name} misses its done-when: {title} (B{id})"), None, Some(g), &b::miss_key(id));
    };
    let todo = |title: &str, goal: Option<i64>| {
        let t = post("/tasks".into(), json!({"title": title, "detail": "1. Open the account page.\n2. Copy the key.", "project": "webapp", "pickup": "new"}))["id"].as_i64()?;
        let _ = b::update_task(board, t, taskboardd::fields!["kind" => human::KIND, "status" => "queued", "goal_id" => goal]);
        // The fake runs no runner, so it does the runner's turn that puts a to-do on Needs you.
        let _ = human::ready(board, &b::get_task(board, t).ok()?);
        Some(t)
    };
    let replay = "Picto: every error replay shows the 30 s before it";
    let accuracy = "Picto: dashboard and replay accuracy";
    if let (Some(g1), Some(g2)) = (goal(replay), goal(accuracy)) {
        for title in ["Dashboard counts drift from the event log", "Replay misses the first click", "Export skips the last frame"] {
            miss(g1, replay, title);
        }
        for title in ["Accuracy page shows last week's sample", "Replay speed resets on reload"] {
            miss(g2, accuracy, title);
        }
    }
    let _ = dispatch::raise(board, "Release 11.05.26 for revali was dropped", None, None, Some("release-dropped"), false);
    let first = todo("Create the Oracle Cloud account", Some(1));
    todo("Send the signing key to the build machine", None);
    let held = post("/tasks".into(), json!({"title": "Deploy to Oracle Cloud", "detail": "Ship it.", "project": "webapp", "pickup": "new"}))["id"].as_i64();
    if let (Some(h), Some(t)) = (first, held) {
        let _ = b::update_task(board, t, fields!["waits_for" => json!([h]).to_string()]);
    }
    for title in ["Renew the Apple certificate", "Sign the data agreement"] {
        let alert = todo(title, None).and_then(|t| dispatch::alerts(board).into_iter().find(|a| a["task_id"].as_i64() == Some(t)));
        if let Some(id) = alert.as_ref().and_then(|a| a["id"].as_str()) {
            post(format!("/alerts/{id}/snooze"), json!({"until": "next_week"}));
        }
    }
}

/// Dev (`TASKBOARD_FAKE_ASKS=1`): eight more agents waiting on Needs you across goals and projects:
/// long questions, long answers, a multi-select and a two-question picker, one with no choices, one
/// whose terminal is gone, and waits from minutes to most of a day.
fn seed_asks(board: &Board) {
    use taskboardd::{board as b, fields, ops, util};
    let ago = |s: f64| util::iso(util::now_ts() - s);
    let goal = |name: &str, project: &str| ops::new_goal(board, &json!({"name": name, "project": project, "outcome": "it works end to end", "run_in_order": false})).ok().and_then(|g| g["id"].as_i64());
    let one = |q: &str, opts: &[(&str, &str)]| json!({"picker": false, "questions": [{"question": q, "header": "", "multi": false, "options": opts.iter().map(|(l, d)| json!({"label": l, "description": d})).collect::<Vec<_>>()}]});
    let checkout = goal("Checkout redesign", "webapp");
    let push = goal("Push notifications for replies and mentions", "mobile");
    let limits = goal("Rate limits on the public API", "api");
    let asks: Vec<(&str, &str, Option<i64>, &str, Value, f64, bool)> = vec![
        ("Pick the card form layout", "webapp", checkout,
         "The new card form doesn't fit the narrow checkout column at 360px. Should the expiry and CVC fields stack under the card number, or should the whole form move to a two-step flow where the card number comes first and the rest follows on its own screen?",
         one("", &[("Stack the fields", "Expiry and CVC go under the card number on narrow screens; one screen, a longer form."),
                   ("Two steps", "Card number first, then expiry, CVC and the billing address on a second screen. Adds a tap."),
                   ("Keep the current form and let it scroll sideways on the narrowest phones we still support", "")]),
         600.0, true),
        ("Retry declined payments", "webapp", checkout,
         "Stripe says some declines are soft and can be retried. Which of these should the checkout retry by itself before it tells the customer?",
         json!({"picker": true, "questions": [{"question": "Which declines should retry by themselves?", "header": "Retries", "multi": true, "options": [
             {"label": "Insufficient funds", "description": "Retry once after 10 seconds."},
             {"label": "Processing error", "description": "Retry twice with a short back-off."},
             {"label": "Issuer not available", "description": "Retry once; the bank is often back within a minute."},
             {"label": "Do not honor", "description": ""}]}]}),
         2700.0, true),
        ("Group notifications by thread", "mobile", push,
         "Should a burst of replies in one thread show as one notification that updates, or as one notification per reply? And how long should the app wait before it sends the grouped one?",
         json!({"picker": true, "questions": [
             {"question": "How should replies in one thread show?", "header": "Grouping", "multi": false, "options": [
                 {"label": "One that updates", "description": "Shows the newest reply and a count."},
                 {"label": "One per reply", "description": "Every reply makes its own sound."}]},
             {"question": "How long should it wait before sending?", "header": "Delay", "multi": false, "options": [
                 {"label": "No wait", "description": ""}, {"label": "30 seconds", "description": "Catches most bursts."}, {"label": "2 minutes", "description": ""}]}]}),
         5400.0, true),
        ("Quiet hours for mentions", "mobile", push,
         "Mentions currently ignore quiet hours. Do you want mentions held until quiet hours end like every other notification, or should a direct mention still come through at night?",
         one("", &[("Hold them", "Mentions wait until quiet hours end."), ("Let them through", "A direct mention still makes a sound at night.")]),
         9000.0, false),
        ("Limits per key or per account", "api", limits,
         "The rate limiter can count requests per API key or per account. Per key is simpler and matches what most customers expect, but one customer runs forty keys against the same account and would get forty times the limit. Which should it count, and should I write the migration note for that customer now or after the change ships?",
         one("", &[("Per account", "Every key on an account shares one limit."), ("Per key", "Each key gets its own limit; the forty-key customer keeps their headroom."),
                   ("Per key, with an account cap", "Each key has a limit and the account has a higher one on top.")]),
         14400.0, true),
        ("Retry-After header", "api", limits,
         "When a request is refused, should the response say when to try again? I'd like to add Retry-After, but our older SDKs read any unknown header as an error and would crash. Tell me how you'd like to handle the old SDKs and I'll go from there.",
         json!(null), 21600.0, true),
        ("Move the help center search", "docs", None,
         "Search on the help center sits under the hero image and nobody finds it. Should it move into the top bar?",
         one("", &[("Top bar", ""), ("Leave it", "")]),
         32400.0, true),
        ("Back up to a second region", "ops", None,
         "Nightly backups go to one region. A second copy in another region costs about $40 a month more. Should I set it up?",
         one("", &[("Yes, set it up", "About $40 a month."), ("Not now", "")]),
         64800.0, true),
    ];
    for (n, (title, project, g, question, ask, age, terminal)) in asks.into_iter().enumerate() {
        let c = ops::new_task(board, &json!({"title": title, "detail": "Sample work.", "project": project, "goal_id": g, "wave": 1,
                                             "status": "queued", "pickup": {"mode": "manual"}, "not_backlog": true}), b::OWNER, None);
        let Some(id) = c.ok().and_then(|c| c["id"].as_i64()) else { continue };
        let ask = if ask.is_null() { String::new() } else { ask.to_string() };
        let _ = b::update_task(board, id, fields!["status" => "needs", "started_at" => ago(age + 1800.0), "needs_reason" => "question", "question" => question, "ask" => ask]);
        if terminal {
            let (sid, name, now) = (format!("fake-a{n}"), format!("T{id} {title}"), util::now_iso());
            let _ = board.db.insert("sessions", fields!["id" => sid.clone(), "name" => name.clone(), "project" => project, "project_path" => format!("/tmp/{project}"), "status" => "idle",
                                                        "agent" => "claude", "last_activity" => now.clone(), "seen_at" => now, "branch" => "feature/sample"]);
            let _ = board.db.x("UPDATE tasks SET session_id = ?, session_name = ? WHERE id = ?", taskboardd::p![sid, name, id]);
        }
        let _ = board.db.x("UPDATE tasks SET updated_at = ? WHERE id = ?", taskboardd::p![ago(age), id]);
    }
}

/// Dev (`TASKBOARD_FAKE_BIG_GOAL=1`): a goal with eight waves of six tasks, the first six done, the
/// seventh running and the eighth to come, and a few backlog issues, for the goal page's folded
/// waves, chips, search and Backlog.
fn seed_big_goal(board: &Board) {
    use taskboardd::{board as b, fields, ops, util};
    let ago = |s: f64| util::iso(util::now_ts() - s);
    let body = json!({"name": "Tablet mode", "project": "webapp", "outcome": "the app works on tablets", "run_in_order": false});
    let Some(g) = ops::new_goal(board, &body).ok().and_then(|g| g["id"].as_i64()) else { return };
    for wave in 1..=8 {
        for k in 1..=6 {
            let c = ops::new_task(board, &json!({"title": format!("Tablet layout part {wave}.{k}"), "detail": "Sample work.", "project": "webapp", "goal_id": g, "wave": wave,
                                                 "status": "queued", "pickup": {"mode": "manual"}, "not_backlog": true}), b::OWNER, None);
            let id = c.ok().and_then(|c| c["id"].as_i64()).unwrap_or(0);
            if wave <= 6 {
                let _ = b::update_task(board, id, fields!["status" => "done", "started_at" => ago(7200.0), "finished_at" => ago(3600.0), "summary" => "Done."]);
            } else if wave == 7 && k <= 2 {
                let _ = b::update_task(board, id, fields!["status" => "working", "started_at" => ago(600.0)]);
            }
        }
    }
    for title in ["Tablet layout clips the sidebar in split view", "Rotation drops the scroll position", "Keyboard covers the reply field"] {
        let _ = api::dispatch(board, "POST", "backlog", &Query::new(), &json!({"title": title, "kind": "bug", "project": "webapp", "goal_id": g}));
    }
}

/// Dev (`TASKBOARD_FAKE_MANY=1`): a dozen more goals in progress across five projects, one with a
/// long name, for a crowded sidebar.
fn seed_many(board: &Board) {
    use taskboardd::{board as b, fields, ops, util};
    let ago = |s: f64| util::iso(util::now_ts() - s);
    let goals = [
        ("Checkout redesign", "webapp", 3, 7),
        ("Push notifications for replies and mentions across every device", "mobile", 1, 5),
        ("Rate limits on the public API", "api", 4, 6),
        ("Offline reading list", "mobile", 0, 4),
        ("Billing portal", "webapp", 2, 9),
        ("Webhook retries", "api", 5, 8),
        ("Getting started guide", "docs", 1, 3),
        ("Nightly backups", "ops", 2, 4),
        ("Team invites", "webapp", 0, 5),
        ("Usage dashboard", "api", 3, 10),
        ("Tablet layout", "mobile", 6, 8),
        ("Status page", "ops", 1, 2),
    ];
    for (n, (name, project, done, total)) in goals.into_iter().enumerate() {
        let Some(g) = ops::new_goal(board, &json!({"name": name, "project": project, "outcome": "it works end to end", "run_in_order": false})).ok().and_then(|g| g["id"].as_i64()) else { continue };
        for k in 0..total {
            let c = ops::new_task(board, &json!({"title": format!("{name} part {}", k + 1), "detail": "Sample work.", "project": project, "goal_id": g, "wave": 1,
                                                 "status": "queued", "pickup": {"mode": "manual"}, "not_backlog": true}), b::OWNER, None);
            let id = c.ok().and_then(|c| c["id"].as_i64()).unwrap_or(0);
            if k < done {
                let _ = b::update_task(board, id, fields!["status" => "done", "started_at" => ago(7200.0), "finished_at" => ago(600.0 + 900.0 * n as f64), "summary" => "Done."]);
            } else if k == done {
                let _ = b::update_task(board, id, fields!["status" => "working", "started_at" => ago(300.0 + 600.0 * n as f64)]);
            }
        }
    }
}

/// Dev (`TASKBOARD_FAKE_STOPS=1`): a goal at each wave stop (failed, held, review), a paused goal,
/// one chained after another and one whose outcome missed, for the stop state on the sidebar, Goals and the goal page.
fn seed_stops(board: &Board) {
    use taskboardd::{board as b, fields, ops, util, waves};
    let ago = |s: f64| util::iso(util::now_ts() - s);
    let goal = |name: &str, extra: Value| {
        let mut body = json!({"name": name, "project": "webapp", "outcome": "it works end to end", "run_in_order": false});
        if let (Some(o), Some(x)) = (body.as_object_mut(), extra.as_object()) {
            o.extend(x.clone());
        }
        ops::new_goal(board, &body).ok().and_then(|g| g["id"].as_i64()).unwrap_or(0)
    };
    let task = |g: i64, title: &str, wave: i64, status: &str| {
        let c = ops::new_task(board, &json!({"title": title, "detail": "Sample work.", "project": "webapp", "goal_id": g, "wave": wave,
                                             "status": "queued", "pickup": {"mode": "queue"}, "not_backlog": true}), b::OWNER, None);
        let id = c.ok().and_then(|c| c["id"].as_i64()).unwrap_or(0);
        if status == "done" {
            let _ = b::update_task(board, id, fields!["status" => "done", "started_at" => ago(7200.0), "finished_at" => ago(3600.0), "summary" => "Done."]);
        }
        id
    };
    let failed = goal("Offline drafts", json!({}));
    task(failed, "Store drafts in IndexedDB", 1, "done");
    let f = task(failed, "Sync drafts on reconnect", 1, "done");
    let _ = b::update_task(board, f, fields!["failed" => 1, "summary" => "Tests failed on reconnect."]);
    task(failed, "Show a drafts badge", 2, "queued");
    let held = goal("Billing emails", json!({}));
    task(held, "Template the receipt", 1, "done");
    task(held, "Send the receipt on payment", 2, "queued");
    let _ = waves::set_wave(board, held, 2, fields!["held_at" => ago(1800.0)]);
    let review = goal("Search filters", json!({}));
    task(review, "Filter by date", 1, "done");
    task(review, "Filter by owner", 1, "done");
    task(review, "Save a filter", 2, "queued");
    let _ = waves::set_wave(board, review, 1, fields!["name" => "Filters", "stop_after" => 1]);
    let paused = goal("Dark mode", json!({}));
    task(paused, "Theme tokens", 1, "done");
    task(paused, "Dark palette", 1, "queued");
    task(paused, "Settings switch", 1, "queued");
    let _ = board.db.update("goals", &json!(paused), fields!["paused" => 1]);
    let chained = goal("Billing reports", json!({"after": [held]}));
    task(chained, "Monthly totals", 1, "queued");
    let missed = goal("Export to CSV", json!({}));
    task(missed, "Write the CSV export", 1, "done");
    let now = util::now_iso();
    let _ = board.db.insert("issues", fields!["project" => "webapp", "goal_id" => missed, "kind" => "gap", "title" => "Dates export in UTC, not local time",
                                              "said" => "Dates export in UTC.", "how" => "Found while checking the goal.", "source" => "terminal", "state" => "open",
                                              "misses_goal" => 1, "created_at" => now.clone(), "updated_at" => now.clone()]);
    let _ = board.db.insert("issues", fields!["project" => "webapp", "goal_id" => missed, "kind" => "bug", "title" => "Commas in a name split the row",
                                              "said" => "A name with a comma breaks the CSV.", "how" => "Found while checking the goal.", "source" => "terminal", "state" => "open",
                                              "misses_goal" => 1, "created_at" => now.clone(), "updated_at" => now]);
}

/// Dev (`TASKBOARD_FAKE_PLAN_REVIEW=1`): a finished review of the passkeys goal's plan (G1) with
/// four findings, for the goal page's Plan review.
fn seed_plan_review(board: &Board) {
    let at = taskboardd::util::iso(taskboardd::util::now_ts() - 3600.0);
    let findings = json!([
        {"kind": "outcome_unproven", "short": "Nothing shows a passkey sign-in working on Safari",
         "detail": "The outcome says users can sign in **on web**, but T2 only tests Chrome. Add an end-to-end check on Safari and Firefox, or narrow the outcome.",
         "tasks": ["T2"], "refs": []},
        {"kind": "owner_prereq", "short": "The relying-party domain needs a DNS record only the owner can add",
         "detail": "WebAuthn needs `webauthn.example.com` to resolve before T2 can be tested end to end. Add a human task for the DNS record ahead of wave 2.",
         "tasks": ["T2"], "refs": []},
        {"kind": "past_decision", "short": "Settings page is planned past the open question on removing the last passkey",
         "detail": "T3 builds the remove flow while its question about a password re-check is still open.",
         "tasks": ["T3"], "refs": []},
        {"kind": "overlap", "short": "Session middleware work also runs in another goal",
         "detail": "", "tasks": ["T2"], "refs": ["G2"]},
    ]);
    let _ = board.db.insert(
        "plan_reviews",
        taskboardd::fields!["goal_id" => 1, "reason" => "new", "source" => "Alex", "model" => "small", "started_at" => at.clone(),
                            "finished_at" => at, "findings" => findings.to_string()],
    );
}

/// Dev (`TASKBOARD_FAKE_RECAPS=1`): this week's and this month's recaps, unseen. The week's page
/// holds every component its facts can fill; the month's is the default page.
fn seed_recaps(board: &Board) {
    use taskboardd::{recap, recap_page};
    let today = chrono::Local::now().date_naive();
    if let Ok(month) = recap::save(board, "monthly", today) {
        let _ = recap_page::compose(board, month, None);
    }
    let Ok(week) = recap::save(board, "weekly", today) else { return };
    let Ok(writing) = recap_page::compose(board, week, None) else { return };
    let Ok(one) = api::dispatch(board, "GET", &format!("/recaps/{week}"), &Query::new(), &json!({})) else { return };
    let facts = &one["facts"];
    let mut components = Vec::new();
    for c in recap_page::CATALOG {
        let spec = json!({"summary": "-", "components": [{"component": c.id, "why": "Every component."}]});
        if let Ok(p) = recap_page::check(&spec, facts) {
            components.extend(p["components"].as_array().cloned().unwrap_or_default());
        }
    }
    let mut writing = writing;
    writing["page"]["components"] = json!(components);
    let _ = board.db.x("UPDATE recaps SET writing = ? WHERE id = ?", taskboardd::p![writing.to_string(), week]);
}

/// Dev (`TASKBOARD_FAKE_RELEASES=1`): releases on for both projects, two months of webapp releases
/// (one failed), work waiting in Unreleased and a pending cut, for the Releases pages.
fn seed_releases(board: &Board) {
    use taskboardd::board::update_task;
    use taskboardd::util::{iso, now_ts};
    let post = |path: &str, body: Value| api::dispatch(board, "POST", path, &Query::new(), &body).ok();
    let day = 86400.0;
    let goal = |name: &str| post("/goals", json!({"name": name, "project": "webapp"})).and_then(|g| g["id"].as_i64());
    let done = |title: &str, goal: Option<i64>, pr: Option<i64>, ago: f64| -> Option<i64> {
        let id = post("/tasks", json!({"title": title, "detail": "Sample.", "project": "webapp", "goal_id": goal, "pickup": {"mode": "manual"}}))?["id"].as_i64()?;
        let mut f = vec![("status", json!("done")), ("finished_at", json!(iso(now_ts() - ago)))];
        if let Some(n) = pr {
            f.extend([("pr_num", json!(n)), ("pr_url", json!(format!("https://github.com/acme/webapp/pull/{n}"))), ("pr_phase", json!("merged"))]);
        }
        update_task(board, id, f).ok()?;
        Some(id)
    };
    for p in ["webapp", "api"] {
        post(&format!("/projects/{p}"), json!({"releases": "on"}));
    }
    // The seed's own done task (T1) goes out in the oldest release.
    let speed = goal("Faster pages");
    let releases: [(&str, &str, f64, &[(&str, bool)]); 9] = [
        ("v0.9.0", "First public build", 58.0, &[("Ship the landing page", false), ("Add sign-up", true)]),
        ("v0.9.1", "Fix sign-up on Safari", 52.0, &[("Fix the Safari date input", false)]),
        ("v0.10.0", "Teams, invites", 44.0, &[("Invite a teammate by email", true), ("Team settings page", true), ("Seat limits", false)]),
        ("v0.10.1", "Invite link expiry", 37.0, &[("Expire invite links after a week", false)]),
        ("v0.11.0", "Faster dashboard", 21.0, &[("Cache the dashboard query", true), ("Lazy-load the charts", true)]),
        ("v0.11.1", "Hotfix for chart colors", 16.0, &[("Fix the chart palette in dark mode", false)]),
        ("v0.11.2", "Retry the color fix", 15.0, &[("Pin the palette tokens", false)]),
        ("v0.12.0", "Search, keyboard shortcuts", 6.0, &[("Search across projects", true), ("Keyboard shortcuts sheet", false), ("Remember the last filter", false)]),
        ("v0.13.0", "Passkey registration and faster first paint\nAlso trims the bundle.", 0.2, &[("Inline the critical CSS", true), ("Drop the unused icon font", true)]),
    ];
    let mut pr = 400;
    for (ix, (name, notes, ago, work)) in releases.iter().enumerate() {
        for (title, on_goal) in work.iter() {
            pr += 1;
            done(title, on_goal.then_some(speed).flatten(), Some(pr), ago + 0.5);
        }
        let Some(r) = post("/releases", json!({"name": name, "project": "webapp", "notes": notes, "no_script": true})) else { continue };
        let Some(id) = r["id"].as_i64() else { continue };
        let _ = board.db.update("releases", &json!(id), vec![("cut_at", json!(iso(now_ts() - ago * day)))]);
        if ix == 5 {
            post(&format!("/releases/{}/fail", r["ref"].as_str().unwrap_or("")), json!({"reason": "Notarizing timed out."}));
        }
    }
    // Unreleased work and a cut that waits for a running task and a goal still going.
    let next = goal("Releases page");
    done("Group releases by month", next, Some(431), 3600.0);
    done("Keep the newest release open", next, Some(432), 1800.0);
    done("Fix the ack button focus ring", None, Some(433), 900.0);
    let running = post("/tasks", json!({"title": "Link Releases from the phone app", "detail": "Sample.", "project": "webapp", "goal_id": next, "pickup": {"mode": "manual"}}))
        .and_then(|t| t["id"].as_i64());
    if let Some(t) = running {
        let _ = update_task(board, t, vec![("status", json!("working"))]);
    }
    let mut after: Vec<String> = vec!["T1".into()];
    after.extend(running.map(|t| format!("T{t}")));
    after.extend(next.map(|g| format!("G{g}")));
    post("/releases", json!({"name": "v0.14.0", "project": "webapp", "after": after, "no_script": true}));
    // api: one release and nothing waiting.
    let api_done = post("/tasks", json!({"title": "Rate-limit the login route", "detail": "Sample.", "project": "api", "pickup": {"mode": "manual"}})).and_then(|t| t["id"].as_i64());
    if let Some(t) = api_done {
        let _ = update_task(board, t, vec![("status", json!("done")), ("finished_at", json!(iso(now_ts() - 9.0 * day)))]);
        post("/releases", json!({"name": "v2.3.0", "project": "api", "no_script": true}));
    }
}

/// webapp's release lines (`TASKBOARD_FAKE_LINES`): mobile ships on all three channels, desktop
/// only officially. The board finds builds from tags and CI runs, which the fake has none of, so
/// the builds and which tasks they hold go straight into the tables.
pub(crate) fn seed_lines(board: &Board) {
    use taskboardd::board::update_task;
    use taskboardd::util::{RowExt, iso, now_ts};
    let post = |path: &str, body: Value| api::dispatch(board, "POST", path, &Query::new(), &body).ok();
    let (day, hour) = (86400.0, 3600.0);
    post("/projects/webapp", json!({"releases": "on"}));
    let mut lines = vec![];
    for (name, tags) in [("mobile", "mobile_*"), ("desktop", "desktop_*")] {
        post("/releases/lines", json!({"project": "webapp", "name": name, "tags": tags}));
        lines.push(board.db.q1("SELECT id FROM release_lines WHERE project = 'webapp' AND name = ?", vec![json!(name)]).ok().flatten().and_then(|r| r.i("id")).unwrap_or(0));
    }
    let (mobile, desktop) = (lines[0], lines[1]);
    let task = |title: &str, key: &str, pr: i64, ago: f64| -> i64 {
        let id = post("/tasks", json!({"title": title, "detail": "Sample.", "project": "webapp", "pickup": {"mode": "manual"}})).and_then(|t| t["id"].as_i64()).unwrap_or(0);
        let f = vec![
            ("status", json!("done")),
            ("finished_at", json!(iso(now_ts() - ago))),
            ("jira_key", json!(key)),
            ("pr_num", json!(pr)),
            ("pr_url", json!(format!("https://github.com/acme/webapp/pull/{pr}"))),
            ("pr_phase", json!("merged")),
        ];
        let _ = update_task(board, id, f);
        id
    };
    let settings = task("Settings screen spacing", "MOB-397", 2201, 24.0 * day);
    let paywall = task("Round paywall prices to the cent", "MOB-401", 2240, 6.0 * day);
    let retry = task("Retry the sync queue after a reconnect", "MOB-412", 2270, 3.0 * day);
    let banner = task("Offline banner copy", "MOB-418", 2274, 3.0 * day - 2.0 * hour);
    let toast = task("Sync conflict toast", "MOB-430", 2288, day + 5.0 * hour);
    task("Cart badge count", "MOB-433", 2295, 3.0 * hour);
    // (line, channel, name, version, shipped, made ago, source, the tasks it is the first build
    // in its channel to hold, failed)
    let builds: [(i64, &str, &str, &str, Option<bool>, f64, &str, Vec<i64>, Option<&str>); 12] = [
        (mobile, "official", "1.86", "1.86", Some(true), 15.0 * day, "tag", vec![settings], None),
        (mobile, "early_access", "1.88 build 1", "1.88", None, 8.0 * day, "tag", vec![settings], None),
        (mobile, "early_access", "1.88 build 2", "1.88", None, 5.0 * day, "tag", vec![paywall], None),
        (mobile, "nightly", "20261201.1", "", None, 2.0 * day, "ci", vec![retry, banner], None),
        (mobile, "early_access", "1.87 build 4", "1.87", None, 2.0 * day - 6.0 * hour, "tag", vec![retry], None),
        (mobile, "official", "1.87 RC 1", "1.87", Some(false), 2.0 * day - 7.0 * hour, "tag", vec![paywall, retry], None),
        (mobile, "nightly", "20261202.1", "", None, day, "ci", vec![], Some("The build step failed: a signing profile expired.")),
        (mobile, "early_access", "1.88 build 3", "1.88", None, 20.0 * hour, "tag", vec![banner], None),
        (mobile, "nightly", "20261203.1", "", None, 2.0 * hour, "ci", vec![toast], None),
        (desktop, "official", "2.74", "2.74", Some(true), 17.0 * day, "tag", vec![], None),
        (desktop, "official", "2.75 RC 1", "2.75", Some(false), 4.0 * day, "tag", vec![], None),
        (desktop, "official", "2.75", "2.75", Some(true), 3.0 * day, "tag", vec![paywall], None),
    ];
    for (n, (line, channel, name, version, shipped, ago, source, tasks, failed)) in builds.into_iter().enumerate() {
        let made = iso(now_ts() - ago);
        let mut f = vec![
            ("project", json!("webapp")),
            ("name", json!(name)),
            ("line_id", json!(line)),
            ("channel", json!(channel)),
            ("made_at", json!(made)),
            ("updated_at", json!(made)),
            ("source", json!(source)),
        ];
        if !version.is_empty() {
            f.push(("version", json!(version)));
        }
        if let Some(s) = shipped {
            f.push(("shipped", json!(s as i64)));
        }
        let sha = format!("{:07x}", 0x7d02b19 + n * 0x1f3);
        if source == "ci" {
            f.push(("run_url", json!(format!("https://github.com/acme/webapp/actions/runs/{}", 1229 + n))));
        }
        if let Some(why) = failed {
            f.extend([("failed_at", json!(made)), ("failed_by", json!("ci")), ("failed_reason", json!(why))]);
        }
        let Ok(id) = board.db.insert("releases", f) else { continue };
        if source == "ci" {
            let _ = board.db.insert("line_runs", vec![("line_id", json!(line)), ("run", json!((1229 + n).to_string())), ("sha", json!(sha)), ("name", json!(name)), ("made_at", json!(made)), ("url", json!(format!("https://github.com/acme/webapp/actions/runs/{}", 1229 + n))), ("release_id", json!(id))]);
        } else {
            let stage = if channel == "early_access" { "earlyaccess" } else { "production" };
            let prefix = if line == mobile { "mobile" } else { "desktop" };
            let tag = format!("{prefix}_{stage}_{}", name.replace(" build ", "-build.").replace(" RC ", "-RC."));
            let _ = board.db.insert("line_tags", vec![("line_id", json!(line)), ("tag", json!(tag)), ("sha", json!(sha)), ("made_at", json!(made)), ("channel", json!(channel)), ("release_id", json!(id))]);
        }
        for t in tasks {
            let _ = board.db.insert("release_tasks", vec![("task_id", json!(t)), ("line_id", json!(line)), ("channel", json!(channel)), ("release_id", json!(id)), ("how", json!("commit")), ("at", json!(made))]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The same sentences the web board's `api()` showed.
    #[::core::prelude::v1::test]
    fn errors_read_like_the_web() {
        // Nothing listens on port 9 (discard) on a dev machine.
        let d = Daemon::at("http://127.0.0.1:9");
        let e = d.get("state", &[]).unwrap_err();
        assert_eq!(e.message, "Can’t reach the board.");
        assert_eq!(e.status, 0);
    }

    /// The UI keeps its sentence; the log gets why (refused, timed out…), once until it changes.
    #[::core::prelude::v1::test]
    fn unreachable_keeps_the_reason() {
        let d = Daemon::at("http://127.0.0.1:9");
        d.get("state", &[]).unwrap_err();
        let why = d.down.lock().unwrap().clone().expect("a reason");
        // Windows retries a refused local connection for about two seconds, past this agent's 300 ms
        // connect timeout, so there it times out.
        assert!(why.contains("refused") || (cfg!(windows) && why.contains("timed out")), "{why}");
        d.get("board", &[]).unwrap_err();
        assert_eq!(d.down.lock().unwrap().as_deref(), Some(why.as_str()));
        d.reached();
        assert!(d.down.lock().unwrap().is_none());
    }

    /// A board that takes the connection and answers the quick check but not the call in time is
    /// slow, not down.
    #[::core::prelude::v1::test]
    fn a_timeout_on_a_live_board_is_slow() {
        use std::io::{Read, Write};
        let l = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let port = l.local_addr().unwrap().port();
        std::thread::spawn(move || {
            let mut held = vec![];
            for s in l.incoming() {
                let mut s = s.unwrap();
                let mut buf = [0u8; 2048];
                let n = s.read(&mut buf).unwrap_or(0);
                if String::from_utf8_lossy(&buf[..n]).starts_with("GET /tasks/api/info ") {
                    s.write_all(b"HTTP/1.1 200 OK\r\ncontent-length: 2\r\n\r\n{}").unwrap();
                } else {
                    held.push(s);
                }
            }
        });
        let d = Daemon::at(&format!("http://127.0.0.1:{port}"));
        let e = d.get("state", &[]).unwrap_err();
        assert!(e.slow, "{e:?}");
        assert_eq!(e.status, 0);
        assert!(d.down.lock().unwrap().as_deref().is_some_and(|w| w.starts_with("slow:")));
        let dead = Daemon::at("http://127.0.0.1:9").get("state", &[]).unwrap_err();
        assert!(!dead.slow);
    }

    /// Posts go to the app socket when there's one, saying they're the app's and carrying the token
    /// when the daemon wrote one; the port is the fallback.
    #[::core::prelude::v1::test]
    fn posts_go_to_the_app_socket() {
        use std::io::{Read, Write};
        let dir = std::env::temp_dir().join(format!("tb-app-sock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let sock = dir.join("app.sock");
        let token = dir.join("app-token");
        std::fs::write(&token, "abc123\n").unwrap();
        #[cfg(unix)]
        let l = std::os::unix::net::UnixListener::bind(&sock).unwrap();
        #[cfg(windows)]
        let l = uds_windows::UnixListener::bind(&sock).unwrap();
        let server = std::thread::spawn(move || {
            let mut seen = vec![];
            for answer in ["HTTP/1.1 200 OK\r\ncontent-length: 11\r\n\r\n{\"ok\":true}", "HTTP/1.1 403 Forbidden\r\ncontent-length: 16\r\n\r\n{\"error\":\"Nope\"}"] {
                let (mut s, _) = l.accept().unwrap();
                let mut buf = vec![0u8; 4096];
                let mut req = vec![];
                while !String::from_utf8_lossy(&req).contains("{\"mode\"") {
                    let n = s.read(&mut buf).unwrap();
                    req.extend_from_slice(&buf[..n]);
                }
                seen.push(String::from_utf8_lossy(&req).to_string());
                s.write_all(answer.as_bytes()).unwrap();
            }
            seen
        });
        let mut d = Daemon::at("http://127.0.0.1:9");
        d.socket = Some(sock);
        d.token = Some(token);
        assert_eq!(d.post("tasks/T1/start", json!({"mode": "queue"})).unwrap(), json!({"ok": true}));
        let e = d.post("tasks/T1/start", json!({"mode": "queue"})).unwrap_err();
        assert_eq!((e.status, e.message.as_str()), (403, "Nope"));
        let seen = server.join().unwrap();
        assert!(seen[0].starts_with("POST /tasks/api/tasks/T1/start HTTP/1.1\r\n"), "{}", seen[0]);
        for h in ["X-Task-Board: 1\r\n", "X-Task-Board-From: app\r\n", "X-Task-Board-Token: abc123\r\n"] {
            assert!(seen[0].contains(h), "{h} in {}", seen[0]);
        }
        // No socket: the port, which isn't there.
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(d.post("tasks/T1/start", json!({})).unwrap_err().status, 0);
    }

    /// `TASKBOARD_FAKE_NEEDS`: the owner's to-dos are on Needs you, and two of them are on Later.
    #[::core::prelude::v1::test]
    fn needs_seed_fills_to_dos_and_later() {
        let f = Fake::new();
        seed_needs(f.app());
        let home = f.get("home", &[]).unwrap();
        let titles = |k: &str| -> Vec<String> {
            home[k].as_array().unwrap().iter().filter_map(|i| i["title"].as_str().or(i["text"].as_str()).map(str::to_string)).collect()
        };
        let (needs, later) = (titles("needs"), titles("later"));
        for t in ["Create the Oracle Cloud account", "Send the signing key to the build machine"] {
            assert!(needs.iter().any(|n| n.contains(t)), "{t} in {needs:?}");
        }
        for t in ["Renew the Apple certificate", "Sign the data agreement"] {
            assert!(later.iter().any(|n| n.contains(t)), "{t} in {later:?}");
            assert!(!needs.iter().any(|n| n.contains(t)), "{t} not in {needs:?}");
        }
    }
}

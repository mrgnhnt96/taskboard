//! `tb monitor start|stop|status`: the board's own Midna monitor tab and its grant ask, and what any
//! monitor does to a task terminal showing in Handled for you, with Pull back for a nudge still queued.

use std::os::unix::fs::PermissionsExt;
use std::sync::Arc;

use chrono::NaiveDate;
use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::util::{now_iso, RowExt};
use taskboardd::{board, hours, midna, monitor_tab, p, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

/// A board whose Midna turns the grant ask into the owner's needs-you n_42, shows `grant.json` for
/// `session.get`, and logs every call to `calls.txt`.
fn new_board() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let d = dir.path();
    let mut cfg = Config::for_tests(d);
    let body = format!(
        "echo \"$2 $3\" >> '{d}/calls.txt'\ncase \"$1 $2\" in\n  'call session.monitor_grant') echo 'midna: session.monitor_grant is human only; asked the human to confirm (needs-you n_42)' >&2; exit 1 ;;\n  'call session.get') cat '{d}/grant.json' 2>/dev/null || echo '{{}}' ;;\n  *) echo '{{}}' ;;\nesac\n",
        d = d.display()
    );
    let path = d.join("midna");
    std::fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    cfg.midna = path;
    let web = d.join("webapp");
    std::fs::create_dir_all(&web).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": web.to_string_lossy()}]).to_string())).unwrap();
    Board { app, dir }
}

impl Board {
    fn call(&self, method: &str, path: &str) -> Value {
        api::dispatch(&self.app, method, path, &Query::new(), &json!({})).unwrap_or_else(|e| panic!("{method} {path}: {}", e.message))
    }
    fn calls(&self, method: &str) -> Vec<String> {
        let all = std::fs::read_to_string(self.dir.path().join("calls.txt")).unwrap_or_default();
        all.lines().filter(|l| l.starts_with(&format!("{method} "))).map(str::to_string).collect()
    }
    /// Midna's session list: `(id, name, monitor grant)`.
    fn terminals(&self, list: &[(&str, &str, Option<Value>)]) {
        let web = self.dir.path().join("webapp");
        let all: Vec<Value> = list
            .iter()
            .map(|(id, name, g)| {
                let mut s = json!({"id": id, "name": name, "agent": "claude", "cwd": web.to_string_lossy(), "status": {"state": "idle"}});
                if let Some(g) = g {
                    s["monitor_grant"] = g.clone();
                }
                s
            })
            .collect();
        midna::sync(&self.app, &all, &[]).unwrap();
    }
    /// The tab's agent job ran and Midna opened terminal m1 for it, now synced.
    fn tab_opened(&self) {
        self.app.db.x("UPDATE jobs SET state = 'done', target = json_set(COALESCE(target, '{}'), '$.session', 'm1') WHERE purpose = ?", p![monitor_tab::PURPOSE]).unwrap();
        self.terminals(&[("m1", "TB Monitor", None), ("s1", "Term s1", None)]);
    }
    fn report(&self, event: &str, sid: &str, extra: Value) -> Value {
        let mut b = json!({"event": event, "session": sid, "claude_session": format!("c-{sid}"), "cwd": "", "git": {"branch": "feature/x"}});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).unwrap_or_else(|e| panic!("{event}: {}", e.message))
    }
    /// A task taken by terminal s1.
    fn task_on_s1(&self) -> i64 {
        self.terminals(&[("s1", "Term s1", None)]);
        let id = api::dispatch(&self.app, "POST", "/tasks", &Query::new(), &json!({"title": "Add login", "detail": "Do it.", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
        self.report("tb.take", "s1", json!({"task": format!("T{id}")}));
        id
    }
    fn events(&self, list: Vec<Value>) {
        midna::closed_events(&self.app, &list).unwrap();
    }
    fn handled(&self) -> Vec<Value> {
        self.call("GET", "/handled")["items"].as_array().cloned().unwrap_or_default()
    }
}

fn ev(seq: u64, kind: &str, sid: &str, actor: Value, data: Value) -> Value {
    json!({"seq": seq, "at": now_iso(), "kind": kind, "session_id": sid, "actor": actor, "data": data})
}

fn agent(sid: &str) -> Value {
    json!({"kind": "agent", "session": sid})
}

fn grant_of(sid: &str) -> Value {
    json!({"session": sid, "scope": "all", "granted_at": "2026-12-02T09:00:00Z", "until": "2099-01-01T00:00:00Z"})
}

#[test]
fn start_opens_the_tab_and_asks_the_owner_for_its_grant_once() {
    let b = new_board();
    let v = b.call("POST", "/monitor/start");
    assert_eq!(v["tab"], "opening");
    let j = b.app.db.q1("SELECT * FROM jobs WHERE kind = 'agent' AND purpose = ?", p![monitor_tab::PURPOSE]).unwrap().unwrap();
    let args = board::job_args(&j);
    assert_eq!(args.s("title"), Some("Monitor"));
    let prompt = args.s("prompt").unwrap();
    assert!(prompt.contains("run `tb monitor advise <id>` first and do only what it says"), "{prompt}");
    assert!(prompt.contains("## Never, on a task tab"), "the skill's monitor.md");
    let flags = args.s("flags").unwrap();
    assert!(flags.contains("Bash(tb monitor:*)"));
    assert!(flags.contains("--permission-mode default"), "never the owner's bypassPermissions: {flags}");
    b.call("POST", "/monitor/start");
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM jobs WHERE kind = 'agent' AND purpose = ?", p![monitor_tab::PURPOSE]).unwrap(), 1, "one tab");

    b.tab_opened();
    monitor_tab::tick(&b.app).unwrap();
    monitor_tab::tick(&b.app).unwrap();
    let asks = b.calls("session.monitor_grant");
    assert_eq!(asks.len(), 1, "asked once: {asks:?}");
    assert!(asks[0].contains(r#""id":"m1""#) && asks[0].contains(r#""scope":"all""#) && asks[0].contains(r#""until""#), "{}", asks[0]);
    let v = b.call("GET", "/monitor/status");
    assert_eq!((v["tab"].as_str(), v["session"].as_str()), (Some("open"), Some("m1")));
    assert_eq!(v["asked"]["needs_you"], "n_42");
    assert!(v["said"].as_str().unwrap().contains("waits on your Midna grant (needs-you n_42)"), "{v}");

    // No grant came: start asks again. Once it's live, start leaves it be.
    b.call("POST", "/monitor/start");
    assert_eq!(b.calls("session.monitor_grant").len(), 2);
    std::fs::write(b.dir.path().join("grant.json"), json!({"id": "m1", "monitor_grant": grant_of("m1")}).to_string()).unwrap();
    let v = b.call("POST", "/monitor/start");
    assert_eq!(b.calls("session.monitor_grant").len(), 2);
    assert_eq!(v["grant"]["live"], true);
    assert!(v["said"].as_str().unwrap().contains("live grant (all)"), "{v}");
}

#[test]
fn a_grant_ask_past_its_time_is_lapsed_and_asked_again() {
    let b = new_board();
    b.call("POST", "/monitor/start");
    b.tab_opened();
    monitor_tab::tick(&b.app).unwrap();
    assert_eq!(b.calls("session.monitor_grant").len(), 1);

    // Asked last night until 4 AM; nobody answered and it's morning now.
    b.app.db.set_setting("monitor_tab_asked", Some(&json!({"session": "m1", "needs_you": "n_old", "until": "2026-12-03T04:00:00-07:00", "at": "2026-12-03T06:37:00Z"}).to_string())).unwrap();
    let v = b.call("GET", "/monitor/status");
    assert_eq!(v["lapsed"], true);
    let said = v["said"].as_str().unwrap();
    assert!(said.contains("its ask (needs-you n_old) ran to") && said.contains("asks you again"), "{said}");
    assert!(!said.contains("waits on your Midna grant"), "{said}");

    monitor_tab::tick(&b.app).unwrap();
    let asks = b.calls("session.monitor_grant");
    assert_eq!(asks.len(), 2, "asked again: {asks:?}");
    let v = b.call("GET", "/monitor/status");
    assert_eq!((v["lapsed"].as_bool(), v["asked"]["needs_you"].as_str()), (Some(false), Some("n_42")));
    assert!(v["said"].as_str().unwrap().contains("waits on your Midna grant (needs-you n_42)"), "{v}");
    monitor_tab::tick(&b.app).unwrap();
    assert_eq!(b.calls("session.monitor_grant").len(), 2, "the new ask isn't over yet");

    // A grant that's live isn't asked for again, whatever the old ask said.
    b.app.db.set_setting("monitor_tab_asked", Some(&json!({"session": "m1", "needs_you": "n_old", "until": "2026-12-03T04:00:00-07:00"}).to_string())).unwrap();
    std::fs::write(b.dir.path().join("grant.json"), json!({"id": "m1", "monitor_grant": grant_of("m1")}).to_string()).unwrap();
    monitor_tab::tick(&b.app).unwrap();
    assert_eq!(b.calls("session.monitor_grant").len(), 2);
    assert_eq!(b.call("GET", "/monitor/status")["lapsed"], false);
}

#[test]
fn stop_closes_the_tab() {
    let b = new_board();
    b.call("POST", "/monitor/start");
    b.tab_opened();
    let v = b.call("POST", "/monitor/stop");
    assert_eq!(v["closed"], json!(["m1"]));
    let close = b.app.db.q1("SELECT * FROM jobs WHERE kind = 'close'", p![]).unwrap().unwrap();
    assert_eq!(board::job_args(&close).s("session"), Some("m1"));
    assert_eq!(b.call("GET", "/monitor/status")["tab"], "closed");
}

#[test]
fn the_grant_runs_to_the_end_of_work_hours() {
    let b = new_board();
    hours::set(&b.app, &json!({"on": true, "start": "09:00", "end": "17:30", "days": ["mon", "tue", "wed", "thu", "fri", "sat", "sun"]})).unwrap();
    let at = |h, m| NaiveDate::from_ymd_opt(2026, 12, 2).unwrap().and_hms_opt(h, m, 0).unwrap();
    assert_eq!(monitor_tab::grant_until(&b.app, &at(10, 15)), at(17, 30));
    assert_eq!(monitor_tab::grant_until(&b.app, &at(20, 0)), NaiveDate::from_ymd_opt(2026, 12, 3).unwrap().and_hms_opt(4, 0, 0).unwrap(), "after hours: 8 hours");
}

#[test]
fn an_approval_through_a_grant_shows_in_handled_for_you_with_the_boards_verdict() {
    let b = new_board();
    let id = b.task_on_s1();
    b.report("hook.attention", "s1", json!({"notification_type": "permission_prompt", "message": "Claude needs your permission to use Bash"}));
    let t = board::get_task(&b.app, id).unwrap();
    let mut ctx = board::task_context(&t);
    ctx.insert("permission".into(), json!({"sid": "s1", "id": "p1", "verdict": "leave", "why": "It pushes to a shared branch.", "source": "the safety rules"}));
    board::save_context(&b.app, id, &ctx, false).unwrap();

    let resolution = json!({"kind": "approve", "scope": {"kind": "once"}, "monitor_grant": grant_of("g1")});
    b.events(vec![ev(5, "needs_you.resolved", "s1", agent("g1"), json!({"id": "n7", "kind": "permission_prompt", "resolution": resolution}))]);
    let items = b.handled();
    assert_eq!(items.len(), 1, "{items:?}");
    let h = &items[0];
    assert_eq!((h["by"].as_str(), h["item"].as_str(), h["verdict"].as_str()), (Some("monitor"), Some("prompt"), Some("approved")));
    assert_eq!(h["text"], "Monitor approved its permission prompt though the board left it for you");
    assert!(h["why"].is_null(), "the line shows what the monitor did");
    let e = b.app.db.q1("SELECT data FROM events WHERE id = ?", p![h["id"]]).unwrap().unwrap();
    assert!(e.st("data").contains("It pushes to a shared branch."), "the board's reason is kept");
    assert_eq!(h["can_pull"], false, "an approval already happened");
    let e = api::dispatch(&b.app, "POST", &format!("/handled/{}/pull-back", h["id"]), &Query::new(), &json!({})).unwrap_err();
    assert_eq!(e.status, 409);

    // An answer the owner gave, or one not through a grant, isn't the monitor's.
    let plain = json!({"kind": "approve", "scope": {"kind": "once"}});
    b.events(vec![
        ev(6, "needs_you.resolved", "s1", json!({"kind": "human"}), json!({"id": "n8", "kind": "permission_prompt", "resolution": plain})),
        ev(7, "needs_you.resolved", "s1", agent("s1"), json!({"id": "n9", "kind": "approval", "resolution": plain})),
    ]);
    assert_eq!(b.handled().len(), 1);
}

#[test]
fn keys_and_text_a_monitor_sends_are_recorded() {
    let b = new_board();
    b.task_on_s1();
    b.events(vec![
        ev(3, "session.input_by_agent", "s1", agent("g1"), json!({"key": "escape", "monitor_grant": grant_of("g1")})),
        ev(4, "session.input_by_agent", "s1", agent("g1"), json!({"text": "yes", "enter": true, "bytes": 3, "images": [], "monitor_grant": grant_of("g1")})),
        // An agent typing with no grant, and a terminal with no task, are left out.
        ev(5, "session.input_by_agent", "s1", agent("x9"), json!({"text": "hi", "enter": true})),
        ev(6, "session.input_by_agent", "z1", agent("g1"), json!({"key": "enter", "monitor_grant": grant_of("g1")})),
    ]);
    let texts: Vec<String> = b.handled().iter().map(|h| h["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(texts, vec!["Monitor typed into its terminal: “yes”", "Monitor pressed escape in its terminal"]);
}

#[test]
fn a_monitors_nudge_can_be_pulled_back_while_it_is_still_queued() {
    let b = new_board();
    b.call("POST", "/monitor/start");
    b.tab_opened();
    let id = b.task_on_s1();
    b.events(vec![ev(9, "session.queue", "s1", agent("m1"), json!({"action": "added", "id": "q_1", "text": "Carry on with the task.", "left": 1}))]);
    let items = b.handled();
    assert_eq!(items[0]["text"], "Monitor nudged it: “Carry on with the task.”");
    assert_eq!(items[0]["can_pull"], true);
    let v = b.call("POST", &format!("/handled/{}/pull-back", items[0]["id"]));
    assert_eq!(v["said"], format!("The monitor's nudge to T{id} is gone from its queue"));
    assert!(b.calls("queue.remove")[0].contains(r#""id":"q_1""#));
    assert!(b.handled().is_empty(), "pulled back");

    // Once Midna sends it, it already reached the terminal.
    b.events(vec![
        ev(10, "session.queue", "s1", agent("m1"), json!({"action": "added", "id": "q_2", "text": "Carry on.", "left": 1})),
        ev(11, "session.queue", "s1", agent("m1"), json!({"action": "sent", "id": "q_2", "text": "Carry on.", "left": 0})),
    ]);
    assert_eq!(b.handled()[0]["can_pull"], false);
}

#[test]
fn a_tab_the_owner_granted_themselves_is_a_monitor_too() {
    let b = new_board();
    b.task_on_s1();
    b.terminals(&[("s1", "Term s1", None), ("g1", "Watcher", Some(grant_of("g1"))), ("x9", "Other", None)]);
    b.events(vec![
        ev(20, "session.queue", "s1", agent("x9"), json!({"action": "added", "id": "q_5", "text": "hello", "left": 1})),
        ev(21, "session.queue", "s1", agent("g1"), json!({"action": "added", "id": "q_6", "text": "Carry on.", "left": 2})),
        ev(22, "session.closed", "s1", agent("g1"), json!({})),
    ]);
    let texts: Vec<String> = b.handled().iter().map(|h| h["text"].as_str().unwrap().to_string()).collect();
    assert_eq!(texts, vec!["Monitor closed its terminal", "Monitor nudged it: “Carry on.”"]);
}

#[test]
fn the_tabs_own_terminal_gets_its_briefing_not_the_no_task_line() {
    let b = new_board();
    b.call("POST", "/monitor/start");
    b.tab_opened();
    let v = b.report("hook.session_start", "m1", json!({"source": "startup"}));
    let said = v.to_string();
    assert!(said.contains("the task board's monitor tab"), "{said}");
}

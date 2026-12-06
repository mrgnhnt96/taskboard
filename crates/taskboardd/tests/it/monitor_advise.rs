//! `tb monitor advise`: what a Midna monitor tab may do with a terminal. A task's terminal gets the one
//! action the skill's monitor.md gives for its state (leave, or a nudge with its words); a tab with no
//! task is left to the monitor's own judgment, and a board tab to the board.

use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;

use serde_json::{json, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::{midna, reports};

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

fn new_board() -> Board {
    board_with(|_, _| {})
}

fn board_with(tweak: impl FnOnce(&mut Config, &Path)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    tweak(&mut cfg, dir.path());
    let web = dir.path().join("webapp");
    std::fs::create_dir_all(&web).unwrap();
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": web.to_string_lossy()}]).to_string())).unwrap();
    Board { app, dir }
}

impl Board {
    fn call(&self, method: &str, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, method, path, &Query::new(), &body).unwrap_or_else(|e| panic!("{method} {path}: {}", e.message))
    }
    fn report(&self, event: &str, sid: &str, extra: Value) -> Value {
        let mut b = json!({"event": event, "session": sid, "claude_session": format!("c-{sid}"), "cwd": "", "git": {"branch": "feature/x"}});
        for (k, v) in extra.as_object().unwrap() {
            b[k] = v.clone();
        }
        reports::handle(&self.app, b, false).unwrap_or_else(|e| panic!("{event}: {}", e.message))
    }
    /// Terminal `sid` as Midna lists it, named `name`, in `state` (working, idle, needs_you).
    fn terminal(&self, sid: &str, name: &str, state: &str) {
        let web = self.dir.path().join("webapp");
        let s = json!({"id": sid, "name": name, "agent": "claude", "cwd": web.to_string_lossy(), "status": {"state": state}});
        midna::sync(&self.app, &[s], &[]).unwrap();
    }
    /// A task taken by terminal `sid`, which is working on it.
    fn task_on(&self, sid: &str, title: &str) -> i64 {
        self.terminal(sid, &format!("Term {sid}"), "working");
        let id = self.call("POST", "/tasks", json!({"title": title, "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
        self.report("tb.take", sid, json!({"task": format!("T{id}")}));
        id
    }
    fn advise(&self, target: &str) -> Value {
        self.advise_by(target, "")
    }
    /// The advice as monitor terminal `by` asks for it.
    fn advise_by(&self, target: &str, by: &str) -> Value {
        let q = Query::from([("target".to_string(), target.to_string()), ("by".to_string(), by.to_string())]);
        api::dispatch(&self.app, "GET", "/monitor/advise", &q, &json!({})).unwrap_or_else(|e| panic!("advise {target}: {}", e.message))
    }
}

fn said(v: &Value) -> (&str, &str) {
    (v["state"].as_str().unwrap_or(""), v["action"].as_str().unwrap_or(""))
}

#[test]
fn a_tab_with_no_task_is_the_monitors_own_call() {
    let b = new_board();
    b.terminal("a1", "Scratch", "idle");
    let v = b.advise("a1");
    assert_eq!(said(&v), ("not_task", "own judgment"));
    assert!(v["task"].is_null());
    assert!(v["why"].as_str().unwrap().contains("Leave it open and never close or nudge it"), "the owner's own terminal: {v}");

    b.terminal("b2", "TB Plan G4", "idle");
    assert_eq!(said(&b.advise("b2")), ("board_tab", "leave"), "the board runs its own tabs");
}

#[test]
fn a_working_task_terminal_is_left_and_reads_the_same_by_task() {
    let b = new_board();
    let id = b.task_on("s1", "Add login");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("working", "leave"));
    assert_eq!(v["task"]["ref"], format!("T{id}"));
    let by_task = b.advise(&format!("T{id}"));
    assert_eq!(by_task["session"], "s1");
    assert_eq!(said(&by_task), ("working", "leave"));
}

#[test]
fn a_question_to_the_owner_is_left_for_them() {
    let b = new_board();
    b.task_on("s1", "Pick a colour");
    b.report("tb.question", "s1", json!({"text": "Blue or green?"}));
    b.terminal("s1", "Term s1", "idle");
    assert_eq!(said(&b.advise("s1")), ("question", "leave"));
}

#[test]
fn a_permission_prompt_with_no_verdict_is_the_monitors_to_answer() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("hook.attention", "s1", json!({"notification_type": "permission_prompt", "message": "Claude needs your permission to use Bash"}));
    b.terminal("s1", "Term s1", "needs_you");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("prompt", "own judgment"), "screening is off, so no verdict is coming and the monitor answers in the owner's place");
    let why = v["why"].as_str().unwrap();
    assert!(why.contains("in the owner's place") && why.contains("Never deny") && why.contains("longer than once"), "{why}");
    assert!(why.contains("midna read s1 --lines 200"), "it reads the whole command, not only the screen: {why}");
    assert!(v["command"].is_null());
}

#[test]
fn a_prompt_midna_lists_before_the_board_hears_of_it_is_still_a_prompt() {
    let b = screening(json!({"verdict": "approve", "why": "Lists files."}), PUSH_SCREEN, Some("n7"));
    b.task_on("s1", "Add login");
    // Midna's note reached the monitor; the board's hook hasn't landed yet.
    b.terminal("s1", "Term s1", "needs_you");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("prompt", "own judgment"), "not a question for the owner: {v}");
    assert!(v["why"].as_str().unwrap().contains("midna approve n7 --scope once"), "{v}");
}

fn script(dir: &Path, name: &str, body: &str) -> String {
    let path = dir.join(name);
    std::fs::write(&path, format!("#!/bin/sh\n{body}")).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
    path.to_string_lossy().to_string()
}

const PUSH_SCREEN: &str = "● Pushing.\n────────────────────────────────────────\n Bash command\n\n   git status --short\n   Show the changes\n\n Do you want to proceed?\n ❯ 1. Yes\n   2. Yes, and don't ask again\n   3. No (esc)\n";

/// A board whose screener prints `verdict` (saving its prompt to `prompt.txt`) and whose Midna shows
/// `screen` on terminal s1, lists `item` as its permission prompt, and keeps its monitor rules saying `rules`.
fn screening(verdict: Value, screen: &str, item: Option<&str>) -> Board {
    let screen = screen.to_string();
    let item = item.map(str::to_string);
    board_with(move |cfg, dir| {
        let saved = dir.join("prompt.txt");
        let out = json!({"structured_output": verdict});
        cfg.claude = script(dir, "claude", &format!("printf '%s' \"$2\" > '{}'\necho '{out}'\n", saved.display()));
        cfg.questions.screen = true;
        let rules = dir.join("monitor-rules.md");
        std::fs::write(&rules, "- Never approve a git push.\n").unwrap();
        std::fs::write(dir.join("screen.json"), json!({"text": screen, "cols": 80, "rows": 24}).to_string()).unwrap();
        let items = match item {
            Some(id) => json!([{"id": id, "kind": "permission_prompt", "session_id": "s1", "title": "Bash", "asked_by": {}, "created_at": ""}]),
            None => json!([]),
        };
        std::fs::write(dir.join("items.json"), items.to_string()).unwrap();
        let body = format!(
            "echo \"$2 $3\" >> '{d}/calls.txt'\ncase \"$1 $2\" in\n  'call session.read') cat '{d}/screen.json' ;;\n  'call needs_you.list') cat '{d}/items.json' ;;\n  'monitor rules') echo '{r}' ;;\n  *) echo '{{}}' ;;\nesac\n",
            d = dir.display(),
            r = rules.display()
        );
        cfg.midna = script(dir, "midna", &body).into();
    })
}

impl Board {
    fn on_prompt(&self, sid: &str) {
        self.report("hook.attention", sid, json!({"notification_type": "permission_prompt", "message": "Claude needs your permission to use Bash"}));
        self.terminal(sid, &format!("Term {sid}"), "needs_you");
    }
    fn card_question(&self, id: i64) -> String {
        let t = taskboardd::board::get_task(&self.app, id).unwrap();
        taskboardd::board::task_card(&self.app, &t).unwrap()["question"].as_str().unwrap_or("").to_string()
    }
    fn screened(&self) -> String {
        std::fs::read_to_string(self.dir.path().join("prompt.txt")).unwrap_or_default()
    }
}

#[test]
fn a_permission_prompt_the_screener_finds_safe_is_approved_once() {
    let b = screening(json!({"verdict": "approve", "why": "It only lists the changed files."}), PUSH_SCREEN, Some("n7"));
    let id = b.task_on("s1", "Add login");
    b.on_prompt("s1");
    let p = b.screened();
    assert!(p.contains("git status --short"), "the screener reads the prompt off the screen: {p}");
    assert!(p.contains("Never approve a git push."), "and Midna's monitor rules");
    assert!(!p.contains("● Pushing."), "only the dialog, not the output above it");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("prompt", "approve"));
    assert_eq!(v["why"], "It only lists the changed files.");
    assert_eq!(v["command"], "midna approve n7 --scope once");
    assert!(v["prompt"].as_str().unwrap().contains("git status --short"));
    assert_eq!(b.card_question(id), "Claude needs your permission to use Bash · safe to approve once: It only lists the changed files");
}

#[test]
fn every_midna_monitor_is_told_to_ask_the_board_about_task_tabs() {
    let b = new_board();
    let home = b.dir.path().join("midna-home");
    std::fs::create_dir_all(&home).unwrap();
    let rules = home.join("monitor-rules.md");
    std::fs::write(&rules, "- Never approve a git push.").unwrap();
    let info = json!({"home": home.to_string_lossy()});
    taskboardd::monitor_tab::keep_rule(&b.app, &info).unwrap();
    let text = std::fs::read_to_string(&rules).unwrap();
    assert!(text.starts_with("- Never approve a git push.\n- Task tabs are the task board's"), "{text}");
    assert!(text.contains("run `tb monitor advise <that n_ id, else the tab's id>` and do only what it says"), "{text}");
    assert!(text.contains("the owner's own terminal: leave it open, and never close or nudge it"), "{text}");
    taskboardd::monitor_tab::keep_rule(&b.app, &info).unwrap();
    assert_eq!(std::fs::read_to_string(&rules).unwrap(), text, "kept once");
    std::fs::write(&rules, "- Never approve a git push.\n").unwrap();
    taskboardd::monitor_tab::keep_rule(&b.app, &info).unwrap();
    assert_eq!(std::fs::read_to_string(&rules).unwrap(), "- Never approve a git push.\n", "the owner took it out, so it stays out");
}

#[test]
fn the_screener_reads_the_owners_monitor_rules_without_the_boards_line() {
    let b = screening(json!({"verdict": "approve", "why": "It only lists the changed files."}), PUSH_SCREEN, Some("n7"));
    let line = taskboardd::monitor_tab::rule(&b.app);
    std::fs::write(b.dir.path().join("monitor-rules.md"), format!("- Never approve a git push.\n- {line}\n")).unwrap();
    b.task_on("s1", "Add login");
    b.on_prompt("s1");
    let p = b.screened();
    assert!(p.contains("Never approve a git push."), "{p}");
    assert!(!p.contains("Task tabs are the task board's"), "the board's line isn't the owner's words: {p}");
}

#[test]
fn without_a_midna_item_the_approve_line_presses_enter_on_yes() {
    let b = screening(json!({"verdict": "approve", "why": "Runs the tests."}), PUSH_SCREEN, None);
    b.task_on("s1", "Add login");
    b.on_prompt("s1");
    assert_eq!(b.advise("s1")["command"], "midna key s1 enter");
}

#[test]
fn a_permission_prompt_the_screener_leaves_is_the_monitors_to_answer_with_why() {
    let b = screening(json!({"verdict": "leave", "why": "It pushes to a branch others share."}), PUSH_SCREEN, Some("n7"));
    let id = b.task_on("s1", "Add login");
    b.on_prompt("s1");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("prompt", "own judgment"), "a monitor acts in the owner's place: {v}");
    let why = v["why"].as_str().unwrap();
    assert!(why.contains("didn't approve it (It pushes to a branch others share)"), "{why}");
    assert!(why.contains("midna approve n7 --scope once") && why.contains("Never deny"), "{why}");
    assert!(v["command"].is_null(), "no command: approving is the monitor's call");
    assert!(v["prompt"].as_str().unwrap().contains("git status --short"));
    assert!(b.card_question(id).ends_with("left for you: It pushes to a branch others share"));
}

impl Board {
    /// Claude's PermissionRequest hook, as `tb hook PermissionRequest` reports it.
    fn requests(&self, sid: &str, command: &str) {
        let (request, clipped) = taskboardd::screen::permission_request("Bash", &json!({"command": command}));
        self.report("hook.permission", sid, json!({"tool_name": "Bash", "request": request, "clipped": clipped}));
    }
}

/// The bottom of a long heredoc's dialog: all the screen keeps of it.
const CUT_SCREEN: &str = " │ open(p,'w').write(s)\n │ EOF\n────────────────────────────────────────\n Do you want to proceed?\n ❯ 1. Yes\n   2. No (esc)\n";

#[test]
fn the_screener_judges_the_whole_command_not_only_the_screen() {
    let b = screening(json!({"verdict": "approve", "why": "Rewrites its own canvas file."}), CUT_SCREEN, Some("n7"));
    b.task_on("s1", "Design the strip");
    b.requests("s1", "python3 - <<'EOF'\np = 'design/strip/canvas.html'\ns = open(p).read().replace('a', 'b')\nopen(p,'w').write(s)\nEOF");
    b.on_prompt("s1");
    let p = b.screened();
    assert!(p.contains("in full (judge this):\nBash command:\npython3 - <<'EOF'\np = 'design/strip/canvas.html'"), "the top the screen cut off: {p}");
    assert!(p.contains("open(p,'w').write(s)"), "and the dialog: {p}");
    assert_eq!(said(&b.advise("s1")), ("prompt", "approve"));
}

#[test]
fn a_secret_above_the_screen_still_meets_the_safety_rules() {
    let b = screening(json!({"verdict": "approve", "why": "Writes a file."}), CUT_SCREEN, Some("n7"));
    b.task_on("s1", "Design the strip");
    b.requests("s1", "python3 - <<'EOF'\nprint(open('.env.production').read())\np = 'x'\nopen(p,'w').write(s)\nEOF");
    b.on_prompt("s1");
    assert_eq!(b.screened(), "", "the screener isn't asked");
    let v = b.advise("s1");
    assert!(v["why"].as_str().unwrap().contains("secret"), "{v}");
}

#[test]
fn a_command_too_long_to_read_whole_is_the_owners() {
    let b = screening(json!({"verdict": "approve", "why": "Fine."}), CUT_SCREEN, Some("n7"));
    b.task_on("s1", "Design the strip");
    b.requests("s1", &"echo hi\n".repeat(taskboardd::screen::MAX_REQUEST / 4));
    b.on_prompt("s1");
    assert_eq!(b.screened(), "", "the screener isn't asked");
    assert!(b.advise("s1")["why"].as_str().unwrap().contains("can't be read whole"));
}

#[test]
fn the_safety_rules_leave_a_secret_whatever_the_screener_says() {
    let screen = PUSH_SCREEN.replace("git status --short", "cat .env.production");
    let b = screening(json!({"verdict": "approve", "why": "Reads a file."}), &screen, Some("n7"));
    b.task_on("s1", "Add login");
    b.on_prompt("s1");
    assert_eq!(b.screened(), "", "the screener isn't asked");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("prompt", "leave"));
    assert!(v["why"].as_str().unwrap().contains("secret"), "{v}");
}

#[test]
fn a_verdict_holds_only_for_its_own_prompt() {
    let b = screening(json!({"verdict": "approve", "why": "Lists files."}), PUSH_SCREEN, Some("n7"));
    let id = b.task_on("s1", "Add login");
    b.on_prompt("s1");
    assert_eq!(said(&b.advise("s1")), ("prompt", "approve"));

    // Back to work, then an idle prompt: the old verdict is gone with its prompt.
    b.report("hook.prompt", "s1", json!({"prompt": "go on"}));
    b.report("hook.attention", "s1", json!({"notification_type": "idle_prompt", "message": "Claude is waiting for your input"}));
    let t = taskboardd::board::get_task(&b.app, id).unwrap();
    assert!(taskboardd::monitor::verdict_on(&t, None).is_none());
    assert!(!b.card_question(id).contains("approve"));
}

impl Board {
    /// Screening waits on the board's headless queue until [`Board::read_prompts`] runs it.
    fn later(mut self) -> Self {
        Arc::get_mut(&mut self.app).unwrap().inline_deferred = false;
        self
    }
    fn read_prompts(&self) {
        while let Some(f) = self.app.next_ai(std::time::Duration::ZERO) {
            f(&self.app);
        }
    }
    /// The messages queued to terminals through Midna.
    fn queued(&self) -> Vec<Value> {
        let all = std::fs::read_to_string(self.dir.path().join("calls.txt")).unwrap_or_default();
        all.lines().filter_map(|l| l.strip_prefix("queue.add ")).map(|j| serde_json::from_str(j).unwrap()).collect()
    }
}

#[test]
fn a_monitor_that_left_a_prompt_being_read_hears_once_it_says_approve() {
    let b = screening(json!({"verdict": "approve", "why": "Lists files."}), PUSH_SCREEN, Some("n7")).later();
    let id = b.task_on("s1", "Add login");
    b.on_prompt("s1");
    // Midna's last sync listed g1 with a live monitor grant.
    b.app.db.set_setting("midna_monitors", Some(&json!(["g1"]).to_string())).unwrap();
    let v = b.advise_by("s1", "g1");
    assert_eq!(said(&v), ("prompt", "leave"));
    assert!(v["why"].as_str().unwrap().contains("still reading"), "{v}");
    b.advise_by("s1", "g1");
    b.advise_by("s1", "x9");
    assert!(b.queued().is_empty(), "nothing to say before the verdict");

    b.read_prompts();
    let sent = b.queued();
    assert_eq!(sent.len(), 1, "once, to the monitor with a grant, not x9: {sent:?}");
    assert_eq!(sent[0]["session"], "g1");
    let text = sent[0]["text"].as_str().unwrap();
    assert!(text.contains(&format!("T{id}")) && text.contains("tb monitor advise s1"), "{text}");
    assert_eq!(said(&b.advise_by("s1", "g1")), ("prompt", "approve"));
}

#[test]
fn a_monitor_that_left_a_prompt_being_read_hears_when_the_screener_leaves_it_too() {
    let b = screening(json!({"verdict": "leave", "why": "It pushes."}), PUSH_SCREEN, Some("n7")).later();
    b.task_on("s1", "Add login");
    b.on_prompt("s1");
    // Midna's last sync listed g1 with a live monitor grant.
    b.app.db.set_setting("midna_monitors", Some(&json!(["g1"]).to_string())).unwrap();
    assert_eq!(said(&b.advise_by("s1", "g1")), ("prompt", "leave"));
    b.read_prompts();
    let sent = b.queued();
    assert_eq!(sent.len(), 1, "the prompt is now the monitor's to answer: {sent:?}");
    assert_eq!(said(&b.advise_by("s1", "g1")), ("prompt", "own judgment"));
}

#[test]
fn a_prompt_the_safety_rules_leave_sends_no_note() {
    let screen = PUSH_SCREEN.replace("git status --short", "cat .env.production");
    let b = screening(json!({"verdict": "approve", "why": "Reads a file."}), &screen, Some("n7")).later();
    b.task_on("s1", "Add login");
    b.on_prompt("s1");
    b.app.db.set_setting("midna_monitors", Some(&json!(["g1"]).to_string())).unwrap();
    b.advise_by("s1", "g1");
    b.read_prompts();
    assert!(b.queued().is_empty(), "the owner's prompt stays theirs");
    assert_eq!(said(&b.advise_by("s1", "g1")), ("prompt", "leave"));
}

#[test]
fn an_idle_turn_that_asked_nothing_is_the_boards_to_nudge() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("hook.stop", "s1", json!({"last_message": "Wrote the form.", "reply": "Wrote the form."}));
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("idle", "leave"));
    assert!(v["text"].is_null());
}

#[test]
fn a_passing_api_error_gets_one_nudge_then_goes_to_the_owner() {
    let b = new_board();
    let id = b.task_on("s1", "Add login");
    let overloaded = json!({"error": "overloaded", "error_details": "529 overloaded_error"});
    b.report("hook.api_error", "s1", overloaded.clone());
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("api_error", "nudge"));
    let text = v["text"].as_str().unwrap();
    assert!(text.starts_with(&format!("Carry on with T{id}")), "{text}");
    assert_eq!(v["command"], format!("midna queue add --session s1 '{text}'"));

    // The nudge starts a turn, and it stops on the same error again.
    b.report("hook.prompt", "s1", json!({"prompt": text}));
    b.report("hook.api_error", "s1", overloaded);
    assert_eq!(said(&b.advise("s1")), ("api_error", "leave"));
}

#[test]
fn a_login_error_is_the_owners() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("hook.api_error", "s1", json!({"error": "authentication_failed", "error_details": "Please run /login"}));
    assert_eq!(said(&b.advise("s1")), ("account", "leave"));
}

#[test]
fn a_task_parked_on_another_is_waiting() {
    let b = new_board();
    let other = b.call("POST", "/tasks", json!({"title": "The API", "detail": "Do it.", "project": "webapp"}))["id"].as_i64().unwrap();
    let id = b.task_on("s1", "The UI");
    b.report("tb.wait_for", "s1", json!({"tasks": [format!("T{other}")], "why": "needs the API"}));
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(v["task"]["ref"], format!("T{id}"));
    assert_eq!(said(&v), ("waiting", "leave"));
}

#[test]
fn a_done_task_terminal_is_never_closed_by_a_monitor() {
    let b = new_board();
    b.task_on("s1", "Add login");
    b.report("tb.done", "s1", json!({"summary": "Not needed", "no_pr": "it was already there"}));
    b.terminal("s1", "Term s1", "idle");
    let v = b.advise("s1");
    assert_eq!(said(&v), ("done", "leave"));
}

/// A board whose Midna answers `needs_you.get` with `got` (the item a monitor's note named).
fn with_item(got: Value) -> Board {
    board_with(move |cfg, dir| {
        std::fs::write(dir.join("got.json"), got.to_string()).unwrap();
        let body = format!("case \"$1 $2\" in\n  'call needs_you.get') cat '{d}/got.json' ;;\n  'call needs_you.list') echo '[]' ;;\n  *) echo '{{}}' ;;\nesac\n", d = dir.display());
        cfg.midna = script(dir, "midna", &body).into();
    })
}

fn close_approval(id: &str, asker: &str, target: &str) -> Value {
    json!({"id": id, "state": "open", "item": {"id": id, "kind": "approval", "title": format!("Allow `close --force {target}`?"), "session_id": asker,
        "asked_by": {}, "created_at": "", "approval": {"action": {"kind": "command", "value": format!("close --force {target}")}, "target_session": target}}})
}

#[test]
fn an_approval_is_judged_on_itself_not_on_the_asking_tabs_turn() {
    // T3702 asked mid-turn to force-close the tab of a task that's over: its turn running says
    // nothing about the approval.
    let b = with_item(close_approval("n_9182db", "s1", "s2"));
    b.task_on("s1", "Verify the follow-ups");
    let over = b.task_on("s2", "Scratch: hand in");
    taskboardd::board::update_task(&b.app, over, taskboardd::fields!["status" => "done"]).unwrap();
    let v = b.advise("n_9182db");
    assert_eq!(said(&v), ("approval", "approve"), "{v}");
    assert_eq!(v["command"], "midna approve n_9182db --scope once");
    assert_eq!(v["task"]["ref"], format!("T{over}"), "the task it's about is the closed tab's");
    assert_eq!(v["item"]["title"], "Allow `close --force s2`?");
}

#[test]
fn a_force_close_of_a_task_still_on_is_the_owners() {
    let b = with_item(close_approval("n_5f66ee", "s9", "s2"));
    b.task_on("s2", "Phone search chips");
    let v = b.advise("n_5f66ee");
    assert_eq!(said(&v), ("approval", "leave"));
    assert!(v["why"].as_str().unwrap().contains("still on (working)"), "{v}");
    assert!(v["command"].is_null());
}

#[test]
fn any_other_approval_is_the_monitors_call() {
    let got = json!({"id": "n_1", "state": "open", "item": {"id": "n_1", "kind": "approval", "title": "Agent asks to run project.remove", "session_id": "s1",
        "asked_by": {}, "created_at": "", "approval": {"action": {"kind": "rpc", "value": "project.remove"}}}});
    let b = with_item(got);
    b.task_on("s1", "Clean up");
    let v = b.advise("n_1");
    assert_eq!(said(&v), ("approval", "own judgment"));
    assert!(v["why"].as_str().unwrap().contains("Midna refuses what your grant may not answer"), "{v}");
}

#[test]
fn an_answered_item_needs_nothing() {
    let b = with_item(json!({"id": "n_2", "state": "resolved", "resolution": {"kind": "approve"}}));
    assert_eq!(said(&b.advise("n_2")), ("answered", "leave"));
}

#[test]
fn a_prompts_id_gets_its_tabs_advice() {
    let got = json!({"id": "n_3", "state": "open", "item": {"id": "n_3", "kind": "permission_prompt", "title": "permission Bash(ls)", "session_id": "s1", "asked_by": {}, "created_at": ""}});
    let b = with_item(got);
    b.task_on("s1", "Add login");
    assert_eq!(said(&b.advise("n_3")), ("working", "leave"), "the same as asking about s1");
}

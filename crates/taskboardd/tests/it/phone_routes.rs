//! What a paired phone reads and does (docs/PHONE-API.md): each route answers in the contract's shape, an
//! action happens once however often it's sent, and only on an item that still waits. The signature and
//! Face ID are checked before this, in `phone_guard`.

use std::collections::BTreeSet;
use std::sync::Arc;

use serde_json::{json, Map, Value};
use taskboardd::api::{self, Query};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::phone_guard::{self, Checked};
use taskboardd::util::{iso, now_iso, now_ts, RowExt};
use taskboardd::{board, fields, handled, handoff, held, human, midna, p, pending_cut, phone_acts, phone_files, phone_gist, plan_review, reports, runner};

const PHONE: &str = "ph_1";

struct Board {
    app: Arc<App>,
    dir: tempfile::TempDir,
}

fn new_board() -> Board {
    new_board_with(|_| {})
}

fn new_board_with(set: impl FnOnce(&mut Config)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    set(&mut cfg);
    let claude = dir.path().join("fake-claude");
    std::fs::write(&claude, "#!/bin/sh\nhere=\"$(dirname \"$0\")\"\nprintf '%s\\n' \"$2\" >> \"$here/asked.txt\"\ncat \"$here/answer.json\"\n").unwrap();
    taskboardd::proc::make_runnable(&claude).unwrap();
    cfg.claude = claude.to_string_lossy().to_string();
    cfg.backlog.ai = true;
    let repo = dir.path().join("webapp");
    std::fs::create_dir_all(&repo).unwrap();
    for args in [&["init", "-q"][..], &["-c", "user.name=t", "-c", "user.email=t@t", "-c", "commit.gpgsign=false", "commit", "-q", "--allow-empty", "-m", "first"]] {
        assert!(std::process::Command::new("git").arg("-C").arg(&repo).args(args).status().unwrap().success());
    }
    let app = App::for_tests(cfg);
    app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
    let kind = "secure_enclave";
    app.db
        .insert("phones", fields!["id" => PHONE, "name" => "Alex's iPhone", "request_key" => "a", "request_key_type" => kind,
            "face_key" => "b", "face_key_type" => kind, "alerts" => "{}", "paired_at" => now_iso()])
        .unwrap();
    Board { app, dir }
}

type Said = Result<Value, (u16, Value)>;

impl Board {
    /// What the phone gets for a signed request, with Face ID where it needs it.
    fn ask(&self, method: &str, target: &str, body: &[u8]) -> Said {
        let (path, query) = target.split_once('?').map_or((target, None), |(p, q)| (p, Some(q)));
        let done = (|| {
            let m = phone_guard::find(method, path)?;
            let fields: Map<String, Value> = phone_guard::fields(m.route, query, body).map_err(taskboardd::phone_sign::Code::BadRequest)?;
            let again = phone_acts::before(&self.app, &m, PHONE, &fields)?;
            phone_guard::answer(&self.app, &m, Checked { phone: PHONE.into(), name: "Alex's iPhone".into(), fields, again })
        })();
        let response = done.map_err(|code| (code.status().as_u16(), code.json("Studio")))?;
        let bytes = tokio::runtime::Runtime::new().unwrap().block_on(axum::body::to_bytes(response.into_body(), 1 << 20)).unwrap();
        Ok(serde_json::from_slice(&bytes).unwrap())
    }
    fn get(&self, target: &str) -> Value {
        self.ask("GET", &format!("/tasks/api{target}"), b"").unwrap_or_else(|e| panic!("GET {target}: {e:?}"))
    }
    fn send(&self, id: &str, path: &str, mut body: Value) -> Said {
        body["request_id"] = json!(format!("0b9d1f0e-5a53-4c4e-9f0e-{:0>12}", id));
        self.ask("POST", &format!("/tasks/api{path}"), body.to_string().as_bytes())
    }
    /// A new request.
    fn act(&self, path: &str, body: Value) -> Said {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1000);
        self.send(&N.fetch_add(1, std::sync::atomic::Ordering::SeqCst).to_string(), path, body)
    }
    fn did(&self, path: &str, body: Value) -> Value {
        let v = self.act(path, body).unwrap_or_else(|e| panic!("POST {path}: {e:?}"));
        assert_eq!(v["ok"], true, "{path}");
        v
    }
    fn mac(&self, path: &str, body: Value) -> Value {
        api::dispatch(&self.app, "POST", path, &Query::new(), &body).unwrap_or_else(|e| panic!("POST {path}: {}", e.message))
    }
    fn task(&self, title: &str, extra: Value) -> i64 {
        let mut body = json!({"title": title, "detail": "Do it.", "project": "webapp"});
        body.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        self.mac("/tasks", body)["id"].as_i64().unwrap()
    }
    fn goal(&self, name: &str) -> i64 {
        self.mac("/goals", json!({"name": name, "project": "webapp"}))["id"].as_i64().unwrap()
    }
    fn set(&self, id: i64, f: Vec<(&str, Value)>) {
        board::update_task(&self.app, id, f).unwrap();
    }
    fn text(&self, id: i64, column: &str) -> String {
        board::get_task(&self.app, id).unwrap().st(column)
    }
    fn report(&self, session: &str, event: &str, extra: Value) {
        let mut b = json!({"event": event, "session": session, "claude_session": format!("c-{session}"), "cwd": "", "git": {"branch": "feature/x"}});
        b.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        reports::handle(&self.app, b, false).unwrap_or_else(|e| panic!("{event}: {}", e.message));
    }
    fn sessions(&self, ids: &[&str]) {
        let repo = self.dir.path().join("webapp");
        let on = |id: &&str| json!({"id": id, "name": format!("Term {id}"), "agent": "claude", "cwd": repo.to_string_lossy(), "status": {"state": "working"}});
        midna::sync(&self.app, &ids.iter().map(on).collect::<Vec<_>>(), &[]).unwrap();
    }
    /// Task `id` on terminal `session`, asking `q`.
    fn asks(&self, id: i64, session: &str, q: Value) {
        self.report(session, "tb.take", json!({"task": format!("T{id}")}));
        self.report(session, "tb.question", q);
    }
    /// The needs item about `r`.
    fn item(&self, r: &str) -> Value {
        let on = |path: &str| self.get(path)["items"].as_array().unwrap().iter().find(|i| i["ref"] == r).cloned();
        on("/phone/needs").or_else(|| on("/phone/needs?later=1")).unwrap_or_else(|| panic!("{r} isn't in {}", self.get("/phone/needs")))
    }
    fn key(&self, r: &str) -> Value {
        self.item(r)["key"].clone()
    }
    /// Closes work hours for now. Says when they open.
    fn outside_hours(&self) -> String {
        let opens = chrono::Local::now() + chrono::Duration::hours(3);
        let day = opens.format("%a").to_string().to_lowercase();
        self.mac("/hours", json!({"on": true, "start": opens.format("%H:%M").to_string(), "end": "23:59", "days": day}));
        opens.format("%Y-%m-%dT%H:%M").to_string()
    }
    /// A file the phone sent, by its id.
    fn file(&self, name: &str) -> i64 {
        use sha2::{Digest, Sha256};
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        let sum: String = Sha256::digest(name).iter().map(|b| format!("{b:02x}")).collect();
        let said = json!({"request_id": format!("0b9d1f0e-5a53-4c4e-9f0e-8{n:0>11}"), "name": name, "sha256": sum});
        let mut part = phone_files::Part::new(&self.app).unwrap();
        part.add(name.as_bytes()).unwrap();
        phone_files::keep(&self.app, PHONE, said.as_object().unwrap(), part).unwrap()["file"]["id"].as_i64().unwrap()
    }
    /// The names of what `of` has attached, newest first.
    fn attached(&self, of: &str) -> Vec<String> {
        self.get(&format!("/phone/attachments?of={of}"))["items"].as_array().unwrap().iter().map(|a| a["title"].as_str().unwrap().into()).collect()
    }
    /// What task `id`'s terminal is sent with the owner's replies, held ones included, oldest first.
    fn told(&self, id: i64) -> Vec<String> {
        let jobs = "SELECT args FROM jobs WHERE task_id = ? AND kind = 'deliver' AND purpose IN ('answer', 'design_changes') AND state = 'pending' ORDER BY id";
        self.app.db.q(jobs, p![id]).unwrap().iter().map(|j| board::job_args(j).st("text")).collect()
    }
    /// Where the Mac keeps file `id`.
    fn path(&self, id: i64) -> std::path::PathBuf {
        self.app.db.q1("SELECT path FROM phone_files WHERE id = ?", p![id]).unwrap().unwrap().st("path").into()
    }
    fn answers(&self, v: Value) {
        std::fs::write(self.dir.path().join("answer.json"), json!({"structured_output": v}).to_string()).unwrap();
    }
    /// The plan of `body`'s words, once Claude is done with it.
    fn planned(&self, body: Value) -> Value {
        let mut all = json!({"words": "Email people when their order ships.", "project": "webapp", "run": false});
        all.as_object_mut().unwrap().extend(body.as_object().unwrap().clone());
        let id = self.did("/phone/goal-plans", all)["plan"]["id"].clone();
        self.get(&format!("/phone/goal-plans/{id}"))
    }
    /// What Claude answers from now on: a plan, and what the check of it finds.
    fn plan_answer(&self, findings: Value) {
        let plan = json!({"name": "Shipping emails", "tldr": "People hear when their order ships.", "outcome": "Done when an email goes out.",
            "tasks": [{"title": "Send the email", "detail": "", "after": [], "stack_on": 0, "stack_merge": "tail"}], "checked": [], "findings": findings});
        std::fs::write(self.dir.path().join("answer.json"), json!({"structured_output": plan}).to_string()).unwrap();
    }
}

fn code(said: Said) -> (u16, String) {
    let (status, v) = said.unwrap_err();
    (status, v["code"].as_str().unwrap().to_string())
}

// ------------------------------------------------------------------ reads

fn fixture(name: &str) -> Vec<Value> {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/phone-api");
    serde_json::from_slice(&std::fs::read(dir.join(name)).unwrap()).unwrap()
}

/// `got` has the fields one of `examples` has, at every depth. An empty list or a null says nothing.
fn same_shape(at: &str, got: &Value, examples: &[&Value]) {
    match got {
        Value::Object(o) => {
            let like: Vec<_> = examples.iter().filter_map(|e| e.as_object()).collect();
            if like.is_empty() {
                assert!(examples.iter().all(|e| e.is_null()) , "{at}: {got} isn't in the contract's example");
                return;
            }
            let names: BTreeSet<_> = o.keys().collect();
            assert!(like.iter().any(|e| e.keys().collect::<BTreeSet<_>>() == names), "{at}: {names:?} isn't any of {:?}", like.iter().map(|e| e.keys().collect::<Vec<_>>()).collect::<Vec<_>>());
            for (k, v) in o {
                same_shape(&format!("{at}.{k}"), v, &like.iter().filter_map(|e| e.get(k)).collect::<Vec<_>>());
            }
        }
        Value::Array(a) => {
            let like: Vec<&Value> = examples.iter().filter_map(|e| e.as_array()).flatten().collect();
            if !like.is_empty() {
                a.iter().for_each(|v| same_shape(&format!("{at}[]"), v, &like));
            }
        }
        _ => {}
    }
}

#[test]
fn every_read_has_the_contracts_shape() {
    let b = new_board();
    b.mac("/projects/webapp", json!({"releases": "on"}));
    b.sessions(&["s1", "s2"]);
    let g = b.goal("Gift cards");
    let (one, two) = (b.task("Add a page", json!({"goal_id": g})), b.task("Add the balance", json!({"goal_id": g})));
    let failed = b.task("Send the card", json!({}));
    b.set(failed, fields!["status" => "done", "failed" => 1, "finished_at" => now_iso(), "summary" => "No mail server."]);
    b.asks(one, "s1", json!({"text": "Which page?", "options": ["Cart: Next to the total", "Account"]}));
    b.report("s2", "tb.take", json!({"task": format!("T{two}")}));
    b.app.db.x("UPDATE goals SET ran_at = ? WHERE id = ?", p![now_iso(), g]).unwrap();
    let i = b.did("/ideas", json!({"title": "Split a card", "project": "webapp"}))["ref"].as_str().unwrap().to_string();
    let k = b.did("/backlog", json!({"title": "The cart forgets a code", "kind": "bug", "project": "webapp"}))["ref"].as_str().unwrap()[1..].to_string();
    b.app.db.x("INSERT INTO releases(project, name, cut_at) VALUES('webapp', 'v2', ?)", p![now_iso()]).unwrap();
    let r = b.app.db.val("SELECT MAX(id) FROM releases", p![]).unwrap();
    let plan = b.did("/phone/goal-plans", json!({"words": "Email people", "project": "webapp", "run": false}))["plan"]["id"].clone();
    handled::record(&b.app, two, "recheck", "Answered itself", json!({})).unwrap();
    let shut = b.task("Order a card reader", json!({"kind": "human", "goal_id": g}));
    b.set(shut, fields!["status" => "done", "owner_answer" => "cant_do", "finished_at" => now_iso()]);
    let whole = fixture("reads.json");
    for (route, target) in [
        ("/phone/mac", "/phone/mac".into()),
        ("/phone/me", "/phone/me".into()),
        ("/phone/projects", "/phone/projects".into()),
        ("/phone/needs", "/phone/needs".into()),
        ("/phone/needs/held", "/phone/needs/held".into()),
        ("/phone/needs/closed", "/phone/needs/closed".into()),
        ("/phone/goals", "/phone/goals?state=running".into()),
        ("/phone/goals/:id", format!("/phone/goals/{g}")),
        ("/phone/goal-plans", "/phone/goal-plans".into()),
        ("/phone/goal-plans/:id", format!("/phone/goal-plans/{plan}")),
        ("/phone/tasks", format!("/phone/tasks?goal=G{g}")),
        ("/phone/tasks/:id", format!("/phone/tasks/{one}")),
        ("/phone/tasks/:id", format!("/phone/tasks/{failed}")),
        ("/phone/history", format!("/phone/history?of=T{one}")),
        ("/phone/attachments", format!("/phone/attachments?of=G{g}")),
        ("/phone/text", format!("/phone/text?of=T{one}&field=detail")),
        ("/phone/ideas", "/phone/ideas?project=webapp".into()),
        ("/phone/ideas/:ref", format!("/phone/ideas/{i}")),
        ("/phone/backlog", "/phone/backlog?project=webapp".into()),
        ("/phone/backlog/:id", format!("/phone/backlog/{k}")),
        ("/phone/releases/:ref", format!("/phone/releases/R{r}")),
        ("/phone/releases/:ref", "/phone/releases/unreleased?project=webapp".into()),
        ("/phone/releases/:ref/work", "/phone/releases/unreleased/work?project=webapp".into()),
        ("/releases", "/releases?project=webapp&limit=30".into()),
        ("/handled", "/handled?project=webapp".into()),
        ("/search", "/search?q=page".into()),
    ] {
        let examples: Vec<&Value> = whole.iter().filter(|e| e["route"] == route && e["status"] == 200).map(|e| &e["answer"]).collect();
        assert!(!examples.is_empty(), "{route}");
        same_shape(&target, &b.get(&target), &examples);
    }
    let kinds: BTreeSet<String> = b.get("/phone/needs")["items"].as_array().unwrap().iter().map(|i| i["kind"].as_str().unwrap().into()).collect();
    let alert = b.get("/phone/needs")["items"].as_array().unwrap().iter().find(|i| i["kind"] == "alert").unwrap()["text"].clone();
    assert!(alert.as_str().unwrap().contains("couldn't be planned"), "{alert}");
    assert_eq!(kinds, ["alert", "failed", "question"].map(String::from).into());
    assert_eq!(b.get("/phone/mac")["needs"], 3);
}

#[test]
fn work_gone_quiet_says_why_once() {
    let b = new_board();
    let t = b.task("Take card payments", json!({}));
    b.app.db.update("tasks", &json!(t), fields!["status" => "done", "pr_num" => 7, "pr_state" => "OPEN"]).unwrap();
    let said = json!({"title": "Take card payments", "detail": "PR #7 is open with no update since Dec 17"});
    let text = format!("T{t}: Take card payments. PR #7 is open with no update since Dec 17.");
    taskboardd::dispatch::add_alert_keyed_with(&b.app, &text, Some(t), None, &format!("quiet:T{t}"), said).unwrap();
    let item = b.get("/phone/needs")["items"][0].clone();
    assert_eq!((&item["kind"], &item["ref"]), (&json!("alert"), &json!(format!("T{t}"))));
    assert_eq!((&item["text"], &item["background"]), (&json!("PR #7 is open with no update since Dec 17."), &Value::Null));
}

#[test]
fn an_alert_that_names_a_command_still_has_words() {
    let b = new_board();
    let t = b.task("Take card payments", json!({}));
    for (raised, shown) in [
        (" couldn't be handed in after its design was approved: feat isn't pushed: git push -u origin feat, then run tb submit again.", format!("T{t} couldn't be handed in after its design was approved: feat isn't pushed.")),
        (": tb submit was turned back after its design was approved", "It needs a look on your Mac.".replace("your Mac", if cfg!(windows) { "your PC" } else if cfg!(target_os = "linux") { "your computer" } else { "your Mac" })),
    ] {
        taskboardd::dispatch::add_alert(&b.app, &format!("T{t}{raised}"), Some(t), None, None, None).unwrap();
        let items = b.get("/phone/needs")["items"].clone();
        assert!(items.as_array().unwrap().iter().any(|i| i["kind"] == "alert" && i["text"] == shown), "{items}");
    }
}

#[test]
fn a_search_finds_a_word_that_is_still_being_typed() {
    let b = new_board();
    let t = b.task("Send notifications", json!({}));
    b.task("Print the denotification", json!({}));
    for q in ["notif", "notifica", "notifications", "send%20notifica"] {
        let hits: Vec<_> = b.get(&format!("/search?q={q}"))["hits"].as_array().unwrap().iter().map(|h| h["ref"].clone()).collect();
        assert_eq!(hits, [json!(format!("T{t}"))], "{q}");
    }
}

/// Each task's ref in the answer to `target`, and the answer's total.
fn listed(b: &Board, target: &str) -> (Vec<String>, i64) {
    let v = b.get(target);
    (v["items"].as_array().unwrap().iter().map(|t| t["ref"].as_str().unwrap().to_string()).collect(), v["total"].as_i64().unwrap())
}

#[test]
fn a_goals_tasks_are_counted_and_found_by_what_they_mean_to_the_owner() {
    let b = new_board();
    let g = b.goal("Gift cards");
    let in_wave = |title: &str, wave: i64, f: Vec<(&str, Value)>| {
        let id = b.task(title, json!({"goal_id": g, "wave": wave, "status": "planned"}));
        if !f.is_empty() {
            b.set(id, f);
        }
        id
    };
    let done = || fields!["status" => "done", "finished_at" => now_iso()];
    let failed = || fields!["status" => "done", "failed" => 1, "finished_at" => now_iso()];
    b.sessions(&["s1", "s2"]);
    let finished = in_wave("Store a card", 1, done());
    let skipped = in_wave("Import old cards", 1, failed());
    let asks = in_wave("Pick a page", 2, vec![]);
    b.asks(asks, "s1", json!({"text": "Which page?"}));
    let design = in_wave("Design the card", 2, fields!["status" => "needs", "kind" => "design", "design_approval" => r#"{"state":"waiting"}"#]);
    let owner = b.task("Order a reader", json!({"goal_id": g, "wave": 2, "kind": "human"}));
    b.set(owner, fields!["status" => "needs"]);
    let broke = in_wave("Email the card", 2, failed());
    let lost = in_wave("Print the card", 2, fields!["status" => "needs", "needs_reason" => "lost", "lost" => 1]);
    let unstarted = in_wave("Show the balance", 2, fields!["status" => "needs", "needs_reason" => "start_failed"]);
    let alone = in_wave("Check the network", 2, fields!["status" => "needs", "needs_reason" => "api_error"]);
    let works = in_wave("Take a card", 2, vec![]);
    b.report("s2", "tb.take", json!({"task": format!("T{works}")}));
    let queued = in_wave("Refund a card", 3, fields!["status" => "queued"]);
    let planned = in_wave("Re-check the cart’s codes", 3, vec![]);
    b.app.db.x("UPDATE goals SET ran_at = ? WHERE id = ?", p![now_iso(), g]).unwrap();
    b.app.db.x("INSERT OR REPLACE INTO goal_waves(goal_id, wave, released_at) VALUES(?, 1, ?)", p![g, now_iso()]).unwrap();

    let r = |id: i64| taskboardd::human::task_ref(&board::get_task(&b.app, id).unwrap());
    let find = |q: &str| listed(&b, &format!("/phone/tasks?goal=G{g}{q}"));
    let refs = |ids: &[i64]| (ids.iter().map(|i| r(*i)).collect::<Vec<_>>(), ids.len() as i64);
    assert_eq!(find("&group=needs"), refs(&[asks, design, owner]));
    assert_eq!(find("&group=stuck"), refs(&[broke, lost, unstarted]));
    assert_eq!(find("&group=working"), refs(&[alone, works]));
    assert_eq!(find("&group=waiting"), refs(&[queued, planned]));
    assert_eq!(find("&group=done"), refs(&[finished, skipped]));
    assert_eq!(find("&group=waiting,done"), refs(&[finished, skipped, queued, planned]));
    assert_eq!(find("&group=waiting%2Cdone&wave=1"), refs(&[finished, skipped]));
    assert_eq!(find("&group=done&limit=1"), (vec![r(finished)], 2), "the total is every match");

    let goal = b.get(&format!("/phone/goals/{g}"));
    assert_eq!(goal["counts"], json!({"needs": 3, "stuck": 3, "working": 2, "waiting": 2, "done": 2}));
    assert_eq!(goal["waves"][0]["counts"], json!({"needs": 0, "stuck": 0, "working": 0, "waiting": 0, "done": 2}));
    assert_eq!(goal["waves"][1]["counts"], json!({"needs": 3, "stuck": 3, "working": 2, "waiting": 0, "done": 0}));
    assert_eq!(b.get(&format!("/phone/tasks/{asks}"))["group"], "needs");

    assert_eq!(find("&q=card"), refs(&[design, broke, lost, works, queued, finished, skipped]), "what needs the owner first");
    assert_eq!(find("&q=card&group=stuck"), refs(&[broke, lost]));
    assert_eq!(find("&q=recheck"), refs(&[planned]));
    assert_eq!(find("&q=re-check%20carts"), refs(&[planned]));
    assert_eq!(find(&format!("&q=t{works}")).0[0], r(works));
    assert_eq!(find("&q=--"), refs(&[]));

    // An answer kept for the morning leaves nothing for the owner to do.
    b.outside_hours();
    b.did(&format!("/tasks/{asks}/answer"), json!({"for": b.key(&r(asks)), "text": "Cart", "when": "morning"}));
    assert_eq!(find("&group=waiting"), refs(&[asks, queued, planned]));
    for bad in ["goal=G1&group=nope", "goal=G1&wave=two", "group=needs", "goal=none&q=card", "wave=1"] {
        assert_eq!(code(b.ask("GET", &format!("/tasks/api/phone/tasks?{bad}"), b"")), (400, "bad_request".into()), "{bad}");
    }
}

#[test]
fn a_list_comes_in_pages_that_miss_and_repeat_nothing() {
    let b = new_board();
    let made: Vec<String> = (0..7).map(|n| format!("T{}", b.task(&format!("Step {n}"), json!({})))).collect();
    let (mut got, mut cursor) = (vec![], String::new());
    loop {
        let v = b.get(&format!("/phone/tasks?limit=3{cursor}"));
        got.extend(v["items"].as_array().unwrap().iter().map(|t| t["ref"].as_str().unwrap().to_string()));
        if got.len() == 3 {
            // One that's new or gone between two pages moves nothing else.
            b.task("Late", json!({}));
        }
        let Some(next) = v["next"].as_str() else { break };
        cursor = format!("&cursor={next}");
    }
    got.retain(|r| made.contains(r));
    assert_eq!(got.len(), 7, "{got:?}");
    assert_eq!(got.iter().collect::<BTreeSet<_>>().len(), 7);
    assert_eq!(code(b.ask("GET", "/tasks/api/phone/tasks?cursor=c_nonsense", b"")), (400, "bad_request".into()));
}

// ------------------------------------------------------------------ acting

#[test]
fn an_answer_is_given_once_and_only_to_its_question() {
    let b = new_board();
    b.sessions(&["s1", "s2"]);
    let (one, two) = (b.task("Add a page", json!({})), b.task("Add the balance", json!({})));
    b.asks(one, "s1", json!({"text": "Which page?", "options": ["Cart", "Account"]}));
    b.asks(two, "s2", json!({"text": "Which colour?"}));
    let (k1, k2) = (b.key(&format!("T{one}")), b.key(&format!("T{two}")));
    let path = format!("/tasks/{one}/answer");
    let body = json!({"for": k1, "text": "Cart", "when": "now"});

    assert_eq!(code(b.act(&path, json!({"for": k2, "text": "Cart", "when": "now"}))), (409, "conflict".into()));
    assert_eq!(b.act(&format!("/tasks/{one}/pick"), json!({"for": k1, "answers": [[1]]})).unwrap_err().1["code"], "conflict");
    assert_eq!(b.text(one, "status"), "needs");

    assert_eq!(b.send("1", &path, body.clone()), Ok(json!({"ok": true, "held_until": null, "files": []})));
    assert_eq!(b.send("1", &path, body.clone()), Ok(json!({"ok": true, "held_until": null, "files": []})), "sent again after a lost answer");
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM events WHERE task_id = ? AND kind = 'answer'", p![one]).unwrap(), 1);
    assert_eq!(code(b.send("1", &path, json!({"for": k1, "text": "Account", "when": "now"}))), (409, "request_id_reused".into()));
    let (status, late) = b.act(&path, body).unwrap_err();
    assert_eq!((status, &late["code"]), (409, &json!("already_handled")));
    assert!(late["error"].as_str().unwrap().starts_with("You answered this from Alex's iPhone at "), "{late}");

    b.mac(&format!("/tasks/{two}/answer"), json!({"text": "Blue"}));
    let late = b.act(&format!("/tasks/{two}/answer"), json!({"for": k2, "text": "Red", "when": "now"})).unwrap_err().1;
    assert!(late["error"].as_str().unwrap().starts_with("You answered this on the Mac at "), "{late}");
}

#[test]
fn a_question_with_no_choices_has_no_ask() {
    let b = new_board();
    b.sessions(&["s1", "s2"]);
    let (plain, choices) = (b.task("Add a page", json!({})), b.task("Add the balance", json!({})));
    b.asks(plain, "s1", json!({"text": "Which page?"}));
    b.asks(choices, "s2", json!({"text": "Which colour?", "options": ["Blue"]}));
    let item = b.item(&format!("T{plain}"));
    assert_eq!((&item["kind"], &item["text"]), (&json!("question"), &json!("Which page?")));
    assert_eq!(item.get("ask"), Some(&Value::Null), "{item}");
    let question = json!({"question": "Which colour?", "header": "", "multi": false, "options": [{"label": "Blue", "description": ""}]});
    assert_eq!(b.item(&format!("T{choices}"))["ask"], json!({"picker": false, "questions": [question]}));
}

#[test]
fn an_answer_that_waits_can_be_changed_and_taken_back() {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Add a page", json!({}));
    b.asks(t, "s1", json!({"text": "Which page?"}));
    let (opens, key) = (b.outside_hours(), b.key(&format!("T{t}")));
    let (answer, back) = (format!("/tasks/{t}/answer"), format!("/tasks/{t}/take-back"));
    let kept = || board::task_context(&board::get_task(&b.app, t).unwrap()).get("answers").cloned();
    assert_eq!(code(b.act(&back, json!({"for": key}))), (409, "conflict".into()), "nothing waits");

    b.did(&answer, json!({"for": key, "text": "Cart", "when": "morning"}));
    b.did(&answer, json!({"for": key, "text": "Account", "when": "morning"}));
    let held = b.get("/phone/needs/held");
    let shapes = fixture("reads.json");
    same_shape("held", &held, &shapes.iter().filter(|e| e["route"] == "/phone/needs/held").map(|e| &e["answer"]).collect::<Vec<_>>());
    assert_eq!((&held["total"], &held["items"][0]["key"]), (&json!(1), &key));
    assert_eq!(held["items"][0]["held"], json!({"said": "Account", "until": opens, "answers": null, "other": null, "files": []}));
    assert_eq!(kept().unwrap().as_array().unwrap().len(), 1, "the first answer is forgotten");

    b.did(&back, json!({"for": key}));
    assert_eq!((b.get("/phone/needs/held")["total"].clone(), b.key(&format!("T{t}"))), (json!(0), key.clone()));
    assert_eq!(kept().unwrap(), json!([]));
    b.did(&answer, json!({"for": key, "text": "Cart", "when": "morning"}));
    assert_eq!(b.did(&answer, json!({"for": key, "text": "Cart", "when": "now"}))["held_until"], Value::Null, "sent now instead");
    assert_eq!(b.get("/phone/needs/held")["total"], 0);
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM jobs WHERE task_id = ? AND purpose = 'answer' AND state = 'pending'", p![t]).unwrap(), 1);
}

#[test]
fn an_answer_for_the_morning_says_when_it_goes() {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Add a page", json!({}));
    b.asks(t, "s1", json!({"text": "Which page?"}));
    let opens = b.outside_hours();
    let v = b.did(&format!("/tasks/{t}/answer"), json!({"for": b.key(&format!("T{t}")), "text": "Cart", "when": "morning"}));
    assert_eq!(b.get("/phone/needs")["items"], json!([]), "answered, so it's off the list");
    assert_eq!(v["held_until"], opens);
}

#[test]
fn a_request_that_failed_can_be_sent_again_and_one_cut_short_says_so() {
    let b = new_board();
    let t = b.task("Add a page", json!({}));
    let path = format!("/tasks/{t}/requeue");
    assert_eq!(b.send("1", &path, json!({})).unwrap_err().0, 409, "nothing to try again");
    b.set(t, fields!["status" => "done", "failed" => 1, "finished_at" => now_iso()]);
    assert_eq!(b.send("1", &path, json!({})), Ok(json!({"ok": true})));

    // The board stopped in the middle of one.
    b.app.db.x("UPDATE phone_requests SET answer = NULL", p![]).unwrap();
    assert_eq!(code(b.send("1", &path, json!({}))), (409, "conflict".into()));
    // A day later its id is free.
    b.send("2", "/ideas", json!({"title": "Widgets", "project": "webapp"})).unwrap();
    b.app.db.x("UPDATE phone_requests SET at = ?", p![iso(now_ts() - 25.0 * 3600.0)]).unwrap();
    b.send("2", "/ideas", json!({"title": "Dark mode", "project": "webapp"})).unwrap();
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM phone_requests", p![]).unwrap(), 1);
}

#[test]
fn the_same_request_twice_at_once_does_it_once() {
    let b = new_board();
    let sent: Vec<Said> = std::thread::scope(|s| {
        let all: Vec<_> = (0..6).map(|_| s.spawn(|| b.send("1", "/ideas", json!({"title": "Widgets", "project": "webapp"})))).collect();
        all.into_iter().map(|t| t.join().unwrap()).collect()
    });
    assert!(sent.iter().all(|r| *r == Ok(json!({"ok": true, "ref": "I1"}))), "{sent:?}");
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM ideas", p![]).unwrap(), 1);
}

#[test]
fn the_owner_approves_and_reports_from_the_phone() {
    let b = new_board();
    let design = |title: &str| {
        let t = b.task(title, json!({}));
        b.set(t, fields!["kind" => "design", "status" => "needs", "needs_reason" => "approval", "question" => "Approve the design?",
            "design_approval" => json!({"state": "waiting", "round": 1}).to_string()]);
        (t, b.key(&format!("T{t}")))
    };
    let state = |t: i64| serde_json::from_str::<Value>(&b.text(t, "design_approval")).unwrap()["state"].clone();
    let (t, key) = design("Design the inbox");
    b.did(&format!("/tasks/{t}/design/approve"), json!({"for": key}));
    assert_eq!(state(t), "approved");
    let (t, key) = design("Design the page");
    assert_eq!(b.act(&format!("/tasks/{t}/design/changes"), json!({"for": key, "note": "x".repeat(2001)})).unwrap_err().1["error"], "\"note\" can be up to 2,000 characters.");
    b.did(&format!("/tasks/{t}/design/changes"), json!({"for": key, "note": "Bigger."}));
    assert_eq!(state(t), "changes");

    let todo = |title: &str| {
        let h = b.task(title, json!({"kind": "human"}));
        b.set(h, fields!["status" => "needs", "needs_reason" => "human"]);
        (h, b.key(&format!("H{h}")))
    };
    let (h, key) = todo("Turn on payments");
    b.did(&format!("/tasks/{h}/did"), json!({"for": key, "note": "Test mode is on."}));
    assert_eq!(b.text(h, "status"), "done");
    let (h, key) = todo("Open an account");
    b.did(&format!("/tasks/{h}/owner-answer"), json!({"for": key, "answer": "waiting", "note": "The bank", "until": "2099-01-01"}));
    assert!(!b.item(&format!("H{h}"))["later"].is_null());
    b.did(&format!("/tasks/{h}/owner-answer"), json!({"for": key, "answer": "not_needed"}));
    assert_eq!(b.text(h, "status"), "done");
}

#[test]
fn an_alert_can_be_dismissed_and_brought_back() {
    let b = new_board();
    let alerts = || b.get("/phone/needs")["items"].as_array().unwrap().iter().filter(|i| i["kind"] == "alert").cloned().collect::<Vec<_>>();
    taskboardd::dispatch::add_alert(&b.app, "The upload is slow", None, None, None, None).unwrap();
    let up = alerts();
    assert_eq!(up[0]["can"], json!(["dismiss", "put_off"]));
    let id = up[0]["put_off_id"].as_str().unwrap().to_string();
    b.did(&format!("/alerts/{id}/dismiss"), json!({}));
    assert_eq!(alerts(), Vec::<Value>::new());
    b.did(&format!("/alerts/{id}/restore"), json!({}));
    assert_eq!(alerts()[0]["key"], up[0]["key"]);
    b.did(&format!("/alerts/{id}/dismiss"), json!({}));

    // A weekly review can go from a phone, which can't open it.
    taskboardd::dispatch::add_quiet_alert(&b.app, "2 fixes suggested", "weekly:1", json!({})).unwrap();
    let id = alerts()[0]["put_off_id"].as_str().unwrap().to_string();
    b.did(&format!("/alerts/{id}/dismiss"), json!({}));

    taskboardd::dispatch::raise(&b.app, "The disk is full", None, None, Some("disk"), true).unwrap();
    let urgent = alerts().remove(0);
    assert_eq!(urgent["can"], json!(["put_off"]));
    assert_eq!(b.act(&format!("/alerts/{}/dismiss", urgent["put_off_id"].as_str().unwrap()), json!({})).unwrap_err().0, 409);
}

#[test]
fn a_dropped_cut_names_its_release_until_one_goes_out() {
    let b = new_board();
    b.mac("/projects/webapp", json!({"releases": "on"}));
    let t = b.task("Add a page", json!({}));
    b.mac("/releases", json!({"name": "v1.5", "project": "webapp", "after": [format!("T{t}")]}));
    b.set(t, fields!["status" => "done", "failed" => 1, "finished_at" => now_iso()]);
    pending_cut::sweep(&b.app).unwrap();
    let alert = || b.get("/phone/needs")["items"].as_array().unwrap().iter().find(|i| i["kind"] == "alert").cloned();
    let up = alert().unwrap();
    assert_eq!((&up["title"], &up["release"], &up["project"]), (&json!("v1.5 wasn't released"), &json!("v1.5"), &json!("webapp")));
    assert_eq!(up["text"], format!("Its cut was dropped: T{t} failed."));
    pending_cut::sweep(&b.app).unwrap();
    assert!(alert().is_some(), "nothing went out yet");

    let done = b.task("Fix the upload", json!({}));
    b.set(done, fields!["status" => "done", "finished_at" => now_iso()]);
    b.mac("/releases", json!({"name": "v1.6", "project": "webapp"}));
    pending_cut::sweep(&b.app).unwrap();
    assert_eq!(alert(), None);
}

#[test]
fn an_issue_that_holds_a_pr_is_approved_or_rejected() {
    let b = new_board();
    let k = b.mac("/backlog", json!({"title": "Totals are wrong", "kind": "bug", "project": "webapp"}))["ref"].as_str().unwrap().to_string();
    let n: i64 = k[1..].parse().unwrap();
    b.app.db.update("issues", &json!(n), fields!["asks_owner" => 1]).unwrap();
    let key = taskboardd::samepr::ask_key(n);
    taskboardd::dispatch::add_alert_keyed_with(&b.app, "It holds a PR", None, None, &key, json!({"title": "It holds a PR", "issue": k})).unwrap();
    let item = b.get("/phone/needs")["items"][0].clone();
    assert_eq!((&item["issue"], &item["can"]), (&json!(k), &json!(["approve_fix", "reject_fix", "put_off"])));
    let path = format!("/backlog/{n}/critical");
    b.did(&path, json!({"approve": false}));
    assert_eq!(b.get("/phone/needs")["total"], 0);
    assert_eq!(b.act(&path, json!({"approve": true})).unwrap_err().0, 409);
}

#[test]
fn an_item_can_be_put_off_and_brought_back() {
    let b = new_board();
    b.sessions(&["s1"]);
    let (asking, failed) = (b.task("Add a page", json!({})), b.task("Send the card", json!({})));
    b.asks(asking, "s1", json!({"text": "Which page?"}));
    b.set(failed, fields!["status" => "done", "failed" => 1, "finished_at" => now_iso()]);
    for t in [asking, failed] {
        let r = format!("T{t}");
        let (key, id) = (b.key(&r), b.item(&r)["put_off_id"].as_str().unwrap().replace(':', "%3A"));
        assert!(b.item(&r)["later"].is_null());
        b.did(&format!("/alerts/{id}/snooze"), json!({"mins": 60}));
        assert!(!b.item(&r)["later"].is_null(), "{r}");
        assert_eq!(b.key(&r), key, "it's the same item");
        b.did(&format!("/alerts/{id}/restore"), json!({}));
        assert!(b.item(&r)["later"].is_null(), "{r}");
        assert_eq!(b.act(&format!("/alerts/{id}/restore"), json!({})).unwrap_err().0, 404);
        assert_eq!(b.did(&format!("/alerts/{id}/snooze"), json!({"until": "back"}))["ok"], true);
        assert_eq!(b.item(&r)["later"], json!({"until": null, "after_goal": null, "back": true}), "{r}");
    }
}

#[test]
fn a_todo_closed_without_doing_it_is_listed_today_and_reopens() {
    let b = new_board();
    let g = b.goal("Gift cards");
    let closed = |q: &str| b.get(&format!("/phone/needs/closed{q}"))["items"].as_array().unwrap().iter().map(|i| (i["ref"].as_str().unwrap().to_string(), i["how"].as_str().unwrap().to_string())).collect::<Vec<_>>();
    let mut keys = vec![];
    for how in ["not_needed", "cant_do", "did"] {
        let h = b.task(how, json!({"kind": "human", "goal_id": g}));
        b.set(h, fields!["status" => "needs", "needs_reason" => "human"]);
        let item = b.item(&format!("H{h}"));
        keys.push((h, item["key"].clone()));
        match how {
            "did" => b.did(&format!("/tasks/{h}/did"), json!({"for": item["key"]})),
            how => {
                assert!(item["can"].as_array().unwrap().contains(&json!(how)), "{how}");
                b.did(&format!("/tasks/{h}/owner-answer"), json!({"for": item["key"], "answer": how}))
            }
        };
    }
    let (not_needed, cant) = ((format!("H{}", keys[0].0), "not_needed".to_string()), (format!("H{}", keys[1].0), "cant_do".to_string()));
    let mut got = closed("?project=webapp");
    got.sort();
    assert_eq!(got, [not_needed.clone(), cant.clone()], "Done isn't one, it's finished");
    assert!(closed("?project=other").is_empty());

    b.set(keys[1].0, fields!["finished_at" => iso(now_ts() - 86_400.0 * 2.0)]);
    assert_eq!(closed(""), [not_needed], "only today's");

    for (h, key) in keys {
        b.did(&format!("/tasks/{h}/owner-reopen"), json!({}));
        assert_ne!(b.key(&format!("H{h}")), key, "it asks again");
        assert_eq!(b.act(&format!("/tasks/{h}/owner-reopen"), json!({})).unwrap_err().0, 409);
    }
    assert!(closed("").is_empty());
}

#[test]
fn a_background_the_mac_shortened_reaches_the_phone_whole() {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Put it on TestFlight", json!({}));
    b.report("s1", "tb.take", json!({"task": format!("T{t}")}));
    let done = format!("Build 5 is on TestFlight; {}the end", "the checks passed; ".repeat(20));
    b.report("s1", "tb.checkpoint", json!({"done": ["Older", done], "next": ["Check the iPhone"]}));
    assert!(b.text(t, "latest").ends_with('…'), "a card on the Mac has room for a line");
    b.report("s1", "tb.question", json!({"text": "Claude needs your permission"}));
    let whole = format!("{done}.\n\nNext: Check the iPhone.");
    let item = b.item(&format!("T{t}"));
    assert_eq!((&item["background"], &item["gist"], &item["cut"]), (&json!(whole), &json!([]), &json!([])));
}

#[test]
fn a_very_long_background_comes_with_a_gist_and_pages() {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Put it on TestFlight", json!({}));
    b.report("s1", "tb.take", json!({"task": format!("T{t}")}));
    let done = format!("{}the end", "a check passed; ".repeat(400));
    b.report("s1", "tb.checkpoint", json!({"done": [done]}));
    b.report("s1", "tb.question", json!({"text": "Claude needs your permission"}));
    let r = format!("T{t}");
    let item = b.item(&r);
    let start = item["background"].as_str().unwrap();
    assert_eq!((start.chars().count(), &item["cut"], &item["gist"]), (4_000, &json!(["background"]), &json!([])));
    let rest = b.get(&format!("/phone/text?of={}&field=background&from=4000", item["key"].as_str().unwrap()));
    assert_eq!(format!("{start}{}", rest["text"].as_str().unwrap()), format!("{done}."));

    let answer = |points: Value| std::fs::write(b.dir.path().join("answer.json"), json!({"structured_output": {"points": points}}).to_string()).unwrap();
    answer(json!(["Build 5 is on TestFlight.", "The iPhone is next."]));
    phone_gist::tick(&b.app).unwrap();
    assert_eq!(b.item(&r)["gist"], json!(["Build 5 is on TestFlight.", "The iPhone is next."]));
    assert_eq!(b.item(&r)["key"], item["key"], "it's the same item");
    answer(json!(["Something else."]));
    phone_gist::tick(&b.app).unwrap();
    assert_eq!(b.item(&r)["gist"][0], "Build 5 is on TestFlight.", "asked once");
}

#[test]
fn an_item_says_what_it_holds_and_what_there_is_to_look_at() {
    let b = new_board();
    let g = b.goal("Gift cards");
    let h = b.task("Make a payment account", json!({"kind": "human", "goal_id": g, "detail": "Only you can sign.\n1. Sign up.\n2. Turn on test mode."}));
    b.set(h, fields!["status" => "needs", "needs_reason" => "human"]);
    let pay = b.task("Take a card", json!({"goal_id": g}));
    b.set(pay, fields!["waits_for" => json!([h]).to_string()]);
    let item = b.item(&format!("H{h}"));
    assert_eq!((&item["holds"], &item["steps"], &item["background"]), (&json!(1), &json!(["Sign up.", "Turn on test mode."]), &json!("Only you can sign.")));

    let design = b.task("Design the page", json!({}));
    b.set(design, fields!["kind" => "design", "status" => "needs", "needs_reason" => "approval", "question" => "Approve the design?",
        "design_approval" => json!({"state": "waiting", "round": 1}).to_string()]);
    let r = format!("T{design}");
    assert_eq!((&b.item(&r)["changes"], &b.item(&r)["holds"]), (&Value::Null, &json!(0)));
    let link = "https://example.com/d";
    b.app.db.insert("attachments", fields!["task_id" => design, "kind" => "design", "title" => "Page", "url" => link, "summary" => "A page of its own.", "at" => now_iso()]).unwrap();
    assert_eq!(b.item(&r)["changes"], "A page of its own.");
    b.set(design, fields!["design_approval" => json!({"state": "waiting", "round": 1, "body": {"summary": "The balance moves up."}}).to_string()]);
    assert_eq!(b.item(&r)["changes"], "The balance moves up.");

    let failed = b.task("Send the card", json!({}));
    b.set(failed, fields!["status" => "done", "failed" => 1, "finished_at" => now_iso()]);
    b.set(b.task("Say it was sent", json!({})), fields!["waits_for" => json!([failed]).to_string()]);
    let item = b.item(&format!("T{failed}"));
    assert_eq!((&item["holds"], &item["waiting"]), (&json!(1), &json!(["Say it was sent"])));
}

#[test]
fn work_is_added_started_and_stopped() {
    let b = new_board();
    let bug = b.did("/backlog", json!({"title": "Fix the footer links", "kind": "bug", "project": "webapp"}))["ref"].clone();
    let new = json!({"title": "Fix the footer links", "project": "webapp", "status": "planned"});
    let (status, no) = b.act("/tasks", new.clone()).unwrap_err();
    assert_eq!((status, &no["code"], &no["matches"]), (409, &json!("backlog_match"), &json!([{"ref": bug, "title": "Fix the footer links"}])));
    let mut anyway = new;
    anyway["not_backlog"] = json!(true);
    let t = b.did("/tasks", anyway)["ref"].as_str().unwrap().to_string();
    assert_eq!(b.did(&format!("/tasks/{}/start", &t[1..]), json!({"mode": "new"}))["limit_hint"], Value::Null);
    b.sessions(&["s1"]);
    let busy = b.task("Add a banner", json!({}));
    b.report("s1", "tb.take", json!({"task": format!("T{busy}")}));
    assert_eq!(b.did("/tasks/stop", json!({"refs": [format!("T{busy}")]}))["tasks"], json!([format!("T{busy}")]));
    let made = b.did(&format!("/backlog/{}/promote", &bug.as_str().unwrap()[1..]), json!({"where": "board"}));
    assert_eq!((&made["status"], made["ref"].as_str().unwrap().starts_with('T')), (&json!("queued"), true));
    assert_eq!(b.act("/tasks", json!({"title": "x".repeat(301), "project": "webapp", "status": "planned"})).unwrap_err().0, 400);

    let g = b.goal("Gift cards");
    b.task("Add a page", json!({"goal_id": g, "status": "planned"}));
    assert_eq!(b.did(&format!("/goals/{g}/run"), json!({}))["limit_hint"], Value::Null);
    let stopped = b.did("/tasks/stop", json!({"refs": [format!("G{g}")]}));
    assert_eq!(stopped["paused"], json!([format!("G{g}")]));
    b.did(&format!("/goals/{g}"), json!({"paused": false}));
    let closed = b.task("Add a form", json!({"goal_id": g}));
    b.sessions(&["s1", "s2"]);
    b.report("s2", "tb.take", json!({"task": format!("T{closed}")}));
    b.set(closed, fields!["status" => "needs", "needs_reason" => "lost", "lost" => 1]);
    board::log_event(&b.app, closed, board::MIDNA, "status", "Terminal ended (logout)").unwrap();
    assert_eq!(b.did(&format!("/goals/{g}/restart"), json!({}))["restarted_now"], 1);
}

#[test]
fn a_stage_that_waits_goes_on_when_told() {
    let b = new_board();
    let g = b.goal("Gift cards");
    let first = b.task("Add a page", json!({"goal_id": g, "wave": 1}));
    b.task("Add the balance", json!({"goal_id": g, "wave": 2}));
    b.set(first, fields!["status" => "done", "finished_at" => now_iso()]);
    b.app.db.x("UPDATE goals SET ran_at = ? WHERE id = ?", p![now_iso(), g]).unwrap();
    b.app.db.x("INSERT OR REPLACE INTO goal_waves(goal_id, wave, stop_after) VALUES(?, 1, 1)", p![g]).unwrap();
    let item = b.item(&format!("G{g}"));
    assert_eq!((&item["kind"], &item["wave"]), (&json!("stage"), &json!(1)));
    assert_eq!((&item["finished"], &item["next"], &item["holds"]), (&json!(["Add a page"]), &json!(["Add the balance"]), &json!(1)));
    b.did(&format!("/goals/{g}/waves/1/continue"), json!({"for": item["key"]}));
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM goal_waves WHERE goal_id = ? AND released_at IS NOT NULL", p![g]).unwrap(), 1);
    assert_eq!(b.act(&format!("/goals/{g}/waves/1/continue"), json!({"for": item["key"]})).unwrap_err().1["code"], "already_handled");
}

#[test]
fn a_task_that_lost_its_terminal_is_resumed() {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Add a page", json!({}));
    b.report("s1", "tb.take", json!({"task": format!("T{t}")}));
    b.set(t, fields!["status" => "needs", "needs_reason" => "lost", "lost" => 1]);
    let item = b.item(&format!("T{t}"));
    assert_eq!((&item["kind"], &item["can"][0]), (&json!("lost"), &json!("resume")));
    b.did(&format!("/tasks/{t}/resume"), json!({"mode": "fresh"}));
    assert_ne!(b.text(t, "status"), "needs");
}

/// Quitting Claude by hand is quiet: nothing asks for the owner, and the task's own page brings it back.
#[test]
fn a_task_whose_terminal_was_closed_by_hand_is_resumed_from_its_page() {
    for in_goal in [false, true] {
        let b = new_board();
        let t = b.task("Add a page", if in_goal { json!({"goal_id": b.goal("Gift cards")}) } else { json!({}) });
        b.sessions(&["s1"]);
        b.report("s1", "tb.take", json!({"task": format!("T{t}")}));
        board::session_gone(&b.app, "s1", "prompt_input_exit").unwrap();
        assert_eq!(b.get("/phone/needs")["items"], json!([]), "in a goal: {in_goal}");
        let page = b.get(&format!("/phone/tasks/T{t}"));
        assert_eq!((&page["status"], &page["lost"], &page["needs_key"]), (&json!("needs"), &json!(true), &Value::Null));
        assert_eq!((&page["can"], &page["face_id"]), (&json!(["resume"]), &json!(["resume"])), "in a goal: {in_goal}");
        b.did(&format!("/tasks/{t}/resume"), json!({"mode": "reopen"}));
        let page = b.get(&format!("/phone/tasks/T{t}"));
        assert_eq!((&page["lost"], &page["starting"]), (&json!(false), &json!(true)));
        assert!(!page["can"].as_array().unwrap().contains(&json!("resume")), "{page}");
    }
}

/// A task whose agent is working on terminal `s1`, in goal `g`, stopped from the phone.
fn stopped_in(b: &Board, g: i64) -> i64 {
    let t = b.task("Add a page", json!({"goal_id": g}));
    b.app.db.x("UPDATE goals SET ran_at = ? WHERE id = ?", p![now_iso(), g]).unwrap();
    b.sessions(&["s1"]);
    b.report("s1", "tb.take", json!({"task": format!("T{t}")}));
    b.did("/tasks/stop", json!({"refs": [format!("T{t}")]}));
    board::detach_closed(&b.app, &board::get_task(&b.app, t).unwrap()).unwrap();
    t
}

#[test]
fn a_stopped_task_stays_stopped_until_it_is_resumed() {
    let b = new_board();
    let g = b.goal("Gift cards");
    let t = stopped_in(&b, g);
    let page = b.get(&format!("/phone/tasks/T{t}"));
    assert_eq!((&page["status"], &page["stopped"]), (&json!("queued"), &json!(true)));
    for can in ["start", "resume"] {
        assert!(page["can"].as_array().unwrap().contains(&json!(can)), "{can}: {page}");
    }
    assert!(runner::start_queued(&b.app).unwrap().is_empty(), "its running goal leaves it stopped");
    b.did(&format!("/tasks/{t}/resume"), json!({"mode": "reopen"}));
    let page = b.get(&format!("/phone/tasks/T{t}"));
    assert_eq!((&page["stopped"], &page["starting"]), (&json!(false), &json!(true)));
}

#[test]
fn a_goal_that_carries_on_starts_its_stopped_tasks() {
    let b = new_board();
    let g = b.goal("Gift cards");
    let t = stopped_in(&b, g);
    b.did(&format!("/goals/{g}"), json!({"paused": true}));
    assert!(runner::start_queued(&b.app).unwrap().is_empty());
    b.did(&format!("/goals/{g}"), json!({"paused": false}));
    assert_eq!(runner::start_queued(&b.app).unwrap(), vec![t]);
}

#[test]
fn starting_one_task_leaves_its_goal_paused() {
    let b = new_board();
    let g = b.goal("Gift cards");
    let t = stopped_in(&b, g);
    b.did(&format!("/goals/{g}"), json!({"paused": true}));
    b.did(&format!("/tasks/{t}/start"), json!({"mode": "new"}));
    assert_eq!(b.get(&format!("/phone/tasks/T{t}"))["starting"], true);
    assert_eq!(b.get(&format!("/phone/goals/G{g}"))["paused"], true);
}

#[test]
fn a_question_the_board_answered_is_pulled_back() {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Add a page", json!({}));
    b.report("s1", "tb.take", json!({"task": format!("T{t}")}));
    handled::record(&b.app, t, "recheck", "Answered: Cart", json!({"item": "question", "was": "Which page?", "answer": "Cart"})).unwrap();
    let id = b.app.db.val("SELECT MAX(id) FROM events", p![]).unwrap();
    assert!(b.did(&format!("/handled/{id}/pull-back"), json!({}))["said"].is_string());
    assert_eq!(b.item(&format!("T{t}"))["text"], "Which page?");
    assert_eq!(b.act(&format!("/handled/{id}/pull-back"), json!({})).unwrap_err().0, 409);
}

#[test]
fn ideas_and_backlog_items_are_worked_through() {
    let b = new_board();
    let idea = |title: &str| b.did("/ideas", json!({"title": title, "project": "webapp"}))["ref"].as_str().unwrap().to_string();
    let i = idea("Split a card");
    let report = json!({"summary": "It can be done.", "blocks": [{"type": "question", "id": "who-pays", "text": "Who pays the fee?"}]});
    b.app.db
        .insert("idea_rounds", fields!["idea_id" => 1, "report" => report.to_string(), "started_at" => now_iso(), "finished_at" => now_iso()])
        .unwrap();
    b.did(&format!("/ideas/{i}/answer"), json!({"round": 1, "question": "who-pays", "answer": "The buyer"}));
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM idea_notes WHERE question = 'who-pays' AND answer = 'The buyer'", p![]).unwrap(), 1);
    b.did(&format!("/ideas/{i}/dig"), json!({"focus": "Refunds", "web": false}));
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM idea_rounds WHERE focus = 'Refunds'", p![]).unwrap(), 1);
    b.plan_answer(json!([]));
    b.did(&format!("/ideas/{i}/plan"), json!({}));
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM goals WHERE name = 'Shipping emails'", p![]).unwrap(), 1);
    for (act, title) in [("shelve", "Dark mode"), ("drop", "Widgets")] {
        let i = idea(title);
        b.did(&format!("/ideas/{i}/{act}"), json!({}));
        let state = b.app.db.val("SELECT state FROM ideas WHERE title = ?", p![title]).unwrap();
        assert_eq!(state, if act == "shelve" { "shelved" } else { "dropped" });
    }

    let k = b.did("/backlog", json!({"title": "The cart forgets a code", "kind": "bug", "project": "webapp"}))["ref"].as_str().unwrap()[1..].to_string();
    b.did(&format!("/backlog/{k}/drop"), json!({"reason": "The cart is being replaced."}));
    assert_eq!(b.get("/phone/backlog?project=webapp")["items"], json!([]));
    b.did(&format!("/backlog/{k}/reopen"), json!({}));
    assert_eq!(b.get("/phone/backlog?project=webapp")["items"][0]["ref"], format!("B{k}"));
    assert_eq!(b.act(&format!("/backlog/{k}/reopen"), json!({})).unwrap_err().0, 409);
}

#[test]
fn an_ideas_research_is_stopped() {
    let b = new_board();
    let i = b.did("/ideas", json!({"title": "Gift wrap", "detail": "At the till.", "project": "webapp"}))["ref"].as_str().unwrap().to_string();
    let (stop, page) = (format!("/ideas/{i}/stop"), format!("/phone/ideas/{i}"));
    assert_eq!(b.act(&stop, json!({})).unwrap_err().0, 409, "nobody is researching it");
    let before = b.get(&page);
    // The test board finishes research as it starts, so this is one that's still going.
    let id: i64 = i[1..].parse().unwrap();
    let since = "2026-10-19T12:00:00Z";
    b.app.db.insert("idea_rounds", fields!["idea_id" => id, "started_at" => since]).unwrap();
    b.app.db.update("ideas", &json!(id), fields!["state" => "digging"]).unwrap();
    b.app.shared.lock().digging.insert(id);
    let during = b.get(&page);
    assert_eq!((&during["state"], &during["researching_since"]), (&json!("digging"), &json!(since)));
    assert_eq!(b.get("/phone/ideas?state=digging")["items"][0]["researching_since"], since);
    b.did(&stop, json!({}));
    let after = b.get(&page);
    assert_eq!((&after["state"], &after["error"]), (&json!("new"), &Value::Null), "it isn't said to have failed");
    assert_eq!((&after["title"], &after["detail"]), (&json!("Gift wrap"), &before["detail"]));
    assert_eq!(after["detail"], "At the till.");
    assert_eq!((&before["researching_since"], &after["researching_since"]), (&Value::Null, &Value::Null));
    assert_eq!(b.act(&stop, json!({})).unwrap_err().0, 409);
}

#[test]
fn a_release_is_cut_or_set_for_later_and_cancelled() {
    let b = new_board();
    b.mac("/projects/webapp", json!({"releases": "on"}));
    let g = b.goal("Gift cards");
    b.task("Add a page", json!({"goal_id": g}));
    b.did("/releases", json!({"name": "v2", "project": "webapp", "after": [format!("G{g}")]}));
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM releases WHERE cut_at IS NOT NULL", p![]).unwrap(), 0, "it waits for the goal");
    b.did("/releases/pending/cancel", json!({"project": "webapp"}));
    assert_eq!(b.act("/releases/pending/cancel", json!({"project": "webapp"})).unwrap_err().0, 404);

    let t = b.task("Fix the upload", json!({}));
    b.set(t, fields!["status" => "done", "finished_at" => now_iso()]);
    b.did("/releases", json!({"name": "v2", "project": "webapp", "notes": "Fixes the upload.", "now": true}));
    let ready = pending_cut::check(&b.app).unwrap();
    assert_eq!((ready.len(), ready[0].s("name"), ready[0].s("notes")), (1, Some("v2"), Some("Fixes the upload.")), "it waits for nothing");
}

#[test]
fn the_macs_settings_a_phone_changes_come_back() {
    let b = new_board();
    b.mac("/hours", json!({"on": true, "start": "00:00", "end": "00:01", "days": "mon"}));
    let hours = b.did("/hours", json!({"today_until": "23:59"}))["hours"].clone();
    assert_eq!(hours, b.get("/phone/mac")["hours"]);
    let alerts = b.did("/phone/alerts", json!({"finished": false}))["alerts"].clone();
    assert_eq!((&alerts["finished"], &alerts["question"]), (&json!(false), &json!(true)));
    let push = b.did("/phone/push", json!({"token": "0".repeat(64), "environment": "sandbox"}))["push"].clone();
    let me = b.get("/phone/me");
    assert_eq!((&me["alerts"], &me["push"]), (&alerts, &push));
    b.did("/phone/leave", json!({}));
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM phones", p![]).unwrap() + b.app.db.count("SELECT COUNT(*) FROM phone_requests", p![]).unwrap(), 0);
}

// ------------------------------------------------------------------ goals from words

#[test]
fn a_goal_in_words_is_planned_and_waits() {
    let b = new_board();
    b.plan_answer(json!([]));
    let id = b.did("/phone/goal-plans", json!({"words": "Email people when their order ships.", "project": "webapp", "run": false}))["plan"]["id"].clone();
    let plan = b.get(&format!("/phone/goal-plans/{id}"));
    let g = plan["goal"].as_str().unwrap();
    assert_eq!((&plan["state"], &b.get(&format!("/phone/goals/{}", &g[1..]))["name"]), (&json!("planned"), &json!("Shipping emails")));
    assert_eq!(b.get("/phone/goal-plans")["items"], json!([]), "it's a goal now");
    assert_eq!(b.get(&format!("/phone/tasks?goal={g}"))["items"][0]["status"], "planned", "nothing started");
    assert_eq!(b.act(&format!("/phone/goal-plans/{id}/drop"), json!({})).unwrap_err().0, 409);
}

#[test]
fn a_plan_that_fails_can_be_tried_again_or_dropped() {
    let b = new_board();
    let id = b.did("/phone/goal-plans", json!({"words": "Email people.", "project": "webapp", "run": true}))["plan"]["id"].clone();
    let failed = b.get(&format!("/phone/goal-plans/{id}"));
    assert_eq!((&failed["state"], failed["error"].is_string(), &failed["goal"]), (&json!("failed"), true, &Value::Null));
    let alerts = || b.get("/phone/needs")["items"].as_array().unwrap().iter().filter(|i| i["kind"] == "alert").map(|i| i["plan"].clone()).collect::<Vec<_>>();
    assert_eq!(alerts(), [id.clone()], "it says which plan");
    b.plan_answer(json!([]));
    let again = b.did(&format!("/phone/goal-plans/{id}/retry"), json!({"words": "Email people when an order ships.", "run": false}))["plan"].clone();
    assert_eq!((&again["id"], &again["words"], &again["run"]), (&id, &json!("Email people when an order ships."), &json!(false)));
    assert_eq!(b.get(&format!("/phone/goal-plans/{id}"))["state"], "planned");
    assert_eq!(alerts(), Vec::<Value>::new(), "it was planned, so there's nothing to look at");

    std::fs::remove_file(b.dir.path().join("answer.json")).unwrap();
    let id = b.did("/phone/goal-plans", json!({"words": "Print labels.", "project": "webapp", "run": false}))["plan"]["id"].clone();
    assert_eq!(b.get("/phone/goal-plans")["items"][0]["id"], id);
    assert_eq!(alerts(), [id.clone()]);
    b.did(&format!("/phone/goal-plans/{id}/drop"), json!({}));
    assert_eq!(b.get("/phone/goal-plans")["items"], json!([]));
    assert_eq!(alerts(), Vec::<Value>::new());
}

#[test]
fn a_planned_goal_is_dropped_and_brought_back() {
    let b = new_board();
    b.plan_answer(json!([]));
    let words = "Email people when their order ships.";
    let id = b.did("/phone/goal-plans", json!({"words": words, "project": "webapp", "run": false}))["plan"]["id"].clone();
    let g = b.get(&format!("/phone/goal-plans/{id}"))["goal"].as_str().unwrap()[1..].to_string();
    let (page, drop, restore) = (format!("/phone/goals/{g}"), format!("/phone/goals/{g}/drop"), format!("/phone/goals/{g}/restore"));
    let offers = || b.get(&page)["can"].as_array().unwrap().contains(&json!("drop"));
    let asked = || b.get("/phone/needs")["items"].as_array().unwrap().iter().any(|i| i["ref"] == format!("G{g}"));
    assert!(offers() && asked());
    assert_eq!(b.act(&restore, json!({})).unwrap_err().0, 409, "it wasn't dropped");

    let was = b.did(&drop, json!({}));
    assert_eq!((&was["words"], &was["project"]), (&json!(words), &json!("webapp")));
    assert!(!asked());
    assert_eq!(b.ask("GET", &format!("/tasks/api{page}"), b"").unwrap_err().0, 404);
    assert_eq!(b.act(&drop, json!({})).unwrap_err().0, 404);

    b.did(&restore, json!({}));
    assert!(offers() && asked());
    b.did(&format!("/goals/{g}/run"), json!({"at": "11:59pm"}));
    assert!(!offers(), "it's set to run later");
    assert_eq!(b.act(&drop, json!({})).unwrap_err().0, 409);
    b.did(&format!("/goals/{g}/run"), json!({"at": "off"}));
    b.did(&format!("/goals/{g}/run"), json!({"now": true}));
    assert!(!offers(), "work on it has begun");
    assert_eq!(b.act(&drop, json!({})).unwrap_err().0, 409);
}

#[test]
fn dropping_a_goal_opens_the_idea_it_came_from() {
    let b = new_board();
    b.plan_answer(json!([]));
    let i = b.did("/ideas", json!({"title": "Shipping emails", "detail": "With a link to track it.", "project": "webapp"}))["ref"].as_str().unwrap().to_string();
    b.did(&format!("/ideas/{i}/plan"), json!({}));
    let idea = || {
        let v = b.get(&format!("/phone/ideas/{i}"));
        (v["state"].clone(), v["goal"].clone())
    };
    let planned = idea();
    let g = planned.1.as_str().unwrap()[1..].to_string();
    let was = b.did(&format!("/phone/goals/{g}/drop"), json!({}));
    assert_eq!(was["words"], "Shipping emails\n\nWith a link to track it.");
    assert_eq!(idea(), (json!("new"), Value::Null));
    b.did(&format!("/phone/goals/{g}/restore"), json!({}));
    assert_eq!(idea(), planned);

    b.did(&format!("/phone/goals/{g}/drop"), json!({}));
    b.did(&format!("/ideas/{i}/plan"), json!({}));
    let next = idea();
    assert_ne!(next, planned);
    b.did(&format!("/phone/goals/{g}/restore"), json!({}));
    assert_eq!(idea(), next, "it has another goal by now");
}

#[test]
fn a_goal_whose_check_found_problems_is_planned_again() {
    let b = new_board();
    b.plan_answer(json!([{"kind": "owner_prereq", "short": "Nothing says who gets the email", "detail": "No task picks the people."}]));
    let i = b.did("/ideas", json!({"title": "Shipping emails", "detail": "With a link to track it.", "project": "webapp"}))["ref"].as_str().unwrap().to_string();
    b.did(&format!("/ideas/{i}/plan"), json!({}));
    let goal = || b.get(&format!("/phone/ideas/{i}"))["goal"].as_str().unwrap()[1..].to_string();
    let offers = |g: &str| b.get(&format!("/phone/goals/{g}"))["can"].as_array().unwrap().contains(&json!("replan"));
    let old = goal();
    assert!(!offers(&old), "nothing has checked it");
    plan_review::queue(&b.app, old.parse().unwrap(), "new plan", "test", None);
    assert!(offers(&old));

    b.plan_answer(json!([]));
    let asked = b.dir.path().join("asked.txt");
    std::fs::remove_file(&asked).unwrap();
    let plan = b.did(&format!("/phone/goals/{old}/replan"), json!({}))["plan"].clone();
    let told = std::fs::read_to_string(asked).unwrap();
    assert!(told.contains("- Send the email: ") && told.contains("- Nothing says who gets the email: No task picks the people."), "{told}");
    assert_eq!((&plan["words"], &plan["run"]), (&json!("Shipping emails\n\nWith a link to track it."), &json!(false)));
    assert_eq!(b.ask("GET", &format!("/tasks/api/phone/goals/{old}"), b"").unwrap_err().0, 404);
    let new = goal();
    assert_ne!(new, old);
    assert_eq!(b.get(&format!("/phone/goal-plans/{}", plan["id"]))["goal"], format!("G{new}"));
    assert!(!offers(&new), "its check found nothing");

    assert_eq!(b.act(&format!("/phone/goals/{new}/replan"), json!({})).unwrap_err().0, 409);
    assert_eq!(b.get(&format!("/phone/goals/{new}"))["ref"], format!("G{new}"), "it's still there");
    assert_eq!(b.act(&format!("/phone/goals/{old}/replan"), json!({})).unwrap_err().0, 404, "it was dropped");
}

#[test]
fn a_goal_to_run_once_planned_runs_only_after_a_clean_check() {
    for (findings, runs) in [(json!([]), true), (json!([{"kind": "owner_prereq", "short": "Nothing says who gets the email", "detail": "No task picks the people."}]), false)] {
        let b = new_board();
        b.plan_answer(findings);
        let id = b.did("/phone/goal-plans", json!({"words": "Email people.", "project": "webapp", "run": true}))["plan"]["id"].clone();
        let g = b.get(&format!("/phone/goal-plans/{id}"))["goal"].as_str().unwrap()[1..].parse::<i64>().unwrap();
        let plan = b.get(&format!("/phone/goal-plans/{id}"));
        let ran = board::find_goal(&b.app, Some(g)).unwrap().unwrap().s("ran_at").is_some();
        assert_eq!((ran, plan["run_dropped"].is_null()), (runs, runs), "{plan}");
        if !runs {
            assert!(plan["run_dropped"].as_str().unwrap().contains("Nothing says who gets the email"));
            assert_eq!(b.get("/phone/tasks?state=planned")["items"].as_array().unwrap().len(), 1);
            let item = b.item(&format!("G{g}"));
            assert!(item["can"].as_array().unwrap().contains(&json!("run")), "{item}");
        }
    }
}

// ------------------------------------------------------------------ files, and words planned into a task

fn one_task() -> Value {
    json!({"title": "Email a tracking link", "detail": "Send it from the shipping job.", "done_when": "An order that ships sends one email.", "minutes": 45})
}

#[test]
fn files_go_with_new_work_or_there_is_none() {
    let b = new_board();
    for (path, body) in [
        ("/tasks", json!({"title": "Match the mockup", "project": "webapp", "status": "planned"})),
        ("/ideas", json!({"title": "A new front", "project": "webapp"})),
        ("/backlog", json!({"title": "The logo is blurry", "kind": "bug", "project": "webapp"})),
    ] {
        let with = |files: Value| {
            let mut body = body.clone();
            body["files"] = files;
            body
        };
        let count = || b.app.db.count(&format!("SELECT COUNT(*) FROM {}", if path == "/backlog" { "issues" } else { &path[1..] }), p![]).unwrap();
        let (one, two) = (b.file("Mockup.jpg"), b.file("Notes.pdf"));
        assert_eq!(code(b.act(path, with(json!([one, 999])))), (409, "conflict".into()), "{path}");
        assert_eq!(b.act(path, with(json!(["x"]))).unwrap_err().0, 400, "{path}");
        assert_eq!(count(), 0, "{path}: nothing was made");
        let r = b.did(path, with(json!([one, two])))["ref"].as_str().unwrap().to_string();
        assert_eq!(b.attached(&r), ["Notes.pdf", "Mockup.jpg"], "{path}");
        assert_eq!(b.act(path, with(json!([one]))).unwrap_err().0, 409, "{path}: it's taken");
        assert_eq!(b.act(&format!("/phone/files/{one}/drop"), json!({})).unwrap_err().0, 409, "{path}");
        assert_eq!(count(), 1, "{path}");
    }
    let many: Vec<i64> = (0..11).map(|i| b.file(&format!("{i}.jpg"))).collect();
    let idea = |files: &[i64]| b.act("/ideas", json!({"title": "Pictures", "project": "webapp", "files": files}));
    assert_eq!(idea(&many).unwrap_err().0, 400);
    b.did(&format!("/phone/files/{}/drop", many[0]), json!({}));
    assert_eq!(idea(&many[..1]).unwrap_err().0, 409, "it was dropped");
    idea(&many[1..]).unwrap();

    // Whoever works on a backlog item gets its files.
    let item = b.get("/phone/backlog?project=webapp")["items"][0]["ref"].as_str().unwrap()[1..].to_string();
    let t = b.did(&format!("/backlog/{item}/promote"), json!({"where": "board"}))["ref"].as_str().unwrap()[1..].parse().unwrap();
    let told = handoff::build(&b.app, t).unwrap();
    assert!(told.contains("Mockup.jpg") && told.contains("phone-files"), "{told}");
}

#[test]
fn files_no_item_has_go_in_time() {
    let b = new_board();
    let (left, kept) = (b.file("Left.jpg"), b.file("Kept.jpg"));
    let t = b.did("/tasks", json!({"title": "Match the mockup", "project": "webapp", "status": "planned", "files": [kept]}))["ref"].as_str().unwrap().to_string();
    let there = |id: i64| b.app.cfg.data.join("phone-files").join(id.to_string()).exists();
    phone_files::sweep(&b.app, now_ts() + 1800.0).unwrap();
    assert!(there(left) && there(kept));
    phone_files::sweep(&b.app, now_ts() + 3700.0).unwrap();
    assert!(!there(left) && there(kept));
    b.did(&format!("/phone/tasks/{}/drop", &t[1..]), json!({}));
    phone_files::sweep(&b.app, now_ts() + 48.0 * 3600.0).unwrap();
    assert!(!there(kept), "its task is gone");
}

#[test]
fn words_are_planned_into_one_task_that_waits_for_the_owner() {
    let b = new_board();
    b.answers(one_task());
    let plan = b.planned(json!({"as": "task", "files": [b.file("Mockup.jpg")]}));
    assert_eq!((&plan["state"], &plan["as"], &plan["goal"], &plan["attachments"]), (&json!("planned"), &json!("task"), &Value::Null, &json!(1)));
    let asked = std::fs::read_to_string(b.dir.path().join("asked.txt")).unwrap();
    assert!(asked.contains("one task") && asked.contains("Mockup.jpg"), "{asked}");

    let r = plan["task"].as_str().unwrap();
    let listed = || b.get("/phone/goal-plans")["items"].clone();
    assert_eq!((&listed()[0]["id"], &listed()[0]["row"]["ref"], &listed()[0]["row"]["title"]), (&plan["id"], &json!(r), &json!("Email a tracking link")));
    let target = format!("/phone/tasks/{}", &r[1..]);
    let t = b.get(&target);
    let whole = fixture("reads.json");
    same_shape(&target, &t, &whole.iter().filter(|e| e["route"] == "/phone/tasks/:id" && e["status"] == 200).map(|e| &e["answer"]).collect::<Vec<_>>());
    assert_eq!((&t["status"], &t["title"], &t["goal"]), (&json!("planned"), &json!("Email a tracking link"), &Value::Null));
    assert_eq!((&t["detail"], &t["done_when"], &t["est_min"]), (&json!("Send it from the shipping job."), &json!("An order that ships sends one email."), &json!(45)));
    assert_eq!((&t["plan"]["id"], &t["plan"]["words"]), (&plan["id"], &plan["words"]));
    assert_eq!(b.attached(r), ["Mockup.jpg"]);
    let can = t["can"].as_array().unwrap();
    assert!(["start", "edit", "drop"].iter().all(|c| can.contains(&json!(c))), "{can:?}");
    let told = handoff::build(&b.app, r[1..].parse().unwrap()).unwrap();
    assert!(told.contains("Done when: An order that ships sends one email.") && told.contains("Mockup.jpg"), "{told}");
    assert_eq!(b.act(&format!("/phone/goal-plans/{}/drop", plan["id"]), json!({})).unwrap_err().0, 409);
    board::update_task(&b.app, r[1..].parse().unwrap(), fields!["status" => "done"]).unwrap();
    assert_eq!(listed(), json!([]), "it's done with");

    b.answers(json!({"title": "Email a link", "detail": "", "done_when": "", "minutes": 45}));
    assert_eq!(b.planned(json!({"as": "task"}))["state"], "failed", "it doesn't say when it's done");
}

#[test]
fn claude_picks_a_task_or_a_goal() {
    let b = new_board();
    b.answers(json!({"as": "task", "task": one_task()}));
    let plan = b.planned(json!({"as": "auto"}));
    assert_eq!((&plan["as"], plan["task"].is_string(), &plan["goal"]), (&json!("auto"), true, &Value::Null));
    b.answers(json!({"as": "goal", "goal": {"name": "Shipping emails", "tldr": "People hear.", "outcome": "An email goes out.",
        "tasks": [{"title": "Send the email", "detail": "", "after": [], "stack_on": 0, "stack_merge": "tail"}]}}));
    let plan = b.planned(json!({"as": "auto", "files": [b.file("Mockup.jpg")]}));
    assert_eq!((&plan["as"], &plan["task"]), (&json!("auto"), &Value::Null));
    assert_eq!(b.attached(plan["goal"].as_str().unwrap()), ["Mockup.jpg"]);
    assert_eq!(b.act("/phone/goal-plans", json!({"words": "Email", "project": "webapp", "run": false, "as": "both"})).unwrap_err().0, 400);
}

#[test]
fn a_task_to_run_once_planned_starts() {
    let b = new_board();
    b.answers(one_task());
    let plan = b.planned(json!({"as": "task", "run": true}));
    assert_eq!((&plan["state"], &plan["run_dropped"]), (&json!("planned"), &Value::Null));
    assert_ne!(b.get(&format!("/phone/tasks/{}", &plan["task"].as_str().unwrap()[1..]))["status"], "planned");
}

#[test]
fn words_planned_both_ways_keep_both_until_one_is_run() {
    for task_first in [true, false] {
        let b = new_board();
        let answer = |as_task: bool| if as_task { b.answers(one_task()) } else { b.plan_answer(json!([])) };
        let kind = |as_task: bool| if as_task { "task" } else { "goal" };
        answer(task_first);
        let first = b.planned(json!({"as": kind(task_first), "files": [b.file("Mockup.jpg")]}));
        let again = format!("/phone/goal-plans/{}/plan-as", first["id"]);
        assert_eq!(b.act(&again, json!({"as": kind(task_first)})).unwrap_err().0, 409, "it's one already");
        answer(!task_first);
        let id = b.did(&again, json!({"as": kind(!task_first)}))["plan"]["id"].clone();
        let second = b.get(&format!("/phone/goal-plans/{id}"));
        let first = b.get(&format!("/phone/goal-plans/{}", first["id"]));
        assert_eq!((&second["other"]["id"], &first["other"]["id"]), (&first["id"], &id));
        assert_eq!((&second["words"], &second["attachments"]), (&first["words"], &json!(1)));
        assert_eq!(b.act(&again, json!({"as": kind(!task_first)})).unwrap_err().0, 409, "it's planned both ways");

        let (t, g) = if task_first { (&first["task"], &second["goal"]) } else { (&second["task"], &first["goal"]) };
        let (t, g) = (&t.as_str().unwrap()[1..], &g.as_str().unwrap()[1..]);
        let there = |path: String| b.ask("GET", &format!("/tasks/api{path}"), b"").is_ok();
        let (task, goal) = (|| there(format!("/phone/tasks/{t}")), || there(format!("/phone/goals/{g}")));
        assert!(task() && goal());
        assert_eq!(b.get(&format!("/phone/goals/{g}"))["plan"]["other"]["ref"], format!("T{t}"));
        if task_first {
            b.did(&format!("/tasks/{t}/start"), json!({"mode": "new"}));
        } else {
            b.did(&format!("/goals/{g}/run"), json!({"now": true}));
        }
        assert_eq!((task(), goal()), (task_first, !task_first), "the other went");
    }
}

#[test]
fn a_planned_task_is_changed_until_work_begins() {
    let b = new_board();
    b.answers(one_task());
    let r = b.planned(json!({"as": "task", "files": [b.file("Mockup.jpg")]}))["task"].as_str().unwrap()[1..].to_string();
    let (page, edit) = (format!("/phone/tasks/{r}"), format!("/phone/tasks/{r}/edit"));
    b.did(&edit, json!({"done_when": "One email per order."}));
    let t = b.get(&page);
    assert_eq!((&t["title"], &t["detail"], &t["done_when"]), (&json!("Email a tracking link"), &json!("Send it from the shipping job."), &json!("One email per order.")));
    let old = b.get(&format!("/phone/attachments?of=T{r}"))["items"][0]["id"].clone();
    b.did(&edit, json!({"title": "Email a link", "detail": "From the job.", "files": [b.file("Better.jpg")], "remove": [old]}));
    let t = b.get(&page);
    assert_eq!((&t["title"], &t["detail"], &t["done_when"]), (&json!("Email a link"), &json!("From the job."), &json!("One email per order.")));
    assert_eq!(b.attached(&format!("T{r}")), ["Better.jpg"]);

    assert_eq!(b.act(&edit, json!({"title": "Not this", "files": [999]})).unwrap_err().0, 409);
    assert_eq!(b.act(&edit, json!({"title": "Not this", "project": "nowhere"})).unwrap_err().0 / 100, 4);
    assert_eq!(b.act(&edit, json!({"title": " "})).unwrap_err().0, 400);
    assert_eq!(b.act(&edit, json!({"done_when": "x".repeat(4_001)})).unwrap_err().0, 400);
    assert_eq!(b.get(&page)["title"], "Email a link", "all of it or none");

    b.did(&format!("/tasks/{r}/start"), json!({"mode": "new"}));
    assert_eq!(b.act(&edit, json!({"title": "Too late"})).unwrap_err().0, 409);
    assert_eq!(b.act(&format!("/phone/tasks/{r}/drop"), json!({})).unwrap_err().0, 409);

    let g = b.goal("Gift cards");
    let (inside, mine) = (b.task("Add a page", json!({"goal_id": g, "status": "planned"})), b.task("Order a reader", json!({"kind": "human", "status": "planned"})));
    b.did(&format!("/phone/tasks/{inside}/edit"), json!({"title": "Add the page"}));
    assert_eq!(b.act(&format!("/phone/tasks/{inside}/drop"), json!({})).unwrap_err().0, 409, "it's part of a goal");
    assert_eq!(b.act(&format!("/phone/tasks/{mine}/edit"), json!({"title": "Buy it"})).unwrap_err().0, 409);
    let alone = b.task("Add a footer", json!({"status": "planned"}));
    b.did(&format!("/phone/tasks/{alone}/drop"), json!({}));
    assert_eq!(b.act(&format!("/phone/tasks/{alone}/drop"), json!({})).unwrap_err().0, 404);
}

#[test]
fn changed_words_are_planned_again_with_the_files_sent_before() {
    let b = new_board();
    b.answers(one_task());
    let first = b.planned(json!({"as": "task", "files": [b.file("Mockup.jpg")]}));
    let old = b.get(&format!("/phone/attachments?of=plan:{}", first["id"]))["items"][0].clone();
    assert_eq!(old["ref"], Value::Null);
    b.did(&format!("/phone/tasks/{}/drop", &first["task"].as_str().unwrap()[1..]), json!({}));
    let next = b.planned(json!({"as": "task", "words": "Text people when their order ships.", "copy": [old["id"]], "files": [b.file("Text.jpg")]}));
    assert_eq!(b.attached(next["task"].as_str().unwrap()), ["Text.jpg", "Mockup.jpg"]);
}

// ------------------------------------------------------------------ files with a reply to a Needs you item

/// The attachment ids in an answer's `files`, or a held answer's.
fn ids(v: &Value) -> Vec<i64> {
    v["files"].as_array().unwrap_or_else(|| panic!("no files in {v}")).iter().map(|f| f["id"].as_i64().unwrap()).collect()
}

fn names(v: &Value) -> Vec<&str> {
    v["files"].as_array().unwrap().iter().map(|f| f["name"].as_str().unwrap()).collect()
}

/// A board with a question on task 1 that `POST` to the path answers, and the item's key.
fn asked() -> (Board, String, Value) {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Add a page", json!({}));
    b.asks(t, "s1", json!({"text": "Which page?"}));
    let key = b.key(&format!("T{t}"));
    (b, format!("/tasks/{t}/answer"), key)
}

#[test]
fn an_answer_takes_its_files_or_doesnt_go() {
    let (b, path, key) = asked();
    let with = |files: Value| json!({"for": key, "text": "Like this", "when": "now", "files": files});
    let (one, two) = (b.file("Mockup.jpg"), b.file("Notes.pdf"));
    assert_eq!(code(b.act(&path, with(json!([one, 999])))), (409, "conflict".into()));
    assert_eq!(b.act(&path, with(json!(["x"]))).unwrap_err().0, 400);
    let many: Vec<i64> = (0..11).map(|i| b.file(&format!("{i}.jpg"))).collect();
    assert_eq!(b.act(&path, with(json!(many))).unwrap_err().0, 400);
    assert_eq!(b.act(&path, json!({"for": key, "text": "Like this", "when": "now", "keep": [1]})).unwrap_err().0, 400, "no reply brought it");
    assert_eq!((b.text(1, "status"), b.told(1), b.attached("T1")), ("needs".into(), vec![], vec![]), "nothing changed");
    // The main API has no phone, so it has no files to send.
    let main = api::dispatch(&b.app, "POST", "/tasks/1/answer", &Query::new(), &json!({"text": "Like this", "files": [one]}));
    assert_eq!(main.unwrap_err().status, 409);

    let v = b.did(&path, with(json!([one, two])));
    assert_eq!(names(&v), ["Mockup.jpg", "Notes.pdf"]);
    assert_eq!(b.attached("T1"), ["Notes.pdf", "Mockup.jpg"]);
    let told = b.told(1);
    assert_eq!(told.len(), 1, "{told:?}");
    assert!(told[0].starts_with("[task-board:T1] ") && told[0].contains("answer: Like this\n"), "{told:?}");
    for f in [one, two] {
        assert!(told[0].contains(&format!("\n- {}", b.path(f).display())), "{told:?}");
        assert!(handoff::build(&b.app, 1).unwrap().contains(&b.path(f).display().to_string()));
    }
}

#[test]
fn an_answer_that_waits_keeps_its_files_when_its_sent_now() {
    // An older phone doesn't say what to keep: the same words have it all.
    for says in [true, false] {
        let (b, path, key) = asked();
        b.outside_hours();
        let (one, two) = (b.file("Mockup.jpg"), b.file("Notes.pdf"));
        let v = b.did(&path, json!({"for": key, "text": "Like this", "when": "morning", "files": [one, two]}));
        let held = b.get("/phone/needs/held")["items"][0]["held"].clone();
        assert_eq!((&held["said"], &held["files"]), (&json!("Like this"), &v["files"]), "the words alone, and the files by name");
        assert!(b.told(1)[0].contains(&b.path(two).display().to_string()));

        let mut now = json!({"for": key, "text": "Like this", "when": "now"});
        if says {
            now["keep"] = json!(ids(&v));
        }
        assert_eq!(b.did(&path, now)["files"], v["files"]);
        assert_eq!(b.attached("T1").len(), 2);
        let told = b.told(1);
        assert_eq!(told.len(), 1, "{told:?}");
        assert!(told[0].contains("Mockup.jpg") && told[0].contains("Notes.pdf"), "{told:?}");
    }
}

#[test]
fn a_changed_answer_has_only_the_files_it_names() {
    let (b, path, key) = asked();
    b.outside_hours();
    let mark = || held::mark(&b.app).unwrap();
    let say = |text: &str, more: Value| {
        let mut body = json!({"for": key, "text": text, "when": "morning"});
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        b.did(&path, body)
    };
    let nine: Vec<i64> = (0..9).map(|i| b.file(&format!("{i}.jpg"))).collect();
    let first = ids(&say("Like this", json!({"files": nine})));
    let before = mark();
    // Ten fit: the ones it keeps count once, and the rest of the first answer's make room.
    let second = say("Like that", json!({"keep": first, "files": [b.file("Notes.pdf")]}));
    assert_eq!((ids(&second).len(), b.attached("T1").len()), (10, 10));
    assert_ne!(mark(), before);
    let over = json!({"for": key, "text": "Like that", "when": "morning", "keep": ids(&second), "files": [b.file("More.pdf")]});
    assert_eq!(b.act(&path, over).unwrap_err().0, 400);
    let third = say("Only this", json!({"keep": [first[0]]}));
    assert_eq!((names(&third), b.attached("T1")), (vec!["0.jpg"], vec!["0.jpg".to_string()]));

    // Taken back, then sent with one it had, one an earlier one had, and a new one.
    b.did("/tasks/1/take-back", json!({"for": key}));
    assert_eq!(b.attached("T1"), Vec::<String>::new());
    let last = say("At last", json!({"keep": [first[0], first[3]], "files": [b.file("New.pdf")]}));
    assert_eq!(names(&last), ["0.jpg", "3.jpg", "New.pdf"]);
    assert_eq!(b.get("/phone/needs/held")["items"][0]["held"]["files"], last["files"]);
    let told = b.told(1);
    assert!(told.len() == 1 && told[0].contains("3.jpg") && !told[0].contains("1.jpg"), "{told:?}");
    assert_eq!(names(&say("No files", json!({}))), Vec::<&str>::new(), "other words, and nothing named");
    assert_eq!(b.attached("T1"), Vec::<String>::new());
}

#[test]
fn a_file_the_mac_cleared_up_cant_be_kept() {
    let (b, path, key) = asked();
    b.outside_hours();
    let one = b.file("Mockup.jpg");
    let kept = ids(&b.did(&path, json!({"for": key, "text": "Like this", "when": "morning", "files": [one]})));
    b.did("/tasks/1/take-back", json!({"for": key}));
    phone_files::sweep(&b.app, now_ts() + 48.0 * 3600.0).unwrap();
    let again = b.act(&path, json!({"for": key, "text": "Like this", "when": "now", "keep": kept}));
    assert_eq!(code(again), (409, "conflict".into()));
    assert!(b.told(1).is_empty());

    // Another task's files aren't this one's to keep.
    b.sessions(&["s1", "s2"]);
    let t = b.task("Add the balance", json!({}));
    b.asks(t, "s2", json!({"text": "Which colour?"}));
    let theirs = ids(&b.did(&format!("/tasks/{t}/answer"), json!({"for": b.key(&format!("T{t}")), "text": "Blue", "when": "now", "files": [b.file("Blue.jpg")]})));
    assert_eq!(b.act(&path, json!({"for": key, "text": "Like this", "when": "now", "keep": theirs})).unwrap_err().0, 400);
}

/// A board with a picker on task 1, and Midna's `replies` to pressing it.
fn picker(replies: Vec<Value>) -> (Board, crate::ask_options::FakeMidna, Value) {
    let m = crate::ask_options::fake_midna(replies);
    let b = new_board_with(|c| c.midna_socket = m.sock.clone());
    b.sessions(&["s1"]);
    b.task("Add a page", json!({}));
    b.report("s1", "tb.take", json!({"task": "T1"}));
    let question = json!({"question": "Pick a fruit", "header": "Fruit", "multiSelect": false, "options": [{"label": "Apple", "description": ""}, {"label": "Pear", "description": ""}]});
    b.report("s1", "hook.ask", json!({"tool_input": {"questions": [question]}}));
    let key = b.key("T1");
    (b, m, key)
}

fn other_question() -> Value {
    json!({"code": 4, "message": "the picker shows another question"})
}

fn pressed() -> Value {
    json!({"ok": true, "answers": []})
}

#[test]
fn a_pickers_files_follow_once_its_pressed() {
    let (b, m, key) = picker(vec![other_question(), pressed()]);
    let one = b.file("Mockup.jpg");
    let pick = |files: Value| b.act("/tasks/1/pick", json!({"for": key, "answers": [[1]], "files": files}));
    assert_eq!(pick(json!([one, 999])).unwrap_err().0, 409);
    assert!(m.got.lock().unwrap().is_empty(), "a file that's gone is found before the picker is pressed");
    assert_eq!(pick(json!([one])).unwrap_err().0, 409, "Midna can't press it");
    assert_eq!((b.told(1), b.attached("T1")), (vec![], vec![]));

    let v = pick(json!([one])).unwrap();
    assert_eq!((&v["held_until"], names(&v), b.attached("T1").len()), (&Value::Null, vec!["Mockup.jpg"], 1));
    let told = b.told(1);
    assert!(told.len() == 1 && told[0].contains("answer came with files") && told[0].contains(&b.path(one).display().to_string()), "{told:?}");
}

#[test]
fn a_held_picks_files_go_when_its_given_up() {
    let (b, m, key) = picker(vec![other_question(), pressed()]);
    b.outside_hours();
    let pick = |more: Value| {
        let mut body = json!({"for": key, "answers": [[1]], "when": "morning"});
        body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        b.did("/tasks/1/pick", body)
    };
    let due = || {
        b.app.db.x("UPDATE jobs SET target = json_set(target, '$.not_before', '2020-01-06T09:00') WHERE kind = 'pick'", p![]).unwrap();
        held::send_due(&b.app).unwrap();
    };
    let first = pick(json!({"files": [b.file("Mockup.jpg")]}));
    assert_eq!(b.get("/phone/needs/held")["items"][0]["held"]["files"], first["files"]);
    assert_eq!((b.told(1).len(), b.attached("T1").len()), (0, 1), "nothing is said until it's pressed");
    due();
    assert_eq!((b.told(1).len(), b.attached("T1").len()), (0, 0), "Midna couldn't press it");

    assert_eq!(pick(json!({"keep": ids(&first)}))["files"], first["files"]);
    due();
    assert_eq!((m.got.lock().unwrap().len(), b.told(1).len(), b.attached("T1").len()), (2, 1, 1));
    assert!(b.told(1)[0].contains("Mockup.jpg"));

    let (b, _m, key) = picker(vec![]);
    b.outside_hours();
    b.did("/tasks/1/pick", json!({"for": key, "answers": [[1]], "when": "morning", "files": [b.file("Mockup.jpg")]}));
    b.report("s1", "hook.ask_done", json!({}));
    held::send_due(&b.app).unwrap();
    assert_eq!((b.told(1).len(), b.attached("T1").len()), (0, 0), "it was answered in the terminal");
}

#[test]
fn a_designs_changes_and_a_todos_reply_take_files() {
    let b = new_board();
    b.sessions(&["s1"]);
    let t = b.task("Design the page", json!({}));
    b.report("s1", "tb.take", json!({"task": format!("T{t}")}));
    b.set(t, fields!["kind" => "design", "status" => "needs", "needs_reason" => "approval", "question" => "Approve the design?",
        "design_approval" => json!({"state": "waiting", "round": 1}).to_string()]);
    let key = b.key(&format!("T{t}"));
    let changes = |files: Value| b.act(&format!("/tasks/{t}/design/changes"), json!({"for": key, "note": "Like this.", "files": files}));
    assert_eq!(changes(json!([999])).unwrap_err().0, 409);
    assert_eq!(b.text(t, "status"), "needs");
    changes(json!([b.file("Mockup.jpg")])).unwrap();
    assert!(b.told(t).iter().any(|m| m.contains("Like this.") && m.contains("Mockup.jpg")), "{:?}", b.told(t));
    let whole = handoff::build(&b.app, t).unwrap();
    assert!(whole.contains("Changes asked after round 1: “Like this.”") && whole.contains("Mockup.jpg"), "{whole}");

    let h = b.task("Turn on payments", json!({"kind": "human"}));
    b.set(h, fields!["status" => "needs", "needs_reason" => "human"]);
    let key = b.key(&format!("H{h}"));
    let did = |files: Value| b.act(&format!("/tasks/{h}/did"), json!({"for": key, "note": "It's on.", "files": files}));
    assert_eq!(did(json!([999])).unwrap_err().0, 409);
    assert_eq!(b.text(h, "status"), "needs");
    b.did(&format!("/tasks/{h}/owner-answer"), json!({"for": key, "answer": "waiting", "until": "2099-01-01", "files": [b.file("Letter.pdf")]}));
    did(json!([b.file("Receipt.pdf")])).unwrap();
    let line = human::done_line(&b.app, &board::get_task(&b.app, h).unwrap()).unwrap();
    assert!(line.contains("It's on.") && line.contains("Letter.pdf") && line.contains("Receipt.pdf"), "{line}");
}

// ------------------------------------------------------------------ files the Mac app sends with a reply

impl Board {
    /// A reply from Taskboard.app.
    fn app_sends(&self, path: &str, body: Value) -> Result<Value, (u16, String)> {
        let from_app = [(api::FROM.to_string(), "app".to_string())].into_iter().collect();
        api::dispatch(&self.app, "POST", path, &from_app, &body).map_err(|e| (e.status, e.message))
    }
    /// A file of the owner's on the Mac, by its full path. It says its path.
    fn on_mac(&self, path: &str) -> String {
        let at = self.dir.path().join("Desktop").join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(&at, path).unwrap();
        at.to_string_lossy().into_owned()
    }
    /// What the board has of files sent to it, on record and on disk.
    fn copies(&self) -> (i64, usize) {
        let on_disk = std::fs::read_dir(self.app.cfg.data.join("phone-files")).map_or(0, |d| d.count());
        (self.app.db.count("SELECT COUNT(*) FROM phone_files", p![]).unwrap(), on_disk)
    }
}

/// A board with a question on T1, a design on T2 and a to-do H3, all waiting for the owner, and each way to
/// reply with the body it takes.
fn all_waiting() -> (Board, Vec<(&'static str, Value)>) {
    let b = new_board();
    b.sessions(&["s1", "s2"]);
    let t = b.task("Add a page", json!({}));
    b.asks(t, "s1", json!({"text": "Which page?"}));
    let d = b.task("Design the page", json!({}));
    b.report("s2", "tb.take", json!({"task": format!("T{d}")}));
    b.set(d, fields!["kind" => "design", "status" => "needs", "needs_reason" => "approval", "question" => "Approve the design?",
        "design_approval" => json!({"state": "waiting", "round": 1}).to_string()]);
    let h = b.task("Turn on payments", json!({"kind": "human"}));
    b.set(h, fields!["status" => "needs", "needs_reason" => "human"]);
    assert_eq!((t, d, h), (1, 2, 3));
    let ways = vec![
        ("/tasks/1/answer", json!({"text": "Like this", "when": "now"})),
        ("/tasks/2/design/changes", json!({"note": "Like this."})),
        ("/tasks/3/owner-answer", json!({"answer": "waiting", "until": "2099-01-01"})),
        ("/tasks/3/did", json!({"note": "It's on."})),
    ];
    (b, ways)
}

fn plus(body: &Value, more: Value) -> Value {
    let mut body = body.clone();
    body.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    body
}

/// All the rows a reply could change.
fn everything(b: &Board) -> String {
    let all = |table: &str| b.app.db.q(&format!("SELECT * FROM {table}"), p![]).unwrap();
    format!("{:?}", ["tasks", "attachments", "phone_files", "jobs", "events"].map(all))
}

#[test]
fn only_the_app_sends_files_by_path() {
    let (b, mut ways) = all_waiting();
    let file = b.on_mac("Mockup.png");
    let keys = ["T1", "T2", "H3", "H3"].map(|r| b.key(r));
    let before = everything(&b);
    for ((path, body), key) in ways.iter().zip(&keys) {
        for files in [json!([file]), json!([1, file]), json!(file)] {
            let agent = api::dispatch(&b.app, "POST", path, &Query::new(), &plus(body, json!({"files": files}))).unwrap_err();
            assert_eq!(agent.status, 403, "{path}: {}", agent.message);
        }
        // What an agent says of itself in the body counts for nothing.
        let said = json!({"files": [file], "agent": true, "_from": "app", "by_session": "s1", "via_session": "s1"});
        assert_eq!(api::dispatch(&b.app, "POST", path, &Query::new(), &plus(body, said)).unwrap_err().status, 403, "{path}");
        let phone = b.act(path, plus(body, json!({"for": key, "files": [file]})));
        assert_eq!(phone.unwrap_err().0, 400, "{path}: a phone names what it sent, never a path");
    }
    assert_eq!((everything(&b) == before, b.copies()), (true, (0, 0)), "a refused reply changes nothing");

    for (path, body) in ways.drain(..) {
        b.app_sends(path, plus(&body, json!({"files": [file]}))).unwrap_or_else(|e| panic!("{path}: {e:?}"));
    }
    assert_eq!((b.attached("T1"), b.attached("T2")), (vec!["Mockup.png".to_string()], vec!["Mockup.png".to_string()]));
    assert_eq!(b.copies(), (4, 4));
    let line = human::done_line(&b.app, &board::get_task(&b.app, 3).unwrap()).unwrap();
    assert_eq!(line.matches("Mockup.png").count(), 2, "{line}");
}

#[test]
fn a_picker_takes_paths_from_the_app_alone() {
    let (b, m, key) = picker(vec![other_question(), pressed()]);
    let file = b.on_mac("Mockup.png");
    let body = json!({"answers": [[1]], "files": [file]});
    assert_eq!(api::dispatch(&b.app, "POST", "/tasks/1/pick", &Query::new(), &body).unwrap_err().status, 403);
    assert_eq!(b.act("/tasks/1/pick", plus(&body, json!({"for": key}))).unwrap_err().0, 400);
    assert_eq!(b.app_sends("/tasks/1/pick", json!({"answers": [[1]], "files": [file, "/no/such.png"]})).unwrap_err().0, 400);
    assert!(m.got.lock().unwrap().is_empty(), "nothing is pressed for a reply that's refused");
    assert_eq!(b.app_sends("/tasks/1/pick", body.clone()).unwrap_err().0, 409, "Midna can't press it");
    assert_eq!((b.copies(), b.attached("T1"), b.told(1)), ((0, 0), vec![], vec![]));

    let v = b.app_sends("/tasks/1/pick", body).unwrap();
    let told = b.told(1);
    assert_eq!((names(&v), b.copies()), (vec!["Mockup.png"], (1, 1)));
    assert!(told.len() == 1 && told[0].contains("answer came with files") && told[0].contains("Mockup.png"), "{told:?}");
}

#[test]
fn the_apps_files_are_copies_of_their_own() {
    let (b, _) = all_waiting();
    let (one, two) = (b.on_mac("a/Mockup.png"), b.on_mac("b/Mockup.png"));
    let v = b.app_sends("/tasks/1/answer", json!({"text": "Like these", "files": [one, two, one]})).unwrap();
    assert_eq!(names(&v), ["Mockup.png", "Mockup.png"], "the same file twice is one");
    std::fs::remove_dir_all(b.dir.path().join("Desktop")).unwrap();

    let told = b.told(1).remove(0);
    let paths: Vec<&str> = told.lines().filter_map(|l| l.strip_prefix("- ")).collect();
    assert_eq!(paths.iter().map(|p| std::fs::read_to_string(p).unwrap()).collect::<Vec<_>>(), ["a/Mockup.png", "b/Mockup.png"]);
    assert!(paths.iter().all(|p| std::path::Path::new(p).starts_with(&b.app.cfg.data)), "{paths:?}");
    phone_files::sweep(&b.app, now_ts() + 48.0 * 3600.0).unwrap();
    assert_eq!(b.copies(), (2, 2), "a file that something has stays");
}

#[test]
fn a_file_that_cant_go_stops_the_apps_reply() {
    let (b, ways) = all_waiting();
    let good = b.on_mac("Good.png");
    let folder = b.dir.path().join("Desktop").to_string_lossy().into_owned();
    let big = b.on_mac("Big.mov");
    std::fs::File::options().write(true).open(&big).unwrap().set_len(phone_files::MAX + 1).unwrap();
    let many: Vec<String> = (0..11).map(|i| b.on_mac(&format!("{i}.png"))).collect();
    let mut bad = vec![
        (json!([good, "Desktop/Good.png"]), "Good.png needs its full path."),
        (json!([good, "~/Good.png"]), "Good.png needs its full path."),
        (json!([good, folder]), "Desktop is a folder. Only files go with a reply."),
        (json!([good, format!("{folder}/Gone.png")]), "Gone.png isn't there any more."),
        (json!([good, big]), "Big.mov is too big. A file can be up to 50 MB."),
        (json!(many), "Up to 10 files go with one item."),
        (json!([good, 1]), "\"files\" isn't a list of full paths."),
        (json!(good), "\"files\" isn't a list of full paths."),
    ];
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let locked = b.on_mac("Locked.png");
        std::fs::set_permissions(&locked, std::fs::Permissions::from_mode(0o000)).unwrap();
        // Root reads it all the same.
        if std::fs::File::open(&locked).is_err() {
            bad.push((json!([good, locked]), "Locked.png can't be read."));
        }
        // Opening a pipe would wait for good.
        let pipe = format!("{folder}/pipe");
        assert!(std::process::Command::new("mkfifo").arg(&pipe).status().unwrap().success());
        bad.push((json!([good, pipe]), "pipe isn't a file."));
    }
    let before = everything(&b);
    for (path, body) in &ways {
        for (files, why) in &bad {
            assert_eq!(b.app_sends(path, plus(body, json!({"files": files}))), Err((400, why.to_string())), "{path}");
        }
    }
    // The files are fine, and the reply isn't.
    b.app_sends("/tasks/1/did", json!({"files": [good]})).unwrap_err();
    b.app_sends("/tasks/1/answer", json!({"text": "Like this", "files": [good], "keep": [999]})).unwrap_err();
    b.app_sends("/tasks/1/answer", json!({"text": "", "files": [good]})).unwrap_err();
    assert_eq!((everything(&b) == before, b.copies()), (true, (0, 0)));

    // An approval has no use for files.
    b.app_sends("/tasks/2/design/approve", json!({"files": [good]})).unwrap();
    assert_eq!(b.copies(), (0, 0));
}

#[test]
fn a_reply_held_from_the_app_is_the_phones_to_send_or_change() {
    let (b, _) = all_waiting();
    b.outside_hours();
    let key = b.key("T1");
    let hold = |files: Value| b.app_sends("/tasks/1/answer", json!({"text": "Like this", "when": "morning", "files": files})).unwrap();
    let v = hold(json!([b.on_mac("Mockup.png"), b.on_mac("Notes.pdf")]));
    assert_eq!(b.get("/phone/needs/held")["items"][0]["held"]["files"], v["files"]);

    b.did("/tasks/1/take-back", json!({"for": key}));
    assert_eq!((b.attached("T1"), b.copies()), (vec![], (2, 2)), "kept a while, to send again");
    let changed = b.did("/tasks/1/answer", json!({"for": key, "text": "Or this", "when": "morning", "keep": [ids(&v)[0]], "files": [b.file("New.jpg")]}));
    assert_eq!(names(&changed), ["Mockup.png", "New.jpg"]);

    // The app changes what the phone held, and the phone sends that now.
    let again = b.app_sends("/tasks/1/answer", json!({"text": "This", "when": "morning", "keep": ids(&changed), "files": [b.on_mac("Last.txt")]})).unwrap();
    let now = b.did("/tasks/1/answer", json!({"for": key, "text": "This", "when": "now", "keep": ids(&again)}));
    assert_eq!((names(&now), &now["held_until"]), (vec!["Mockup.png", "New.jpg", "Last.txt"], &Value::Null));
    let told = b.told(1);
    assert!(told.len() == 1 && ["Mockup.png", "New.jpg", "Last.txt"].iter().all(|n| told[0].contains(n)), "{told:?}");
}

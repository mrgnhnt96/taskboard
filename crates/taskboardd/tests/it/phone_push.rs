//! Notifications on phones end to end: a board on disk, and a local server in Apple's place that keeps
//! every push it's sent and answers what the test tells it to.

use std::collections::VecDeque;
use std::net::{IpAddr, SocketAddr, TcpListener};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use axum::body::Body;
use hyper::service::service_fn;
use hyper::{Request, Response};
use hyper_util::rt::{TokioExecutor, TokioIo};
use p256::ecdsa::SigningKey;
use p256::pkcs8::{EncodePrivateKey, LineEnding};
use serde_json::{json, Value};
use taskboardd::apns::{Key, Stand, TEAM};
use taskboardd::app::App;
use taskboardd::config::Config;
use taskboardd::dispatch::Later;
use taskboardd::phone_listen::{Ad, Advert, Machine, Network};
use taskboardd::phone_push::{self, Pusher};
use taskboardd::util::{now_iso, now_ts, Row};
use taskboardd::{board, fields, home, p, phones};

// ------------------------------------------------------------------ in Apple's place

#[derive(Debug, Clone)]
struct Got {
    path: String,
    headers: Vec<(String, String)>,
    payload: Value,
}

impl Got {
    fn header(&self, name: &str) -> &str {
        self.headers.iter().find(|(k, _)| k == name).map_or("", |(_, v)| v)
    }
    fn key(&self) -> &str {
        self.payload["tb"]["key"].as_str().unwrap_or("")
    }
    fn title(&self) -> &str {
        self.payload["aps"]["alert"]["title"].as_str().unwrap_or("")
    }
    fn project(&self) -> &str {
        self.payload["aps"]["alert"]["subtitle"].as_str().unwrap_or("")
    }
    fn body(&self) -> &str {
        self.payload["aps"]["alert"]["body"].as_str().unwrap_or("")
    }
    fn withdrawn(&self) -> Vec<&str> {
        self.payload["tb"]["withdraw"].as_array().into_iter().flatten().filter_map(Value::as_str).collect()
    }
}

#[derive(Default)]
struct Told {
    got: Vec<Got>,
    /// The next answers; 200 once they run out.
    answers: VecDeque<(u16, &'static str)>,
    /// How long each answer takes.
    slow: Duration,
}

struct Apple {
    told: Arc<Mutex<Told>>,
    stand: Stand,
    _rt: tokio::runtime::Runtime,
}

fn apple() -> Apple {
    let hosts = ["api.push.apple.com", "api.sandbox.push.apple.com"].map(String::from).to_vec();
    let made = rcgen::generate_simple_self_signed(hosts).unwrap();
    let cert = made.cert.der().clone();
    let mut roots = rustls::RootCertStore::empty();
    roots.add(cert.clone()).unwrap();
    let key = rustls::pki_types::PrivateKeyDer::try_from(made.signing_key.serialize_der()).unwrap();
    let mut tls = rustls::ServerConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
        .with_safe_default_protocol_versions()
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![cert], key)
        .unwrap();
    tls.alpn_protocols = vec![b"h2".to_vec()];
    let tls = tokio_rustls::TlsAcceptor::from(Arc::new(tls));
    let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).enable_all().build().unwrap();
    let listener = rt.block_on(tokio::net::TcpListener::bind("127.0.0.1:0")).unwrap();
    let at = listener.local_addr().unwrap();
    let told: Arc<Mutex<Told>> = Default::default();
    let log = told.clone();
    rt.spawn(async move {
        while let Ok((tcp, _)) = listener.accept().await {
            let (tls, log) = (tls.clone(), log.clone());
            tokio::spawn(async move {
                let Ok(tls) = tls.accept(tcp).await else { return };
                let serve = service_fn(move |req| take(log.clone(), req));
                let _ = hyper::server::conn::http2::Builder::new(TokioExecutor::new()).serve_connection(TokioIo::new(tls), serve).await;
            });
        }
    });
    Apple { told, stand: Stand { at, roots: Arc::new(roots) }, _rt: rt }
}

async fn take(told: Arc<Mutex<Told>>, req: Request<hyper::body::Incoming>) -> Result<Response<Body>, hyper::Error> {
    let (head, body) = req.into_parts();
    let bytes = axum::body::to_bytes(Body::new(body), 1 << 20).await.unwrap();
    let headers = head.headers.iter().map(|(k, v)| (k.to_string(), v.to_str().unwrap().to_string())).collect();
    let (slow, (status, reason)) = {
        let mut t = told.lock().unwrap();
        t.got.push(Got { path: head.uri.path().into(), headers, payload: serde_json::from_slice(&bytes).unwrap() });
        (t.slow, t.answers.pop_front().unwrap_or((200, "")))
    };
    tokio::time::sleep(slow).await;
    let body = if reason.is_empty() { Body::empty() } else { Body::from(json!({ "reason": reason }).to_string()) };
    Ok(Response::builder().status(status).body(body).unwrap())
}

// ------------------------------------------------------------------ a board with phones

/// A Mac on no network: phone access is on and has its id, with nothing to listen on.
struct Alone;

impl Machine for Alone {
    fn name(&self) -> String {
        "Studio".into()
    }
    fn networks(&self) -> Vec<Network> {
        vec![]
    }
    fn main_address(&self) -> Option<IpAddr> {
        None
    }
    fn bind(&self, _: SocketAddr) -> std::io::Result<TcpListener> {
        Err(std::io::ErrorKind::AddrNotAvailable.into())
    }
    fn blocked(&self) -> bool {
        false
    }
    fn advertise(&self, _: &Advert) -> Result<Box<dyn Ad>, String> {
        Err("no network".into())
    }
}

struct Board {
    app: Arc<App>,
    apple: Apple,
    pusher: Pusher,
    now: Instant,
    _dir: tempfile::TempDir,
}

const TOKEN: &str = "0000000000000001";

fn key() -> Key {
    let pem = SigningKey::random(&mut rand::rngs::OsRng).to_pkcs8_pem(LineEnding::LF).unwrap();
    Key::from_pem(&pem, "ABCDE12345", TEAM).unwrap()
}

fn off() -> Board {
    let dir = tempfile::tempdir().unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    app.phone_access.use_machine(Arc::new(Alone));
    let apple = apple();
    app.pushes.use_stand(key(), apple.stand.clone());
    Board { app, apple, pusher: Pusher::default(), now: Instant::now(), _dir: dir }
}

/// Phone access on, with one phone that has all its notifications on and nothing waiting.
fn paired() -> Board {
    let mut b = off();
    phones::post(&b.app, &[], &json!({"on": true}), true).unwrap();
    b.phone("ph_one", TOKEN);
    assert!(b.look().is_empty());
    b
}

impl Board {
    fn phone(&self, id: &str, token: &str) {
        let alerts = phones::all_alerts().to_string();
        self.app
            .db
            .x(
                "INSERT INTO phones(id, name, request_key, request_key_type, face_key, face_key_type, alerts, paired_at) VALUES(?1, ?1, ?1, 'p', 'f', 'p', ?2, ?1)",
                p![id, alerts],
            )
            .unwrap();
        self.token(id, token);
    }
    fn token(&self, id: &str, token: &str) -> Value {
        phone_push::register(&self.app, id, &json!({"token": token, "environment": "sandbox"})).unwrap()
    }
    fn state(&self, id: &str) -> Value {
        phone_push::state(&self.app, &phones::find(&self.app, id).unwrap().unwrap())["state"].clone()
    }
    /// One look at the board, and what Apple got from it.
    fn look(&mut self) -> Vec<Got> {
        self.pusher.step(&self.app, self.now).unwrap();
        std::mem::take(&mut self.apple.told.lock().unwrap().got)
    }
    fn later(&mut self, secs: u64) -> Vec<Got> {
        self.now += Duration::from_secs(secs);
        self.look()
    }
    fn one(&mut self) -> Got {
        let mut got = self.look();
        assert_eq!(got.len(), 1, "{got:#?}");
        got.remove(0)
    }
    fn answers(&self, list: &[(u16, &'static str)]) {
        self.apple.told.lock().unwrap().answers.extend(list);
    }
    fn add(&self, sql: &str, args: Vec<Value>) -> i64 {
        self.app.db.x(sql, args).unwrap();
        let table = sql.split_whitespace().nth(2).unwrap().split('(').next().unwrap();
        self.app.db.val(&format!("SELECT MAX(rowid) FROM {table}"), p![]).unwrap().as_i64().unwrap()
    }
    fn goal(&self, name: &str) -> i64 {
        self.add("INSERT INTO goals(name, project, outcome, created_at) VALUES(?, 'webapp', 'People can buy without an account.', '2026-12-22T10:00:00Z')", p![name])
    }
    fn task(&self, title: &str, goal: Option<i64>, status: &str) -> i64 {
        self.add("INSERT INTO tasks(title, project, goal_id, status) VALUES(?, 'webapp', ?, ?)", p![title, goal, status])
    }
    fn set(&self, id: i64, f: Vec<(&str, Value)>) {
        board::update_task(&self.app, id, f).unwrap();
    }
    /// A task whose agent asks `q`.
    fn asks(&self, q: &str) -> i64 {
        let id = self.task("Add a gift card page", None, "working");
        self.ask(id, q);
        id
    }
    fn ask(&self, id: i64, q: &str) {
        self.set(id, fields!["status" => "needs", "needs_reason" => "question", "question" => q]);
    }
    fn answer(&self, id: i64) {
        self.set(id, fields!["status" => "working", "needs_reason" => null, "question" => null]);
    }
    fn row(&self, id: i64) -> Row {
        board::get_task(&self.app, id).unwrap()
    }
}

#[test]
fn a_question_goes_out_once_and_comes_back_when_its_answered() {
    let mut b = paired();
    let id = b.asks("Which page should it link from?");
    let got = b.one();
    assert_eq!(got.path, format!("/3/device/{TOKEN}"));
    assert_eq!((got.title(), got.project(), got.body()), ("Question", "webapp", "Which page should it link from?"));
    assert_eq!(got.payload["tb"]["ref"], format!("T{id}"));
    for (k, v) in [("apns-topic", "com.mrgnhnt.taskboard.ios"), ("apns-push-type", "alert"), ("apns-priority", "10"), ("apns-collapse-id", got.key())] {
        assert_eq!(got.header(k), v, "{k}");
    }
    assert!(got.header("authorization").starts_with("bearer "));
    assert_eq!(b.look().len(), 0, "sent once");

    // A daemon started again knows what it sent.
    b.pusher = Pusher::default();
    assert_eq!(b.look().len(), 0);

    b.answer(id);
    let back = b.one();
    assert_eq!((back.header("apns-push-type"), back.header("apns-priority"), back.header("apns-collapse-id")), ("background", "5", ""));
    assert_eq!(back.withdrawn(), [got.key()]);
    assert_eq!(b.look().len(), 0);

    b.ask(id, "Which page should it link from?");
    assert_ne!(b.one().key(), got.key(), "asked again is a new question");
}

#[test]
fn a_permission_prompt_isnt_sent_but_a_question_after_it_is() {
    let mut b = paired();
    let id = b.task("Add a gift card page", None, "working");
    let prompt = "Claude needs your permission";
    let ctx = json!({"permission": {"sid": "s1", "id": "a", "message": prompt}});
    board::save_context(&b.app, id, ctx.as_object().unwrap(), false).unwrap();
    b.set(id, fields!["status" => "needs", "needs_reason" => "attention", "question" => prompt]);
    assert_eq!(b.look().len(), 0);

    b.set(id, fields!["question" => "Which page should it link from?"]);
    assert_eq!(b.one().body(), "Which page should it link from?");
}

#[test]
fn an_update_that_words_alerts_another_way_sends_none_again() {
    let mut b = paired();
    let id = b.asks("Which page should it link from?");
    let got = b.one();
    // As a daemon from before the wording had a number kept it.
    b.app.db.x("UPDATE phone_pushes SET said = 'Zm9v'", p![]).unwrap();
    b.pusher = Pusher::default();
    assert_eq!(b.look().len(), 0);

    b.set(id, fields!["title" => "Another title"]);
    assert_eq!(b.look().len(), 0);
    b.app.db.x("UPDATE tasks SET project = 'shop' WHERE id = ?", p![id]).unwrap();
    let changed = b.one();
    assert_eq!((changed.key(), changed.project()), (got.key(), "shop"), "words that change after it are sent");

    b.app.db.x("UPDATE phone_pushes SET said = 'Zm9v'", p![]).unwrap();
    b.answer(id);
    assert_eq!(b.one().withdrawn(), [got.key()], "and it's still taken back");
}

#[test]
fn put_off_is_taken_back_and_sent_again_under_the_same_key() {
    let mut b = paired();
    let id = b.asks("Which colour?");
    let first = b.one();
    let item = format!("task:T{id}");
    home::put_away(&b.app, &item, Some(Later::At(now_ts() + 3600.0))).unwrap();
    assert_eq!(b.one().withdrawn(), [first.key()]);
    home::put_away(&b.app, &item, Some(Later::At(now_ts() - 1.0))).unwrap();
    assert_eq!(b.one().key(), first.key());
}

#[test]
fn a_phone_gets_only_the_kinds_it_has_on_and_nothing_from_before() {
    let mut b = paired();
    b.phone("ph_two", "bb22");
    let old = b.asks("Asked before the second phone had a token?");
    assert_eq!(b.one().path, format!("/3/device/{TOKEN}"), "what already waited isn't news to a new phone");
    b.answer(old);
    assert_eq!(b.one().path, format!("/3/device/{TOKEN}"), "nor taken back from it");

    let all = phone_push::choose(&b.app, "ph_two", &json!({"question": false})).unwrap();
    assert_eq!(all, json!({"question": false, "approve": true, "broken": true, "idle": true, "finished": true}));
    assert!(phone_push::choose(&b.app, "ph_two", &json!({"idle": "no"})).is_err());
    let id = b.asks("Only one phone wants this?");
    assert_eq!(b.one().path, format!("/3/device/{TOKEN}"));
    phone_push::choose(&b.app, "ph_two", &json!({"question": true})).unwrap();
    assert_eq!(b.look().len(), 0, "turning it on doesn't send what's already waiting");
    b.answer(id);
    assert_eq!(b.look().len(), 1);
    b.ask(id, "And now both?");
    assert_eq!(b.look().len(), 2);
}

#[test]
fn a_token_apple_refuses_is_dropped_until_the_app_sends_a_new_one() {
    let mut b = paired();
    b.answers(&[(410, "Unregistered")]);
    let id = b.asks("Anyone there?");
    assert_eq!(b.look().len(), 1);
    assert_eq!(b.state("ph_one"), "refused");
    assert_eq!(b.later(3600).len(), 0, "nothing more goes to it");
    assert_eq!(b.token("ph_one", TOKEN)["state"], "refused", "the same token is no better");
    assert_eq!(b.token("ph_one", "ffee")["state"], "on");
    assert_eq!(b.look().len(), 0);
    b.answer(id);
    b.ask(id, "Now?");
    assert_eq!(b.one().path, "/3/device/ffee");
    for bad in [json!({"token": "xyz", "environment": "sandbox"}), json!({"token": "ffee", "environment": "test"}), json!({})] {
        assert_eq!(phone_push::register(&b.app, "ph_one", &bad).unwrap_err().status, 400);
    }
    // A phone paired again has the token on its new pairing only.
    b.phone("ph_new", "ffee");
    assert_eq!((b.state("ph_one"), b.state("ph_new")), (json!("no_token"), json!("on")));
}

#[test]
fn a_busy_apple_is_tried_again_and_handled_meanwhile_is_never_sent() {
    let mut b = paired();
    b.phone("ph_two", "bb22");
    b.look();
    b.answers(&[(429, "TooManyRequests"), (200, "")]);
    let id = b.asks("Still here?");
    let got = b.look();
    assert_eq!(got.len(), 2, "the other phone doesn't wait for it");
    assert_eq!(b.later(1).len(), 0, "not at once");
    let again = b.later(5);
    assert_eq!(again.iter().map(|g| (g.path.as_str(), g.key())).collect::<Vec<_>>(), [(got[0].path.as_str(), got[0].key())]);
    b.answer(id);
    b.look();

    b.answers(&[(503, "ServiceUnavailable"), (503, "ServiceUnavailable")]);
    let id = b.asks("And this?");
    assert_eq!(b.look().len(), 2);
    b.answer(id);
    let after = b.later(60);
    assert!(after.iter().all(|g| g.title().is_empty()), "{after:#?}");
}

#[test]
fn a_key_apple_refuses_turns_notifications_off_until_it_takes_one() {
    let mut b = paired();
    b.phone("ph_two", "bb22");
    b.look();
    b.answers(&[(403, "InvalidProviderToken"), (403, "InvalidProviderToken")]);
    b.asks("Is the key right?");
    assert_eq!(b.look().len(), 1, "one refusal speaks for every phone");
    assert_eq!(b.state("ph_one"), "off");
    assert_eq!(b.later(10).len(), 0);
    assert_eq!(b.later(61).len(), 1);
    assert_eq!(b.state("ph_one"), "off", "the same key isn't trusted for being read again");
    assert_eq!(b.later(120).len(), 2);
    assert_eq!(b.state("ph_one"), "on");
}

#[test]
fn an_apple_that_cant_be_reached_or_is_slow_holds_up_nothing() {
    let mut b = paired();
    b.apple.told.lock().unwrap().slow = Duration::from_secs(2);
    let id = b.asks("Are you slow?");
    let app = b.app.clone();
    let mut pusher = std::mem::take(&mut b.pusher);
    let now = b.now;
    let sending = std::thread::spawn(move || pusher.step(&app, now).map(|_| pusher).unwrap());
    while b.apple.told.lock().unwrap().got.is_empty() {
        std::thread::sleep(Duration::from_millis(5));
    }
    let at = Instant::now();
    b.answer(id);
    b.task("Written while Apple thinks", None, "planned");
    assert!(at.elapsed() < Duration::from_secs(1), "{:?}", at.elapsed());
    b.pusher = sending.join().unwrap();
    b.apple.told.lock().unwrap().slow = Duration::ZERO;
    b.apple.told.lock().unwrap().got.clear();
    assert_eq!(b.one().withdrawn().len(), 1, "answered while it was on its way");

    let gone = off();
    phones::post(&gone.app, &[], &json!({"on": true}), true).unwrap();
    let nobody = Stand { at: "127.0.0.1:1".parse().unwrap(), roots: gone.apple.stand.roots.clone() };
    gone.app.pushes.use_stand(key(), nobody);
    let mut gone = gone;
    gone.phone("ph_one", TOKEN);
    gone.look();
    gone.asks("Anybody?");
    gone.look();
    assert_eq!(gone.state("ph_one"), "on", "being offline isn't the token's fault");
}

#[test]
fn nothing_goes_out_without_phone_access_or_a_key() {
    let mut b = off();
    b.phone("ph_one", TOKEN);
    b.asks("Off?");
    assert_eq!(b.look().len(), 0);
    phones::post(&b.app, &[], &json!({"on": true}), true).unwrap();
    assert_eq!(b.look().len(), 0, "it waited before notifications were on");

    // A sandboxed board never reads the Keychain, so without the stand it has no key.
    let dir = tempfile::tempdir().unwrap();
    let app = App::for_tests(Config::for_tests(dir.path()));
    app.phone_access.use_machine(Arc::new(Alone));
    phones::post(&app, &[], &json!({"on": true}), true).unwrap();
    let mut keyless = Board { app, apple: apple(), pusher: Pusher::default(), now: Instant::now(), _dir: dir };
    keyless.phone("ph_one", TOKEN);
    keyless.look();
    assert_eq!(keyless.state("ph_one"), "off");
}

#[test]
fn ready_work_with_nothing_running_is_told_once_and_nothing_starts() {
    let mut b = paired();
    let g = b.goal("Gift cards");
    let t = b.task("Make the page", Some(g), "planned");
    let before = b.app.db.count("SELECT COUNT(*) FROM jobs", p![]).unwrap();
    assert_eq!(b.look().len(), 0);
    assert_eq!(b.later(590).len(), 0);
    let got = b.later(15);
    assert_eq!(got.len(), 1);
    assert_eq!((got[0].title(), got[0].project(), got[0].body()), ("Nothing is running", "", "1 goal is ready on Studio"));
    assert_eq!(b.later(3600).len(), 0, "once");
    b.pusher = Pusher::default();
    assert_eq!(b.later(3600).len(), 0, "after a restart too");
    assert_eq!(b.row(t)["status"], "planned");
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM jobs", p![]).unwrap(), before);

    b.set(t, fields!["status" => "working"]);
    assert_eq!(b.one().withdrawn(), [got[0].key()]);
    b.set(t, fields!["status" => "planned"]);
    b.look();
    assert_eq!(b.later(601).len(), 1, "something ran, so it's news again");
}

#[test]
fn work_set_to_start_by_itself_isnt_idle() {
    let mut b = paired();
    let (at, after) = (b.goal("Starts at five"), b.goal("Starts after another"));
    for g in [at, after] {
        b.task("Its task", Some(g), "planned");
    }
    b.app.db.x("UPDATE goals SET start_at = '2099-01-01T17:00' WHERE id = ?", p![at]).unwrap();
    b.app.db.x("UPDATE goals SET after_goals = ? WHERE id = ?", p![format!("[{at}]"), after]).unwrap();
    b.look();
    assert_eq!(b.later(700).len(), 0);
}

#[test]
fn a_finished_goal_is_told_quietly_and_taken_back_if_it_isnt() {
    let mut b = paired();
    let g = b.goal("Guest checkout");
    let t = b.task("Build it", Some(g), "done");
    b.set(t, fields!["finished_at" => "2026-12-22T10:00:00Z"]);
    assert_eq!(b.look().len(), 0);
    board::on_goal_finished(&b.app, g, None).unwrap();
    let got = b.one();
    assert_eq!((got.title(), got.project(), got.body()), ("Goal finished", "webapp", "Guest checkout. People can buy without an account."));
    assert!(got.payload["aps"]["sound"].is_null());
    let more = b.task("One more", Some(g), "working");
    assert_eq!(b.one().withdrawn(), [got.key()]);
    b.set(more, fields!["status" => "done"]);
    board::on_goal_finished(&b.app, g, None).unwrap();
    assert_eq!(b.look().len(), 1);
}

#[test]
fn what_broke_and_what_needs_approval() {
    let mut b = paired();
    let g = b.goal("Gift cards");
    let failed = b.task("Move images", Some(g), "working");
    b.look();
    b.set(failed, fields!["status" => "done", "failed" => 1, "summary" => "The store refused `src/upload.rs`.", "finished_at" => "2026-12-22T10:00:00Z"]);
    let got = b.one();
    assert_eq!((got.title(), got.project(), got.body()), ("Task failed", "webapp", "Move images: The store refused …."));
    b.set(failed, fields!["status" => "working", "failed" => 0]);
    assert_eq!(b.one().withdrawn(), [got.key()]);

    let mine = b.task("I stopped this", Some(g), "working");
    b.look();
    b.add("INSERT INTO events(task_id, who, kind, text, at) VALUES(?, ?, 'status', 'Failed: not needed', '2026-12-22T10:00:00Z')", p![mine, board::OWNER]);
    b.set(mine, fields!["status" => "done", "failed" => 1, "finished_at" => "2026-12-22T10:00:00Z"]);
    assert_eq!(b.look().len(), 0, "the owner's own doing isn't news");

    let todo = b.task("Make a payment account", Some(g), "working");
    b.set(todo, fields!["kind" => "human", "status" => "needs", "needs_reason" => "question"]);
    let got = b.one();
    assert_eq!((got.title(), got.project(), &got.payload["tb"]["ref"], &got.payload["tb"]["what"]), ("To-do", "webapp", &json!(format!("H{todo}")), &json!("todo")));

    let lost = b.task("Tidy the settings page", Some(g), "working");
    b.set(lost, fields!["status" => "needs", "needs_reason" => "attention", "lost" => 1]);
    let got = b.one();
    assert_eq!((got.title(), got.project(), got.body()), ("Terminal closed", "webapp", "Tidy the settings page"));

    let r = b.add("INSERT INTO releases(project, name, failed_at, failed_reason) VALUES('webapp', 'v2.4.0', ?, 'the upload step timed out.')", p![now_iso()]);
    let got = b.one();
    assert_eq!((got.title(), got.body(), &got.payload["tb"]["ref"]), ("Release failed", "v2.4.0: the upload step timed out.", &json!(format!("R{r}"))));
    b.app.db.x("UPDATE releases SET failed_at = NULL", p![]).unwrap();
    assert_eq!(b.look().len(), 0, "a release's stays until the owner clears it");
}

#[test]
fn a_stage_and_a_plan_wait_for_a_look() {
    let mut b = paired();
    let g = b.goal("Gift cards");
    for (wave, status) in [(1, "done"), (2, "planned")] {
        let t = b.task("A step", Some(g), status);
        b.set(t, fields!["wave" => wave, "finished_at" => if wave == 1 { json!("2026-12-22T10:00:00Z") } else { Value::Null }]);
    }
    b.add("INSERT INTO goal_waves(goal_id, wave, stop_after) VALUES(?, 1, 1)", p![g]);
    let got = b.one();
    assert_eq!((got.title(), got.project(), got.body()), ("Review stop", "webapp", "Gift cards. Stage 1 is done. Stage 2 waits for you."));
    b.app.db.x("UPDATE goal_waves SET released_at = '2026-12-22T11:00:00Z' WHERE goal_id = ?", p![g]).unwrap();
    assert_eq!(b.one().withdrawn(), [got.key()]);

    let g = b.goal("Dark theme");
    b.task("Colours", Some(g), "planned");
    assert_eq!(b.look().len(), 0, "a goal the owner wrote isn't a plan to look over");
    b.add("INSERT INTO ideas(project, title, state, goal_id) VALUES('webapp', 'Dark theme', 'planned', ?)", p![g]);
    let got = b.one();
    assert_eq!((got.title(), got.project(), got.body(), &got.payload["tb"]["plan"]), ("Plan ready", "webapp", "Dark theme. 1 task, ready to run.", &Value::Null));
    b.app.db.x("UPDATE goals SET ran_at = '2026-12-22T11:00:00Z' WHERE id = ?", p![g]).unwrap();
    assert_eq!(b.one().withdrawn(), [got.key()]);
}

#[test]
fn words_planned_into_one_task_wait_for_a_look() {
    for (why, title, body) in [(None, "Plan ready", "Email a link"), (Some("No terminal is free."), "Task didn't start", "Email a link: No terminal is free.")] {
        let mut b = paired();
        let t = b.task("Email a link", None, "planned");
        let plan = b.add(
            "INSERT INTO goal_plans(project, words, make, state, task_id, run_dropped, created_at, updated_at) VALUES('webapp', 'Email people', 'task', 'planned', ?, ?, '2026-12-22T10:00:00Z', '2026-12-22T10:00:00Z')",
            p![t, why],
        );
        let got = b.one();
        let tb = &got.payload["tb"];
        assert_eq!((got.title(), &tb["ref"], &tb["plan"]), (title, &json!(format!("T{t}")), &json!(plan)));
        assert!(got.body().starts_with(body), "{}", got.body());
        b.set(t, fields!["status" => "queued"]);
        assert_eq!(b.one().withdrawn(), [got.key()]);
    }
}

#[test]
fn a_removed_phone_gets_nothing_more() {
    let mut b = paired();
    let id = b.asks("Gone?");
    b.one();
    phones::remove(&b.app, "ph_one").unwrap();
    b.answer(id);
    assert_eq!(b.look().len(), 0);
    assert_eq!(b.app.db.count("SELECT COUNT(*) FROM phone_pushes", p![]).unwrap(), 0);
}

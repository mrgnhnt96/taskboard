//! Reaching the Mac over Tailscale, with a stand-in for its command: it keeps a `tailscale serve`
//! config the way the real one does, and writes down every way it was run.

use taskboardd::phone_away;

use super::*;

const HOST: &str = "studio.tail0000.ts.net";
const COMMAND: &str = r#"import json, os, sys, time
here = os.path.dirname(os.path.abspath(__file__))
args = sys.argv[1:]
with open(here + "/calls", "a") as f:
    f.write(" ".join(args) + "\n")
if os.environ.get("TAILSCALE_BE_CLI") != "1":
    sys.exit("The Tailscale GUI failed to start")
with open(here + "/state.json") as f:
    s = json.load(f)
time.sleep(s.get("slow", 0))
if args[0] == "status":
    if s["status"] is None:
        sys.exit("failed to connect to local Tailscale service")
    print(json.dumps(s["status"]))
    sys.exit(0)
if args == ["serve", "status", "--json"]:
    print(json.dumps(s["serve"]))
    sys.exit(0)
port = next(a.split("=")[1] for a in args if a.startswith("--https="))
at = s["status"]["Self"]["DNSName"].rstrip(".") + ":" + port
c = s["serve"]
web = c.setdefault("Web", {})
if args[-1] == "off":
    handlers = web.get(at, {}).get("Handlers", {})
    if "/" not in handlers:
        sys.exit("error: failed to remove web serve: handler does not exist")
    del handlers["/"]
    if not handlers:
        del web[at], c["TCP"][port]
        c.get("AllowFunnel", {}).pop(at, None)
else:
    if s.get("refuses"):
        sys.exit("error: access denied")
    c.setdefault("TCP", {})[port] = {"HTTPS": True}
    web.setdefault(at, {}).setdefault("Handlers", {})["/"] = {"Proxy": args[-1]}
    if not s.get("keeps_funnel"):
        c.get("AllowFunnel", {}).pop(at, None)
s["serve"] = {k: v for k, v in c.items() if v}
with open(here + "/new", "w") as f:
    json.dump(s, f)
os.replace(here + "/new", here + "/state.json")
"#;

struct Tailscale {
    dir: tempfile::TempDir,
}

impl Tailscale {
    /// Signed in, with nothing served, and installed on `b`'s Mac.
    fn on(b: &Board) -> Tailscale {
        let t = Tailscale { dir: tempfile::tempdir().unwrap() };
        // Started by a shell script, which Git Bash runs on Windows (without rewriting the `/` among its arguments).
        let program = t.dir.path().join("tailscale.py");
        std::fs::write(&program, COMMAND).unwrap();
        let start = format!("#!/bin/sh\nexport MSYS_NO_PATHCONV=1\nexec python3 '{}' \"$@\"\n", taskboardd::proc::sh_path(&program));
        std::fs::write(t.command(), start).unwrap();
        taskboardd::proc::make_runnable(&t.command()).unwrap();
        let status = json!({
            "BackendState": "Running", "Self": {"DNSName": format!("{HOST}.")},
            "CurrentTailnet": {"MagicDNSEnabled": true}, "CertDomains": [HOST],
        });
        t.write(&json!({"status": status, "serve": {}}));
        *b.mac.tailscale.lock().unwrap() = Some(t.command());
        t
    }
    fn command(&self) -> PathBuf {
        self.dir.path().join("Tailscale")
    }
    fn file(&self) -> PathBuf {
        self.dir.path().join("state.json")
    }
    fn write(&self, v: &Value) {
        std::fs::write(self.file(), v.to_string()).unwrap();
    }
    fn read(&self) -> Value {
        serde_json::from_str(&std::fs::read_to_string(self.file()).unwrap()).unwrap()
    }
    fn change(&self, f: impl FnOnce(&mut Value)) {
        let mut v = self.read();
        f(&mut v);
        self.write(&v);
    }
    fn serves(&self) -> Value {
        self.read()["serve"].clone()
    }
    /// The runs since the last time this was asked that change something.
    fn changes(&self) -> Vec<String> {
        let calls = self.calls();
        assert!(!calls.iter().any(|c| c.contains("funnel") || c.contains("reset")), "{calls:?}");
        calls.into_iter().filter(|c| !c.contains("status")).collect()
    }
    fn calls(&self) -> Vec<String> {
        let path = self.dir.path().join("calls");
        let calls = std::fs::read_to_string(&path).unwrap_or_default();
        let _ = std::fs::remove_file(&path);
        calls.lines().map(String::from).collect()
    }
}

fn look(b: &Board) -> Value {
    phone_away::apply(&b.app, Duration::from_secs(20));
    b.state()["away"].clone()
}

/// What phones are told.
fn told(b: &Board) -> Option<String> {
    b.app.phones.identity.lock().away_url.clone()
}

/// Where the port behind `tailscale serve` really listens.
fn behind(b: &Board) -> SocketAddr {
    b.mac.real.lock().unwrap()[&"127.0.0.1".parse::<IpAddr>().unwrap()]
}

fn proxy(t: &Tailscale, port: u16) -> Value {
    t.serves()["Web"][format!("{HOST}:{port}")]["Handlers"]["/"]["Proxy"].clone()
}

#[test]
fn it_serves_the_phone_port_on_the_tailnet_until_its_turned_off() {
    let b = released();
    let t = Tailscale::on(&b);
    let off = json!({"on": false, "state": "off", "why": null, "url": null});
    assert_eq!(b.state()["away"], off);
    assert_eq!(b.click(&[], json!({"away": false}))["away"], off);
    assert!(t.calls().is_empty());

    let near = b.state()["url"].clone();
    let url = format!("https://{HOST}:8444");
    let s = b.click(&[], json!({"away": true}));
    assert_eq!(s["away"], json!({"on": true, "state": "healthy", "why": null, "url": url}));
    assert_eq!((s["state"].as_str(), &s["url"]), (Some("healthy"), &near));
    assert_eq!(told(&b), Some(url));
    assert_eq!(proxy(&t, 8444), format!("http://{}", behind(&b)));
    assert!(b.mac.asked.lock().unwrap().contains(&"127.0.0.1:9447".parse().unwrap()));
    assert_eq!(t.changes().len(), 1);
    // The pairing link stays the local network's.
    assert_eq!(json!(b.link()["url"]), near);

    // Nothing to do at the next looks.
    assert_eq!(look(&b)["state"], "healthy");
    assert!(t.changes().is_empty());

    let at = behind(&b);
    let s = b.click(&[], json!({"away": false}));
    assert_eq!((&s["away"], s["state"].as_str()), (&off, Some("healthy")));
    assert_eq!((t.serves(), told(&b)), (json!({}), None));
    assert!(TcpStream::connect(at).is_err(), "still listening");
}

#[test]
fn it_needs_phone_access_and_goes_off_with_it() {
    let b = board_with(true, |_| {});
    let t = Tailscale::on(&b);
    assert_eq!(b.try_click(&[], json!({"away": true})).unwrap_err().0, 409);
    assert_eq!(b.try_click(&[], json!({"on": false, "away": true})).unwrap_err().0, 409);
    assert_eq!(b.click(&[], json!({"on": true, "away": true}))["away"]["state"], "healthy");
    let s = b.click(&[], json!({"on": false}));
    assert_eq!((s["on"].as_bool(), s["away"]["on"].as_bool(), t.serves()), (Some(false), Some(false), json!({})));
    assert_eq!(b.click(&[], json!({"on": true}))["away"]["on"], false);
}

#[test]
fn an_unsigned_board_never_runs_tailscale() {
    let b = board_with(false, |_| {});
    let t = Tailscale::on(&b);
    b.click(&[], json!({"on": true}));
    assert_eq!(b.try_click(&[], json!({"away": true})).unwrap_err().0, 409);
    // Not even on a signed one's data.
    b.app.db.set_setting("phones_away", Some("1")).unwrap();
    b.app.db.set_setting("phones_away_url", Some("https://studio.tail0000.ts.net:8444")).unwrap();
    assert_eq!(look(&b), json!({"on": false, "state": "off", "why": null, "url": null}));
    b.click(&[], json!({"away": false}));
    b.click(&[], json!({"on": false}));
    assert!(t.calls().is_empty());
}

#[test]
fn what_others_serve_stays_as_it_is() {
    let b = released();
    let t = Tailscale::on(&b);
    let theirs = json!({
        "TCP": {"443": {"HTTPS": true}, "8444": {"TCPForward": "127.0.0.1:22"}, "8445": {"HTTPS": true}},
        "Web": {
            format!("{HOST}:443"): {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3000"}}},
            format!("{HOST}:8445"): {"Handlers": {"/docs": {"Path": "/srv/docs"}}},
        },
        "AllowFunnel": {format!("{HOST}:443"): true},
    });
    t.change(|v| v["serve"] = theirs.clone());
    assert_eq!(b.click(&[], json!({"away": true}))["away"]["url"], format!("https://{HOST}:8446"));
    b.click(&[], json!({"away": false}));
    assert_eq!(t.serves(), theirs);

    // Someone puts their own thing where ours was: it's theirs now, and phones learn another port.
    b.click(&[], json!({"away": true}));
    t.change(|v| v["serve"]["Web"][format!("{HOST}:8446")]["Handlers"]["/"] = json!({"Proxy": "http://127.0.0.1:5000"}));
    assert_eq!(look(&b)["url"], format!("https://{HOST}:8447"));
    b.click(&[], json!({"away": false}));
    assert_eq!((proxy(&t, 8446), proxy(&t, 8447)), (json!("http://127.0.0.1:5000"), Value::Null));
}

#[test]
fn it_says_why_tailscale_is_down_and_the_local_network_goes_on() {
    let b = released();
    let t = Tailscale::on(&b);
    let good = t.read();
    let is_down = |says: &str| {
        let s = b.click(&[], json!({"away": true}));
        assert_eq!((s["away"]["on"].as_bool(), s["away"]["state"].as_str(), &s["away"]["url"]), (Some(true), Some("down"), &Value::Null), "{says}");
        assert!(s["away"]["why"].as_str().unwrap().contains(says), "{}", s["away"]);
        assert_eq!((s["state"].as_str(), &s["why"]), (Some("healthy"), &Value::Null));
        assert!(TcpStream::connect(b.real("https://192.168.1.20:8443")).is_ok());
    };
    let bad: [(&str, fn(&mut Value)); 4] = [
        ("signed out", |v| v["status"]["BackendState"] = json!("NeedsLogin")),
        ("HTTPS is off", |v| v["status"]["CertDomains"] = Value::Null),
        ("isn't running", |v| v["status"] = Value::Null),
        ("which addresses", |v| v["serve"] = json!("?")),
    ];
    for (says, change) in bad {
        t.change(change);
        is_down(says);
        assert!(t.changes().is_empty(), "{says}");
        t.write(&good);
    }
    *b.mac.tailscale.lock().unwrap() = None;
    is_down("isn't installed");
    *b.mac.tailscale.lock().unwrap() = Some(t.command());
    t.change(|v| v["refuses"] = json!(true));
    is_down("didn't take");
    t.write(&good);
    t.change(|v| v["slow"] = json!(60));
    let start = std::time::Instant::now();
    is_down("in time");
    assert!(start.elapsed() < Duration::from_secs(15), "{:?}", start.elapsed());

    // It comes back by itself.
    t.write(&good);
    assert_eq!(look(&b)["state"], "healthy");
}

#[test]
fn phones_keep_the_address_while_its_down_and_over_a_restart() {
    // Saved on disk, unlike the other tests' boards.
    let disk = tempfile::tempdir().unwrap();
    let app = || App::new(Config::for_tests(disk.path()), false).unwrap();
    let b = start(app(), true, tempfile::tempdir().unwrap());
    let t = Tailscale::on(&b);
    let url = b.click(&[], json!({"on": true, "away": true}))["away"]["url"].as_str().map(String::from);
    let good = t.read();
    t.change(|v| v["status"]["BackendState"] = json!("Stopped"));
    let s = look(&b);
    assert_eq!((s["state"].as_str(), s["url"].as_str(), told(&b)), (Some("down"), url.as_deref(), url.clone()));

    // Stopping closes the port, leaves Tailscale alone and takes back nothing phones were told.
    t.write(&good);
    t.calls();
    let at = behind(&b);
    b.app.stop();
    phone_away::watch(b.app.clone());
    phone_listen::apply(&b.app);
    look(&b);
    assert!(TcpStream::connect(at).is_err(), "still listening");
    assert_eq!((told(&b), t.serves(), t.calls().len()), (url.clone(), good["serve"].clone(), 0));

    // The next start says the address before Tailscale was asked, and has it lead to the new port.
    let again = start(app(), true, tempfile::tempdir().unwrap());
    *again.mac.tailscale.lock().unwrap() = Some(t.command());
    phone_listen::apply(&again.app);
    assert_eq!(told(&again), url);
    assert_eq!(again.state()["away"]["state"], "down");
    let s = look(&again);
    assert_eq!((s["state"].as_str(), s["url"].as_str()), (Some("healthy"), url.as_deref()));
    assert_eq!(proxy(&t, 8444), format!("http://{}", behind(&again)));
    assert_eq!(t.serves()["Web"].as_object().unwrap().len(), 1);
    again.click(&[], json!({"away": false}));
    assert_eq!(t.serves(), json!({}));
}

#[test]
fn turned_off_while_tailscale_is_down_its_removed_later() {
    let b = released();
    let t = Tailscale::on(&b);
    b.click(&[], json!({"away": true}));
    let at = behind(&b);
    let good = t.read();
    t.change(|v| v["status"]["BackendState"] = json!("Stopped"));
    let s = b.click(&[], json!({"away": false}))["away"].clone();
    assert_eq!((s["on"].as_bool(), s["state"].as_str(), &s["url"]), (Some(false), Some("off"), &Value::Null));
    assert!(s["why"].as_str().unwrap().contains("disconnected"), "{s}");
    assert!(TcpStream::connect(at).is_err(), "still listening");
    assert_eq!(told(&b), None);

    // Another account's name: ours isn't there to remove, and isn't forgotten.
    t.write(&good);
    t.change(|v| v["status"]["Self"]["DNSName"] = json!("studio.other0000.ts.net."));
    t.changes();
    assert_eq!(look(&b)["why"], Value::Null);
    assert!(t.changes().is_empty());

    t.write(&good);
    assert_eq!(look(&b)["why"], Value::Null);
    assert_eq!(t.serves(), json!({}));
}

#[test]
fn funnel_never_stays_on_our_port() {
    let b = released();
    let t = Tailscale::on(&b);
    b.click(&[], json!({"away": true}));
    let funnel = |v: &mut Value| v["serve"]["AllowFunnel"] = json!({format!("{HOST}:8444"): true});
    t.change(funnel);
    assert_eq!(look(&b)["state"], "healthy");
    assert_eq!((t.serves()["AllowFunnel"].clone(), t.serves()["Web"].is_object()), (Value::Null, true));

    t.change(funnel);
    t.change(|v| v["keeps_funnel"] = json!(true));
    let s = look(&b);
    assert_eq!(s["state"], "down");
    assert!(s["why"].as_str().unwrap().contains("Funnel"), "{s}");
    assert_eq!(t.serves(), json!({}));
}

/// `r` as `tailscale serve` passes it on.
fn passed_on(mut r: Request, from: &str) -> Request {
    r.headers.insert("x-forwarded-for", from.parse().unwrap());
    r
}

#[test]
fn a_paired_phone_gets_in_from_the_tailnet_only() {
    let b = released();
    let _t = Tailscale::on(&b);
    let near = Paired::on(&b, "secure_enclave");
    b.click(&[], json!({"away": true}));
    let p = Paired { at: behind(&b), cert: None, ..near };
    const ME: &str = "/tasks/api/phone/mac";
    let me = || p.request("GET", ME, Value::Null, false);
    let (status, answer) = p.send("GET", ME, &passed_on(me(), "100.101.102.103"));
    assert_eq!(status, 200, "{answer}");

    refused(p.get(ME), 403, "not_allowed");
    for from in ["203.0.113.9", "192.168.1.5", "127.0.0.1", "100.101.102.103, 203.0.113.9", "who"] {
        refused(p.send("GET", ME, &passed_on(me(), from)), 403, "not_allowed");
    }
    let mut funnel = passed_on(me(), "100.101.102.103");
    funnel.headers.insert("tailscale-funnel-request", "?1".parse().unwrap());
    refused(p.send("GET", ME, &funnel), 403, "not_allowed");

    // The checks are the local network's, and bad tries count against the device they came from.
    let unsigned = |from: &str| passed_on(Request { headers: HeaderMap::new(), body: String::new() }, from);
    for _ in 0..20 {
        refused(p.send("GET", ME, &unsigned("100.101.102.104")), 401, "unsigned");
    }
    refused(p.send("GET", ME, &unsigned("100.101.102.104")), 429, "slow_down");
    assert_eq!(p.send("GET", ME, &passed_on(me(), "fd7a:115c:a1e0::9")).0, 200);

    // Removed, it's out here too.
    b.click(&[&p.id, "remove"], json!({}));
    refused(p.send("GET", ME, &passed_on(me(), "100.101.102.103")), 401, "unpaired");
}

#[test]
fn a_paired_phone_hears_the_address_over_the_connection_it_has() {
    const EVENTS: &str = "/tasks/api/phone/events";
    let b = released();
    let _t = Tailscale::on(&b);
    let p = Paired::on(&b, "secure_enclave");
    let app = b.app.clone();
    std::thread::spawn(move || phone_events::run(app));
    let hears = |body: Value, says: String| {
        let mut events = p.open("GET", EVENTS, Some(&p.request("GET", EVENTS, Value::Null, false)));
        events.event("hello");
        events.text.clear();
        b.click(&[], body);
        assert!(events.until(&format!("\"away_url\":{says}")), "{}", events.text);
    };
    hears(json!({"away": true}), format!("\"https://{HOST}:8444\""));
    hears(json!({"away": false}), "null".into());
    b.app.stop();
}

//! Phone access end to end: a Mac made up for the test (`Machine`), and a phone that signs and pins
//! the certificate as the app does. Reaching it over Tailscale is in `phones/away.rs`.

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, SocketAddr, TcpListener, TcpStream};
#[cfg(unix)]
use std::os::fd::RawFd;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::http::{HeaderMap, HeaderName};
use base64::engine::general_purpose::URL_SAFE_NO_PAD as B64;
use base64::Engine;
use p256::ecdsa::signature::Signer as _;
use p256::ecdsa::{Signature, SigningKey};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use taskboardd::api;
use taskboardd::app::App;
use taskboardd::apporigin::Trust;
use taskboardd::config::Config;
use taskboardd::phone_listen::{self, Ad, Advert, Machine, Network, PAIR};
use taskboardd::phone_net::here;
use taskboardd::phone_pair::{self, Outcome, Wait};
use taskboardd::phone_sign::{Code, Head, KeyType, PublicKey, Signed, Signer};
use taskboardd::util::{advance_clock, now_ts, reset_clock};
use taskboardd::{fields, midna, p, phone_events, phones, reports};

mod away;

// ------------------------------------------------------------------ a Mac

/// Listens on localhost whatever address it's asked for, and remembers what it was asked.
#[derive(Default)]
struct FakeMac {
    networks: Mutex<Vec<Network>>,
    asked: Mutex<Vec<SocketAddr>>,
    real: Mutex<HashMap<IpAddr, SocketAddr>>,
    blocked: AtomicBool,
    no_bonjour: AtomicBool,
    taken: Mutex<Vec<u16>>,
    ads: Mutex<Vec<Advert>>,
    tailscale: Mutex<Option<PathBuf>>,
}

struct FakeAd;

impl Ad for FakeAd {
    #[cfg(unix)]
    fn fd(&self) -> RawFd {
        -1
    }
    fn check(&mut self) -> Result<(), String> {
        Ok(())
    }
}

impl Machine for FakeMac {
    fn name(&self) -> String {
        "Studio".into()
    }
    fn networks(&self) -> Vec<Network> {
        self.networks.lock().unwrap().clone()
    }
    fn main_address(&self) -> Option<IpAddr> {
        None
    }
    fn bind(&self, at: SocketAddr) -> std::io::Result<TcpListener> {
        self.asked.lock().unwrap().push(at);
        if self.taken.lock().unwrap().contains(&at.port()) {
            return Err(ErrorKind::AddrInUse.into());
        }
        let l = TcpListener::bind("127.0.0.1:0")?;
        self.real.lock().unwrap().insert(at.ip(), l.local_addr()?);
        Ok(l)
    }
    fn blocked(&self) -> bool {
        self.blocked.load(Ordering::Relaxed)
    }
    fn advertise(&self, ad: &Advert) -> Result<Box<dyn Ad>, String> {
        if self.no_bonjour.load(Ordering::Relaxed) {
            return Err("it refused (-65570)".into());
        }
        self.ads.lock().unwrap().push(ad.clone());
        Ok(Box::new(FakeAd))
    }
    fn tailscale(&self) -> Option<PathBuf> {
        self.tailscale.lock().unwrap().clone()
    }
}

struct Board {
    app: Arc<App>,
    mac: Arc<FakeMac>,
    _dir: tempfile::TempDir,
}

fn on(interface: &str, index: u32, ip: &str) -> Network {
    Network { interface: interface.into(), index, ip: ip.parse().unwrap() }
}

fn board_with(team_signed: bool, change: impl FnOnce(&mut Config)) -> Board {
    let dir = tempfile::tempdir().unwrap();
    let mut cfg = Config::for_tests(dir.path());
    change(&mut cfg);
    start(App::for_tests(cfg), team_signed, dir)
}

fn start(app: Arc<App>, team_signed: bool, dir: tempfile::TempDir) -> Board {
    app.app_origin.set(Trust { requirement: None, runtime: team_signed, token: !team_signed, installed: None, app_key: None }).unwrap();
    let mac = Arc::new(FakeMac::default());
    *mac.networks.lock().unwrap() = vec![on("en0", 4, "192.168.1.20")];
    app.phone_access.use_machine(mac.clone());
    Board { app, mac, _dir: dir }
}

/// A released board with phone access on.
fn released() -> Board {
    let b = board_with(true, |_| {});
    b.click(&[], json!({"on": true}));
    b
}

impl Board {
    /// What the owner does in Taskboard's settings.
    fn try_click(&self, path: &[&str], body: Value) -> Result<Value, (u16, String)> {
        phones::post(&self.app, path, &body, true).map_err(|e| (e.status, e.message))
    }
    fn click(&self, path: &[&str], body: Value) -> Value {
        self.try_click(path, body).unwrap()
    }
    fn state(&self) -> Value {
        phones::state(&self.app).unwrap()
    }
    /// Shows a new link and gives its parts.
    fn link(&self) -> HashMap<String, String> {
        let link = self.click(&["pair"], json!({}))["link"].as_str().unwrap().to_string();
        let query = link.strip_prefix("taskboard-pair://v1?").unwrap();
        query.split('&').map(|p| p.split_once('=').unwrap()).map(|(k, v)| (k.into(), v.replace("%3A", ":").replace("%2F", "/"))).collect()
    }
    /// Where the made-up address in `url` really listens.
    fn real(&self, url: &str) -> SocketAddr {
        let at = url.split("://").nth(1).unwrap().replace("localhost", "127.0.0.1");
        self.mac.real.lock().unwrap()[&at.parse::<SocketAddr>().unwrap().ip()]
    }
    fn ask(&self, phone: &Phone, code: &str) -> Result<Wait, Code> {
        let mac = self.app.phone_access.mac_id().unwrap();
        self.ask_with(&phone.pairing(&mac, code))
    }
    fn ask_with(&self, r: &Request) -> Result<Wait, Code> {
        phone_pair::ask(&self.app, &r.headers, "POST", PAIR, r.body.as_bytes())
    }
    fn paired(&self) -> i64 {
        self.app.db.count("SELECT COUNT(*) FROM phones", p![]).unwrap()
    }
}

// ------------------------------------------------------------------ a phone

struct Phone {
    request: SigningKey,
    face: SigningKey,
    kind: &'static str,
}

struct Request {
    headers: HeaderMap,
    body: String,
}

fn random<const N: usize>() -> [u8; N] {
    std::array::from_fn(|_| rand::random())
}

fn public(k: &SigningKey) -> String {
    B64.encode(k.verifying_key().to_encoded_point(false).as_bytes())
}

impl Phone {
    fn new(kind: &'static str) -> Phone {
        let key = || SigningKey::from_slice(&random::<32>()).unwrap();
        Phone { request: key(), face: key(), kind }
    }

    fn pairing(&self, mac: &str, code: &str) -> Request {
        self.pairing_at(mac, code, (now_ts() * 1000.0) as i64)
    }

    fn pairing_at(&self, mac: &str, code: &str, time: i64) -> Request {
        let key = |k: &SigningKey| json!({"type": self.kind, "public": public(k)});
        let body = json!({"code": code, "name": "Alex's iPhone", "model": "iPhone18,1", "request_key": key(&self.request), "face_key": key(&self.face)});
        self.signed(mac, body.to_string(), time)
    }

    fn signed(&self, mac: &str, body: String, time: i64) -> Request {
        self.sign("pair", mac, ("POST", PAIR), body, time, true)
    }

    fn sign(&self, id: &str, mac: &str, (method, target): (&str, &str), body: String, time: i64, with_face: bool) -> Request {
        let head = Head { phone: id.into(), time, nonce: B64.encode(random::<16>()), signature: [0; 64], face: None };
        let what = Signed { mac, method, target, body: body.as_bytes() };
        let sign = |k: &SigningKey, s: Signer| -> String {
            let sig: Signature = k.sign(what.lines(s, &head).as_bytes());
            B64.encode(sig.to_bytes())
        };
        let mut headers = vec![
            ("x-phone-api", "1".to_string()),
            ("x-phone-id", head.phone.clone()),
            ("x-phone-time", time.to_string()),
            ("x-phone-nonce", head.nonce.clone()),
            ("x-phone-signature", sign(&self.request, Signer::Request)),
        ];
        if with_face {
            headers.push(("x-phone-face-signature", sign(&self.face, Signer::Face)));
        }
        let headers = headers.into_iter().map(|(k, v)| (HeaderName::from_static(k), v.parse().unwrap())).collect();
        Request { headers, body }
    }
}

/// A phone the owner paired, and how it reaches its Mac.
struct Paired {
    phone: Phone,
    id: String,
    mac: String,
    at: SocketAddr,
    cert: Option<String>,
}

impl Paired {
    fn on(b: &Board, kind: &'static str) -> Paired {
        let (phone, link) = (Phone::new(kind), b.link());
        let wait = b.ask(&phone, &link["code"]).unwrap();
        b.click(&["pair", &wait.pairing, "confirm"], json!({}));
        let Outcome::Paired(id) = wait.outcome.borrow().clone() else { panic!("not paired") };
        Paired { phone, id, mac: link["mac"].clone(), at: b.real(&link["url"]), cert: link.get("cert").cloned() }
    }

    fn request(&self, method: &str, path: &str, body: Value, face: bool) -> Request {
        let body = match body {
            Value::Null => String::new(),
            mut body => {
                static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(1);
                let n = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                body["request_id"] = json!(format!("0b9d1f0e-5a53-4c4e-9f0e-{n:0>12}"));
                body.to_string()
            }
        };
        self.phone.sign(&self.id, &self.mac, (method, path), body, (now_ts() * 1000.0) as i64, face)
    }

    fn open(&self, method: &str, path: &str, r: Option<&Request>) -> Call {
        Call::send(self.at, self.cert.as_deref(), method, path, r).unwrap()
    }

    fn send(&self, method: &str, path: &str, r: &Request) -> (u16, Value) {
        parts(&self.open(method, path, Some(r)).rest())
    }

    fn get(&self, path: &str) -> (u16, Value) {
        self.send("GET", path, &self.request("GET", path, Value::Null, false))
    }

    fn post(&self, path: &str, body: Value) -> (u16, Value) {
        self.send("POST", path, &self.request("POST", path, body, false))
    }

    fn post_with_face(&self, path: &str, body: Value) -> (u16, Value) {
        self.send("POST", path, &self.request("POST", path, body, true))
    }
}

/// An answer's status and JSON.
fn parts(answer: &str) -> (u16, Value) {
    let (head, body) = answer.split_once("\r\n\r\n").unwrap_or_else(|| panic!("no answer: {answer:?}"));
    (head.split(' ').nth(1).unwrap().parse().unwrap(), serde_json::from_str(body).unwrap_or(Value::Null))
}

fn refused(answer: (u16, Value), status: u16, code: &str) {
    assert_eq!((answer.0, answer.1["code"].as_str()), (status, Some(code)), "{}", answer.1);
}

/// Trusts the one certificate whose fingerprint the pairing link carried.
#[derive(Debug)]
struct Pinned(String);

impl rustls::client::danger::ServerCertVerifier for Pinned {
    fn verify_server_cert(
        &self,
        cert: &rustls::pki_types::CertificateDer<'_>,
        _: &[rustls::pki_types::CertificateDer<'_>],
        _: &rustls::pki_types::ServerName<'_>,
        _: &[u8],
        _: rustls::pki_types::UnixTime,
    ) -> Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        match B64.encode(Sha256::digest(cert)) == self.0 {
            true => Ok(rustls::client::danger::ServerCertVerified::assertion()),
            false => Err(rustls::Error::General("another certificate".into())),
        }
    }
    fn verify_tls12_signature(&self, _: &[u8], _: &rustls::pki_types::CertificateDer<'_>, _: &rustls::DigitallySignedStruct) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Err(rustls::Error::General("TLS 1.2".into()))
    }
    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &rustls::pki_types::CertificateDer<'_>,
        dss: &rustls::DigitallySignedStruct,
    ) -> Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        rustls::crypto::verify_tls13_signature(message, cert, dss, &rustls::crypto::ring::default_provider().signature_verification_algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        vec![rustls::SignatureScheme::ECDSA_NISTP256_SHA256]
    }
}

trait Wire: Read + Write {}
impl<T: Read + Write> Wire for T {}

/// One request over the network, and its answer as it comes.
struct Call {
    wire: Box<dyn Wire>,
    text: String,
}

impl Call {
    fn send(at: SocketAddr, cert: Option<&str>, method: &str, path: &str, r: Option<&Request>) -> std::io::Result<Call> {
        Call::send_saying(at, cert, method, path, r, r.map_or(0, |r| r.body.len()))
    }

    /// Says its body is `length` bytes, whatever it sends.
    fn send_saying(at: SocketAddr, cert: Option<&str>, method: &str, path: &str, r: Option<&Request>, length: usize) -> std::io::Result<Call> {
        let tcp = TcpStream::connect(at)?;
        tcp.set_read_timeout(Some(Duration::from_secs(10)))?;
        let mut wire: Box<dyn Wire> = match cert {
            None => Box::new(tcp),
            Some(pin) => {
                let config = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
                    .with_safe_default_protocol_versions()
                    .unwrap()
                    .dangerous()
                    .with_custom_certificate_verifier(Arc::new(Pinned(pin.into())))
                    .with_no_client_auth();
                let name = rustls::pki_types::ServerName::try_from("192.168.1.20").unwrap();
                Box::new(rustls::StreamOwned::new(rustls::ClientConnection::new(Arc::new(config), name).unwrap(), tcp))
            }
        };
        let mut head = format!("{method} {path} HTTP/1.1\r\nhost: mac\r\nconnection: close\r\n");
        for (k, v) in r.iter().flat_map(|r| &r.headers) {
            head += &format!("{k}: {}\r\n", v.to_str().unwrap());
        }
        let body = r.map_or("", |r| &r.body);
        // In one piece: a refusal doesn't wait for the body, and Windows drops an answer it hasn't read when
        // more arrives at a closed connection.
        wire.write_all(format!("{head}content-length: {length}\r\n\r\n{body}").as_bytes())?;
        wire.flush()?;
        Ok(Call { wire, text: String::new() })
    }

    /// Reads until `what` was said; false when the answer ended first.
    fn until(&mut self, what: &str) -> bool {
        let mut buf = [0u8; 4096];
        while !self.text.contains(what) {
            match self.wire.read(&mut buf) {
                Ok(n) if n > 0 => self.text += &String::from_utf8_lossy(&buf[..n]),
                _ => return false,
            }
        }
        true
    }

    fn rest(mut self) -> String {
        self.until("\u{0}never");
        self.text
    }

    fn event(&mut self, name: &str) -> Value {
        assert!(self.until(&format!("event: {name}\n")), "no {name} in {}", self.text);
        let at = self.text.find(&format!("event: {name}\n")).unwrap();
        while !self.text[at..].contains("\n\n") {
            assert!(self.until("\u{0}") || self.text[at..].contains("\n\n"), "{}", self.text);
        }
        let data = self.text[at..].lines().nth(1).unwrap();
        serde_json::from_str(data.strip_prefix("data: ").unwrap()).unwrap()
    }
}

// ------------------------------------------------------------------ pairing

#[test]
fn a_phone_pairs_over_the_network_once_the_owner_confirms() {
    let b = released();
    let link = b.link();
    assert_eq!((link["name"].as_str(), link["url"].as_str()), ("Studio", b.state()["url"].as_str().unwrap()));
    assert!(link["url"].starts_with("https://192.168.1.20:"), "{link:?}");
    let phone = Phone::new("secure_enclave");
    let mut call = Call::send(b.real(&link["url"]), Some(&link["cert"]), "POST", PAIR, Some(&phone.pairing(&link["mac"], &link["code"]))).unwrap();
    let waiting = call.event("waiting");
    assert!(call.text.starts_with("HTTP/1.1 200"), "{}", call.text);
    assert!(call.text.contains(&format!("x-taskboard-mac: {}", link["mac"])), "{}", call.text);

    // Nothing is saved until the owner says yes, and the Mac shows what the phone does.
    assert_eq!(b.paired(), 0);
    let pending = b.state()["pending"].clone();
    assert_eq!((&pending["pairing"], &pending["check"], &pending["expires_at"]), (&waiting["pairing"], &waiting["check"], &waiting["expires_at"]));
    assert_eq!((&pending["name"], &pending["key_type"]), (&json!("Alex's iPhone"), &json!("secure_enclave")));
    assert!(!b.state().to_string().contains(&link["code"]));

    let after = b.click(&["pair", pending["pairing"].as_str().unwrap(), "confirm"], json!({}));
    let paired = call.event("paired");
    assert_eq!(after["pending"], Value::Null);
    assert_eq!(after["phones"][0]["id"], paired["phone"]["id"]);
    assert_eq!(after["phones"][0]["key_type"], "secure_enclave");
    assert_eq!((&paired["mac"]["id"], &paired["mac"]["local_url"]), (&json!(link["mac"]), &json!(link["url"])));
    assert_eq!(paired["alerts"], phones::all_alerts());
    let row = phones::find(&b.app, paired["phone"]["id"].as_str().unwrap()).unwrap().unwrap();
    assert_eq!((&row["request_key"], &row["face_key"]), (&json!(public(&phone.request)), &json!(public(&phone.face))));
}

#[test]
fn the_phone_port_has_nothing_but_pairing() {
    let b = released();
    let link = b.link();
    let at = b.real(&link["url"]);
    for (method, path, status, code) in [
        ("GET", "/tasks/api/state", "404", "not_listed"),
        ("POST", "/tasks/api/phones", "404", "not_listed"),
        ("POST", "/tasks/api/phones/pair", "404", "not_listed"),
        ("GET", "/", "404", "not_listed"),
        ("GET", PAIR, "405", "wrong_method"),
        ("POST", PAIR, "401", "unsigned"),
    ] {
        let got = Call::send(at, Some(&link["cert"]), method, path, None).unwrap().rest();
        assert!(got.starts_with(&format!("HTTP/1.1 {status}")) && got.contains(code), "{method} {path}: {got}");
        assert!(got.contains("x-taskboard-mac: mac_"), "{got}");
    }
    let big = Phone::new("secure_enclave").signed(&link["mac"], "x".repeat(256 * 1024 + 1), 1_790_000_000_000);
    let got = Call::send(at, Some(&link["cert"]), "POST", PAIR, Some(&big)).unwrap().rest();
    assert!(got.contains("too_big"), "{got}");
    // Plain HTTP and another Mac's certificate get nowhere.
    assert!(!Call::send(at, None, "GET", "/", None).unwrap().rest().contains("HTTP/1.1"));
    assert!(Call::send(at, Some("pqyq1_iOnSPX-WOWFBwHri5j758zoIxKkpqkh5scnao"), "GET", "/", None).is_err());
}

#[test]
fn a_refusal_ends_the_connection() {
    let b = board_with(false, |_| {});
    b.click(&[], json!({"on": true}));
    let mut tcp = TcpStream::connect(b.real(b.state()["url"].as_str().unwrap())).unwrap();
    tcp.set_read_timeout(Some(Duration::from_secs(5))).unwrap();
    tcp.write_all(b"GET / HTTP/1.1\r\nhost: mac\r\n\r\n").unwrap();
    let mut got = String::new();
    tcp.read_to_string(&mut got).expect("it stayed open");
    assert!(got.contains("not_listed"), "{got}");
}

#[test]
fn only_the_app_adds_a_phone() {
    let b = released();
    let code = &b.link()["code"];
    let wait = b.ask(&Phone::new("secure_enclave"), code).unwrap();
    for path in [vec![], vec!["pair"], vec!["pair", &wait.pairing, "confirm"], vec!["pair", &wait.pairing, "decline"], vec!["ph_1", "remove"]] {
        assert_eq!(phones::post(&b.app, &path, &json!({}), false).unwrap_err().status, 403, "{path:?}");
    }
    assert_eq!(*wait.outcome.borrow(), Outcome::Waiting);
    assert_eq!(b.paired(), 0);
}

#[test]
fn a_code_is_for_one_phone() {
    let b = released();
    let link = b.link();
    let (one, two) = (Phone::new("secure_enclave"), Phone::new("secure_enclave"));
    assert_eq!(b.ask(&one, "tmwHR7PqZkq--hn5K4KCQi8dzlUv9UGbIKYpSo0vLWE").unwrap_err(), Code::BadCode);
    let first = b.ask(&one, &link["code"]).unwrap();
    assert_eq!(b.ask(&two, &link["code"]).unwrap_err(), Code::BadCode);

    // The same phone asking again after a dropped connection is still the same pairing.
    let again = b.ask(&one, &link["code"]).unwrap();
    assert_eq!((&again.pairing, &again.check), (&first.pairing, &first.check));
    b.click(&["pair", &first.pairing, "confirm"], json!({}));
    let Outcome::Paired(id) = b.ask(&one, &link["code"]).unwrap().outcome.borrow().clone() else { panic!("not paired") };
    assert_eq!(b.paired(), 1);
    assert_eq!(b.ask(&two, &link["code"]).unwrap_err(), Code::BadCode);

    // Once removed, the code doesn't bring it back.
    b.click(&[&id, "remove"], json!({}));
    assert_eq!(b.ask(&one, &link["code"]).unwrap_err(), Code::BadCode);
}

#[test]
fn a_new_link_ends_the_one_before() {
    let b = released();
    let old = b.link();
    let phone = Phone::new("secure_enclave");
    let wait = b.ask(&phone, &old["code"]).unwrap();
    let unused = b.link();
    assert_eq!(*wait.outcome.borrow(), Outcome::Expired);
    b.link();
    for code in [&old["code"], &unused["code"]] {
        assert_eq!(b.ask(&phone, code).unwrap_err(), Code::BadCode);
    }
    assert_eq!(b.try_click(&["pair", &wait.pairing, "confirm"], json!({})).unwrap_err().0, 409);
    assert_eq!(b.paired(), 0);
}

#[test]
fn codes_and_waiting_phones_run_out_after_five_minutes() {
    let b = released();
    let phone = Phone::new("secure_enclave");
    let link = b.link();
    advance_clock(299.0);
    let wait = b.ask(&phone, &link["code"]).unwrap();
    // The owner has five minutes from when the phone asked.
    advance_clock(299.0);
    assert_eq!(b.state()["pending"]["pairing"], json!(wait.pairing));
    advance_clock(2.0);
    assert_eq!(b.try_click(&["pair", &wait.pairing, "confirm"], json!({})).unwrap_err().0, 409);
    assert_eq!(*wait.outcome.borrow(), Outcome::Expired);
    assert_eq!(b.state()["pending"], Value::Null);
    let unused = b.link();
    advance_clock(301.0);
    assert_eq!(b.ask(&phone, &unused["code"]).unwrap_err(), Code::BadCode);
    reset_clock();
}

#[test]
fn a_phone_that_was_turned_down_hears_it() {
    let b = released();
    let link = b.link();
    let phone = Phone::new("secure_enclave");
    let mut call = Call::send(b.real(&link["url"]), Some(&link["cert"]), "POST", PAIR, Some(&phone.pairing(&link["mac"], &link["code"]))).unwrap();
    let waiting = call.event("waiting");
    b.click(&["pair", waiting["pairing"].as_str().unwrap(), "decline"], json!({}));
    assert_eq!(call.event("refused"), json!({"code": "declined", "error": "This iPhone was turned down on Studio."}));
    assert_eq!(b.paired(), 0);
    assert_eq!(b.try_click(&["pair", waiting["pairing"].as_str().unwrap(), "confirm"], json!({})).unwrap_err().0, 409);
}

#[test]
fn a_pairing_request_that_doesnt_check_out_is_refused() {
    let b = released();
    let link = b.link();
    let (mac, code) = (&link["mac"], &link["code"]);
    let phone = Phone::new("secure_enclave");
    let now = (now_ts() * 1000.0) as i64;

    let mut changed = phone.pairing(mac, code);
    changed.body = changed.body.replace("Alex", "Alec");
    assert_eq!(b.ask_with(&changed).unwrap_err(), Code::BadSignature);
    assert_eq!(b.ask_with(&phone.pairing("mac_Jt4kVb2NxE8s", code)).unwrap_err(), Code::BadSignature);
    let mut one_key = phone.pairing(mac, code);
    one_key.headers.insert("x-phone-face-signature", one_key.headers["x-phone-signature"].clone());
    assert_eq!(b.ask_with(&one_key).unwrap_err(), Code::BadSignature);
    let mut no_face = phone.pairing(mac, code);
    no_face.headers.remove("x-phone-face-signature");
    assert_eq!(b.ask_with(&no_face).unwrap_err(), Code::Unsigned);
    for off in [-70_000, 70_000] {
        assert!(matches!(b.ask_with(&phone.pairing_at(mac, code, now + off)).unwrap_err(), Code::Clock(_)));
    }
    assert_eq!(b.ask(&Phone::new("software"), code).unwrap_err(), Code::SoftwareKey);

    let body: Value = serde_json::from_str(&phone.pairing(mac, code).body).unwrap();
    for (key, value) in [("name", json!("")), ("name", json!("a".repeat(61))), ("name", json!("a\u{202e}b")), ("extra", json!(1)), ("face_key", body["request_key"].clone())] {
        let mut body = body.clone();
        body[key] = value;
        let refused = b.ask_with(&phone.signed(mac, body.to_string(), now)).unwrap_err();
        assert!(matches!(refused, Code::BadRequest(_)), "{key}: {refused:?}");
    }

    // None of those used the code up, and a request counts once.
    let good = phone.pairing(mac, code);
    b.ask_with(&good).unwrap();
    assert_eq!(b.ask_with(&good).unwrap_err(), Code::Replayed);
}

#[test]
fn a_phone_that_pairs_again_replaces_itself() {
    let b = released();
    let phone = Phone::new("secure_enclave");
    let mut ids = vec![];
    for _ in 0..2 {
        let wait = b.ask(&phone, &b.link()["code"]).unwrap();
        b.click(&["pair", &wait.pairing, "confirm"], json!({}));
        ids.push(b.state()["phones"][0]["id"].clone());
    }
    assert_eq!(b.paired(), 1);
    assert_ne!(ids[0], ids[1]);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_removed_phones_stream_closes_at_once() {
    let b = released();
    let wait = b.ask(&Phone::new("secure_enclave"), &b.link()["code"]).unwrap();
    b.click(&["pair", &wait.pairing, "confirm"], json!({}));
    let id = b.state()["phones"][0]["id"].as_str().unwrap().to_string();
    let stream = phone_events::respond(b.app.clone(), id.clone(), None).await.unwrap();
    let after = b.click(&[&id, "remove"], json!({}));
    assert_eq!(after["phones"], json!([]));
    let all = tokio::time::timeout(Duration::from_secs(5), axum::body::to_bytes(stream.into_body(), 1 << 20)).await.expect("it stayed open").unwrap();
    assert!(String::from_utf8_lossy(&all).contains("event: removed"));
    assert_eq!(b.try_click(&[&id, "remove"], json!({})).unwrap_err().0, 404);
}

#[test]
fn the_contracts_check_number_and_links() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/phone-api/pairing.json");
    let f: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let body: Value = serde_json::from_str(f["request"]["body"].as_str().unwrap()).unwrap();
    let key = |k: &str| PublicKey { kind: KeyType::SecureEnclave, public: body[k]["public"].as_str().unwrap().into() };
    let asked = phone_pair::Asked { name: "".into(), model: "".into(), request: key("request_key"), face: key("face_key") };
    assert_eq!(phone_pair::check_number(body["code"].as_str().unwrap(), &asked), f["check"].as_str().unwrap());
    for l in f["links"].as_array().unwrap() {
        let s = |k: &str| l[k].as_str().unwrap();
        assert_eq!(phone_pair::link(s("mac"), s("name"), s("url"), l["cert"].as_str(), s("code")), s("link"));
    }
}

// ------------------------------------------------------------------ what a paired phone may do

impl Board {
    /// A goal with one planned task, both by their ids.
    fn work(&self) -> (i64, i64) {
        let repo = self.app.cfg.data.join("webapp");
        std::fs::create_dir_all(&repo).unwrap();
        self.app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
        let add = |path: &str, body: Value| api::dispatch(&self.app, "POST", path, &HashMap::new(), &body).unwrap()["id"].as_i64().unwrap();
        let goal = add("/goals", json!({"name": "Login", "project": "webapp"}));
        (goal, add("/tasks", json!({"title": "Add login", "project": "webapp", "goal_id": goal})))
    }

    fn log(&self, task: i64) -> Vec<String> {
        self.app.db.q("SELECT who || ': ' || text AS said FROM events WHERE task_id = ? ORDER BY id", p![task]).unwrap().iter().map(|r| r["said"].as_str().unwrap().into()).collect()
    }
}

#[test]
fn a_phone_acts_as_the_owner_and_the_log_names_it() {
    let b = released();
    let (goal, task) = b.work();
    let p = Paired::on(&b, "secure_enclave");
    let start = format!("/tasks/api/tasks/{task}/start");
    refused(p.post(&start, json!({"mode": "new"})), 403, "needs_face_id");
    assert!(!b.log(task).iter().any(|l| l.contains("Started")), "{:?}", b.log(task));
    let (status, said) = p.post_with_face(&start, json!({"mode": "new"}));
    assert_eq!(status, 200, "{said}");
    assert!(b.log(task).iter().any(|l| l.contains("from Alex's iPhone")), "{:?}", b.log(task));

    // Stopping work, or pausing the goal, takes no Face ID; running the goal does.
    let footer = api::dispatch(&b.app, "POST", "/tasks", &HashMap::new(), &json!({"title": "Footer", "project": "webapp"})).unwrap()["id"].as_i64().unwrap();
    let cwd = b.app.cfg.data.join("webapp").to_string_lossy().to_string();
    midna::sync(&b.app, &[json!({"id": "s1", "name": "Footer", "agent": "claude", "cwd": cwd, "status": {"state": "working"}})], &[]).unwrap();
    let take = json!({"event": "tb.take", "session": "s1", "claude_session": "c-s1", "cwd": "", "task": format!("T{footer}")});
    reports::handle(&b.app, crate::est::fill(take), false).unwrap();
    let (status, said) = p.post("/tasks/api/tasks/stop", json!({"refs": [format!("T{footer}")]}));
    assert_eq!(status, 200, "{said}");
    assert!(b.log(footer).iter().any(|l| l.starts_with("Sam from Alex's iPhone: Stopping")), "{:?}", b.log(footer));
    let (status, said) = p.post(&format!("/tasks/api/goals/{goal}"), json!({"paused": true}));
    assert_eq!(status, 200, "{said}");
    refused(p.post(&format!("/tasks/api/goals/{goal}"), json!({"paused": false})), 403, "needs_face_id");
    refused(p.post(&format!("/tasks/api/goals/{goal}/run"), json!({})), 403, "needs_face_id");
    let (status, said) = p.post_with_face(&format!("/tasks/api/goals/{goal}/run"), json!({}));
    assert_eq!(status, 200, "{said}");

    // The same start on the Mac's own API, right after, is still nobody's.
    let e = api::dispatch(&b.app, "POST", &format!("/tasks/{task}/start"), &HashMap::new(), &json!({"mode": "queue"})).unwrap_err();
    assert_eq!(e.status, 403);
    assert!(b.state()["phones"][0]["last_seen"].is_string(), "{}", b.state());
}

#[test]
fn a_phone_reads_attached_files_by_their_id_only() {
    let b = released();
    let (goal, _) = b.work();
    let p = Paired::on(&b, "secure_enclave");
    let attach = |name: &str, len: u64| {
        let at = b.app.cfg.data.join(name);
        std::fs::write(&at, "<b>the plan</b>").unwrap();
        std::fs::File::options().write(true).open(&at).unwrap().set_len(len).unwrap();
        b.app.db.insert("attachments", fields!["goal_id" => goal, "kind" => "doc", "title" => name, "url" => at.to_string_lossy()]).unwrap()
    };
    let (small, big) = (attach("plan.html", 15), attach("big.html", 50 * 1024 * 1024 + 1));
    let path = format!("/tasks/files/{small}");
    let answer = p.open("GET", &path, Some(&p.request("GET", &path, Value::Null, false))).rest();
    assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("<b>the plan</b>"), "{answer}");
    // As text, and never kept by the phone's cache.
    assert!(answer.contains("content-type: text/plain") && answer.contains("cache-control: no-store"), "{answer}");
    refused(p.get(&format!("/tasks/files/{big}")), 413, "too_big");
    refused(p.get("/tasks/files/999"), 404, "not_found");
    refused(p.get("/tasks/files/..%2Fboard.db"), 404, "not_listed");
}

impl Paired {
    /// The request that sends `body` as request `n`, and its path.
    fn file(&self, n: u32, name: &str, body: &str) -> (String, Request) {
        let sum: String = Sha256::digest(body).iter().map(|b| format!("{b:02x}")).collect();
        let path = format!("/tasks/api/phone/files?request_id=0b9d1f0e-5a53-4c4e-9f0e-9{n:0>11}&name={name}&sha256={sum}");
        let r = self.phone.sign(&self.id, &self.mac, ("POST", &path), body.into(), (now_ts() * 1000.0) as i64, false);
        (path, r)
    }
}

/// Everything saved under the folder phones' files go to.
fn saved(b: &Board) -> Vec<String> {
    fn all(dir: &std::path::Path, out: &mut Vec<String>) {
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() {
            match e.path() {
                p if p.is_dir() => all(&p, out),
                p => out.push(p.file_name().unwrap().to_string_lossy().into()),
            }
        }
    }
    let mut out = vec![];
    all(&b.app.cfg.data.join("phone-files"), &mut out);
    out
}

#[test]
fn a_phone_sends_a_file_whole_or_not_at_all() {
    let b = released();
    b.work();
    let p = Paired::on(&b, "secure_enclave");
    let send = |(path, r): (String, Request)| p.send("POST", &path, &r);

    // What it says it sends isn't what comes.
    let (path, mut r) = p.file(1, "Shop.jpg", "a picture");
    r.body = "a pictur".into();
    refused(p.send("POST", &path, &r), 400, "bad_request");
    // What was signed isn't what it says it sends.
    let (path, r) = (p.file(2, "Shop.jpg", "a picture").0, p.file(2, "Shop.jpg", "another").1);
    refused(p.send("POST", &path, &r), 401, "bad_signature");
    // It's refused by its length alone.
    let (path, r) = p.file(3, "Shop.jpg", "a picture");
    let long = Call::send_saying(p.at, p.cert.as_deref(), "POST", &path, Some(&r), 50 * 1024 * 1024 + 1).unwrap();
    refused(parts(&long.rest()), 413, "too_big");
    let (path, r) = p.file(4, "Shop.jpg", "a picture");
    let without_sum = path.split("&sha256").next().unwrap().to_string();
    assert_ne!(p.send("POST", &without_sum, &r).0, 200);
    assert_eq!(saved(&b), Vec::<String>::new());

    // The phone goes away halfway.
    let (path, r) = p.file(5, "Shop.jpg", "half a picture");
    let half = Call::send_saying(p.at, p.cert.as_deref(), "POST", &path, Some(&r), 1000).unwrap();
    let until = |done: &dyn Fn() -> bool| (0..100).any(|_| done() || { std::thread::sleep(Duration::from_millis(50)); false });
    assert!(until(&|| saved(&b).len() == 1), "it's saved as it comes");
    drop(half);
    assert!(until(&|| saved(&b).is_empty()), "{:?}", saved(&b));

    let (status, first) = send(p.file(6, "Shop%20front.jpg", "a picture"));
    assert_eq!((status, &first["file"]["name"], &first["file"]["bytes"]), (200, &json!("Shop front.jpg"), &json!(9)), "{first}");
    assert_eq!(saved(&b), ["Shop front.jpg"]);
    assert_eq!(send(p.file(6, "Shop%20front.jpg", "a picture")), (200, first.clone()), "sent again, it's the same file");
    refused(send(p.file(6, "Shop%20front.jpg", "another")), 409, "request_id_reused");
    assert_eq!(saved(&b), ["Shop front.jpg"]);

    let (status, idea) = p.post("/tasks/api/ideas", json!({"title": "A new front", "project": "webapp", "files": [first["file"]["id"]]}));
    assert_eq!(status, 200, "{idea}");
    let a = p.get(&format!("/tasks/api/phone/attachments?of={}", idea["ref"].as_str().unwrap())).1["items"][0].clone();
    let path = format!("/tasks/files/{}", a["id"]);
    let answer = p.open("GET", &path, Some(&p.request("GET", &path, Value::Null, false))).rest();
    assert!(answer.starts_with("HTTP/1.1 200") && answer.ends_with("a picture"), "{answer}");
}

#[test]
fn a_copied_or_changed_request_is_refused() {
    let b = released();
    let (goal, _) = b.work();
    let p = Paired::on(&b, "secure_enclave");
    let path = format!("/tasks/api/goals/{goal}");
    let pause = p.request("POST", &path, json!({"paused": true}), false);
    assert_eq!(p.send("POST", &path, &pause).0, 200);
    refused(p.send("POST", &path, &pause), 401, "replayed");

    let signed = |body: Value, face| p.request("POST", &path, body, face);
    let mut changed = signed(json!({"paused": true}), true);
    changed.body = changed.body.replace("true", "false");
    refused(p.send("POST", &path, &changed), 401, "bad_signature");
    // Signed for one goal, sent for another.
    refused(p.send("POST", "/tasks/api/goals/99", &signed(json!({"paused": true}), false)), 401, "bad_signature");
    let mut no_face_key = signed(json!({"paused": false}), true);
    no_face_key.headers.insert("x-phone-face-signature", no_face_key.headers["x-phone-signature"].clone());
    refused(p.send("POST", &path, &no_face_key), 403, "needs_face_id");
    let now = (now_ts() * 1000.0) as i64;
    let late = p.phone.sign(&p.id, &p.mac, ("GET", "/tasks/api/search?q=a"), String::new(), now - 70_000, false);
    let (status, said) = p.send("GET", "/tasks/api/search?q=a", &late);
    assert!((said["now"].as_i64().unwrap() - now).abs() < 30_000, "{said}");
    refused((status, said), 401, "clock");
    refused(p.get("/tasks/api/state"), 404, "not_listed");
    refused(p.get("/tasks/api/phones"), 404, "not_listed");
    refused(p.post_with_face("/tasks/api/phones/pair", json!({})), 404, "not_listed");
    refused(p.post(&path, json!({"paused": true, "title": "Mine"})), 400, "bad_request");
}

#[test]
fn a_removed_phone_gets_nothing() {
    let b = released();
    b.work();
    let (p, other) = (Paired::on(&b, "secure_enclave"), Paired::on(&b, "secure_enclave"));
    assert_eq!(p.get("/tasks/api/search?q=login").0, 200);
    let mut events = p.open("GET", "/tasks/api/phone/events", Some(&p.request("GET", "/tasks/api/phone/events", Value::Null, false)));
    assert!(events.until("event: "), "{}", events.text);
    assert!(events.text.starts_with("HTTP/1.1 200"), "{}", events.text);

    b.click(&[&p.id, "remove"], json!({}));
    assert!(events.rest().contains("event: removed"));
    refused(p.get("/tasks/api/search?q=login"), 401, "unpaired");
    refused(p.get("/tasks/api/phone/events"), 401, "unpaired");
    refused(p.post_with_face("/tasks/api/goals/1/run", json!({})), 401, "unpaired");
    assert_eq!(other.get("/tasks/api/search?q=login").0, 200);

    // A phone can take itself off, and only itself.
    let (status, said) = other.post("/tasks/api/phone/leave", json!({}));
    assert_eq!(status, 200, "{said}");
    assert_eq!(b.paired(), 0);
    refused(other.get("/tasks/api/search?q=login"), 401, "unpaired");
}

#[test]
fn a_device_on_the_network_can_only_ask_to_pair() {
    let b = released();
    let (goal, task) = b.work();
    let link = b.link();
    let stranger = Paired { phone: Phone::new("secure_enclave"), id: "ph_9sKd2LmXa0Qe".into(), mac: link["mac"].clone(), at: b.real(&link["url"]), cert: link.get("cert").cloned() };
    let before = b.log(task);
    for (method, path, body) in [
        ("GET", "/tasks/api/search?q=login".to_string(), Value::Null),
        ("GET", "/tasks/api/phone/events".into(), Value::Null),
        ("GET", "/tasks/api/phone/mac".into(), Value::Null),
        ("GET", "/tasks/files/1".into(), Value::Null),
        ("POST", format!("/tasks/api/goals/{goal}/run"), json!({})),
        ("POST", format!("/tasks/api/tasks/{task}/start"), json!({"mode": "new"})),
        ("POST", "/tasks/api/phone/leave".into(), json!({})),
    ] {
        refused(parts(&stranger.open(method, &path, None).rest()), 401, "unsigned");
        let answer = stranger.open(method, &path, Some(&stranger.request(method, &path, body, true))).rest();
        assert!(!answer.contains("Add login") && !answer.contains("webapp"), "{answer}");
        refused(parts(&answer), 401, "unpaired");
    }
    // Asking with a code it made up gets it nothing either, and the owner isn't even asked.
    let guess = stranger.phone.pairing(&link["mac"], &B64.encode(random::<32>()));
    let (status, said) = stranger.send("POST", PAIR, &guess);
    assert!(status >= 400 && said["code"] == "bad_code", "{status} {said}");
    assert_eq!((b.paired(), b.state()["pending"].clone(), b.log(task)), (0, Value::Null, before));
}

#[test]
fn a_signed_release_refuses_software_keys_on_every_request() {
    let b = board_with(false, |_| {});
    b.click(&[], json!({"on": true}));
    b.work();
    let p = Paired::on(&b, "software");
    assert_eq!(p.get("/tasks/api/search?q=login").0, 200);

    // The same phone in a release's database.
    let b = released();
    b.work();
    let p = Paired::on(&b, "secure_enclave");
    assert_eq!(p.get("/tasks/api/search?q=login").0, 200);
    for key in ["request_key_type", "face_key_type"] {
        b.app.db.x("UPDATE phones SET request_key_type = 'secure_enclave', face_key_type = 'secure_enclave'", p![]).unwrap();
        b.app.db.x(&format!("UPDATE phones SET {key} = 'software'"), p![]).unwrap();
        refused(p.get("/tasks/api/search?q=login"), 403, "software_key");
    }
}

#[test]
fn too_many_bad_requests_stop_an_address() {
    let b = released();
    b.work();
    let p = Paired::on(&b, "secure_enclave");
    // Asking for what isn't there, or without Face ID, isn't an attack.
    for _ in 0..25 {
        refused(p.get("/tasks/api/state"), 404, "not_listed");
    }
    let path = "/tasks/api/search?q=login";
    for _ in 0..20 {
        refused(parts(&p.open("GET", path, None).rest()), 401, "unsigned");
    }
    // Good requests from there wait too, and so does pairing.
    let answer = p.open("GET", path, Some(&p.request("GET", path, Value::Null, false))).rest();
    let wait = answer.lines().find_map(|l| l.strip_prefix("retry-after: ")).unwrap_or_else(|| panic!("{answer}"));
    assert!((1..=60).contains(&wait.parse::<u64>().unwrap()), "{wait}");
    refused(parts(&answer), 429, "slow_down");
    refused(parts(&p.open("POST", PAIR, None).rest()), 429, "slow_down");
}

// ------------------------------------------------------------------ the listener

#[test]
fn phone_access_is_off_until_its_turned_on() {
    let b = board_with(true, |_| {});
    phone_listen::apply(&b.app);
    let s = b.state();
    assert_eq!((&s["on"], &s["state"], &s["url"], &s["why"]), (&json!(false), &json!("off"), &Value::Null, &Value::Null));
    assert!(b.mac.asked.lock().unwrap().is_empty());
    assert_eq!(b.try_click(&["pair"], json!({})).unwrap_err().0, 409);
    assert!(b.app.phone_access.mac_id().is_none());
}

#[test]
fn a_release_listens_on_private_addresses_only() {
    let b = board_with(true, |_| {});
    *b.mac.networks.lock().unwrap() = vec![
        on("en0", 4, "203.0.113.9"),
        on("en0", 4, "2001:db8::9"),
        on("en0", 4, "fe80::9"),
        on("en5", 9, "169.254.3.3"),
        on("en1", 5, "100.101.102.103"),
        on("en1", 5, "fd7a:115c:a1e0::9"),
        on("en0", 4, "fd12:3456::9"),
        on("en0", 4, "192.168.1.20"),
    ];
    let s = b.click(&[], json!({"on": true}));
    let mut asked: Vec<String> = b.mac.asked.lock().unwrap().iter().map(|a| a.ip().to_string()).collect();
    asked.sort();
    assert_eq!(asked, ["169.254.3.3", "192.168.1.20", "fd12:3456::9"]);
    assert_eq!(b.mac.asked.lock().unwrap()[0].port(), 8443);
    assert_eq!(s["state"], "healthy");
    assert!(s["url"].as_str().unwrap().starts_with("https://192.168.1.20:"), "{s}");
    // One advert per interface, with what the phone needs to know its Mac.
    let ads = b.mac.ads.lock().unwrap().clone();
    assert_eq!(ads.iter().map(|a| a.index).collect::<Vec<_>>(), [9, 4]);
    assert_eq!(Some(ads[0].mac.clone()), b.app.phone_access.mac_id());
    assert_eq!(ads[0].cert, b.link()["cert"]);
}

#[test]
fn it_follows_the_network() {
    let b = released();
    let home = b.state()["url"].as_str().unwrap().to_string();
    let was = b.real(&home);
    *b.mac.networks.lock().unwrap() = vec![on("en0", 4, "203.0.113.9")];
    assert!(phone_listen::apply(&b.app));
    let s = b.state();
    assert_eq!((&s["on"], &s["state"], &s["url"]), (&json!(true), &json!("down"), &Value::Null));
    assert_eq!(s["why"], here("This Mac isn't on a local network."));
    assert!(TcpStream::connect(was).is_err(), "still listening on an address it left");
    assert_eq!(b.try_click(&["pair"], json!({})).unwrap_err(), (409, here("This Mac isn't on a local network.")));

    *b.mac.networks.lock().unwrap() = vec![on("en0", 4, "10.0.0.7")];
    assert!(!phone_listen::apply(&b.app));
    let s = b.state();
    assert_eq!(s["state"], "healthy");
    assert!(s["url"].as_str().unwrap().starts_with("https://10.0.0.7:"), "{s}");
    assert_eq!(b.app.phones.identity.lock().local_url.as_deref(), s["url"].as_str());
    // The port it had is the first it asks for.
    let port: u16 = home.rsplit(':').next().unwrap().parse().unwrap();
    assert_eq!(b.mac.asked.lock().unwrap().last().unwrap().port(), port);
}

#[test]
fn it_says_whats_wrong() {
    let b = released();
    b.mac.blocked.store(true, Ordering::Relaxed);
    assert!(phone_listen::apply(&b.app));
    let s = b.state();
    assert_eq!(s["state"], "down");
    assert!(s["why"].as_str().unwrap().contains("firewall"), "{s}");
    b.mac.blocked.store(false, Ordering::Relaxed);
    phone_listen::apply(&b.app);
    assert_eq!((&b.state()["state"], &b.state()["why"]), (&json!("healthy"), &Value::Null));

    // Bonjour refused: phones still connect, and the owner reads why they may lose the Mac later.
    let b = board_with(true, |_| {});
    b.mac.no_bonjour.store(true, Ordering::Relaxed);
    let s = b.click(&[], json!({"on": true}));
    assert_eq!(s["state"], "healthy");
    assert!(s["why"].as_str().unwrap().contains(if cfg!(windows) { "may not find this PC" } else if cfg!(target_os = "linux") { "may not find this computer" } else { "Local Network" }), "{s}");

    // A port of its own that's taken isn't swapped for another; without one, the next is tried.
    let b = board_with(true, |c| c.phones.port = Some(9000));
    *b.mac.taken.lock().unwrap() = vec![9000];
    let s = b.click(&[], json!({"on": true}));
    assert_eq!((&s["state"], &s["why"]), (&json!("down"), &json!("Another app is using port 9000.")));
    let b = board_with(true, |_| {});
    *b.mac.taken.lock().unwrap() = vec![8443];
    assert_eq!(b.click(&[], json!({"on": true}))["state"], "healthy");
}

#[test]
fn turning_it_off_ends_everything() {
    let b = released();
    let link = b.link();
    let at = b.real(&link["url"]);
    let phone = Phone::new("secure_enclave");
    let mut call = Call::send(at, Some(&link["cert"]), "POST", PAIR, Some(&phone.pairing(&link["mac"], &link["code"]))).unwrap();
    call.event("waiting");
    let s = b.click(&[], json!({"on": false}));
    assert_eq!((&s["on"], &s["state"], &s["url"], &s["pending"]), (&json!(false), &json!("off"), &Value::Null, &Value::Null));
    assert!(TcpStream::connect(at).is_err(), "still listening");
    assert!(!call.rest().contains("event: paired"));
    // Back on, it's the same Mac with the same certificate, and the old code is gone.
    b.click(&[], json!({"on": true}));
    let now = b.link();
    assert_eq!((&now["mac"], &now["cert"]), (&link["mac"], &link["cert"]));
    assert_eq!(b.ask(&phone, &link["code"]).unwrap_err(), Code::BadCode);
}

#[test]
fn an_unsigned_board_stays_on_localhost() {
    for https in [false, true] {
        let b = board_with(false, |c| c.phones.local_https = https);
        let s = b.click(&[], json!({"on": true}));
        assert!(b.mac.asked.lock().unwrap().iter().all(|a| a.ip().is_loopback()), "{:?}", b.mac.asked);
        assert!(b.mac.ads.lock().unwrap().is_empty());
        let link = b.link();
        assert_eq!(s["url"], json!(link["url"]));
        assert!(link["url"].starts_with(if https { "https://localhost:" } else { "http://localhost:" }), "{link:?}");
        assert_eq!(link.contains_key("cert"), https);
        // A simulator's keys are software ones.
        let phone = Phone::new("software");
        let mut call = Call::send(b.real(&link["url"]), link.get("cert").map(|c| c.as_str()), "POST", PAIR, Some(&phone.pairing(&link["mac"], &link["code"]))).unwrap();
        let waiting = call.event("waiting");
        b.click(&["pair", waiting["pairing"].as_str().unwrap(), "confirm"], json!({}));
        call.event("paired");
        assert_eq!(b.state()["phones"][0]["key_type"], "software");
    }
}

#[test]
fn a_setting_is_true_or_false() {
    let b = board_with(true, |_| {});
    for body in [json!({"on": "yes"}), json!({"away": 1})] {
        assert_eq!(b.try_click(&[], body).unwrap_err().0, 400);
    }
    assert_eq!(b.state()["on"], false);
}

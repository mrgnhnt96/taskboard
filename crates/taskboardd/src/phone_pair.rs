//! Pairing a phone (docs/PHONE-API.md, "Pairing"): the link the Mac shows, the phone's request that
//! uses its code, and the owner's yes or no in Taskboard.app. It lives in memory only, so a restart
//! ends every pairing under way. Nothing is saved until the owner confirms, which `phones::post` takes
//! from the signed app alone.

use std::collections::HashSet;
use std::sync::Arc;
use std::time::Duration;

use axum::body::{Body, Bytes};
use axum::http::{header, HeaderMap};
use axum::response::{IntoResponse, Response};
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use tokio::sync::watch;

use crate::app::App;
use crate::phone_events::{frame, KEEPALIVE, STILL_HERE};
use crate::phone_sign::{b64, fresh_id, same, Code, Head, KeyType, PublicKey, Signed, Signer};
use crate::util::{err, iso, now_ts, Result, RowExt};

/// How long a link's code can be used, and then how long the owner has to confirm, in seconds.
const CODE_LASTS: f64 = 300.0;
const CONFIRM_WITHIN: f64 = 300.0;
/// What the phone calls itself in `X-Phone-Id` before it has an id.
const PHONE: &str = "pair";
/// The longest name or model a phone may give.
const LONGEST: usize = 60;

/// What a phone asks to be paired as.
#[derive(Debug, Clone)]
pub struct Asked {
    pub name: String,
    pub model: String,
    pub request: PublicKey,
    pub face: PublicKey,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Outcome {
    Waiting,
    /// Confirmed, with the phone's new id.
    Paired(String),
    Declined,
    Expired,
}

struct Claim {
    id: String,
    asked: Asked,
    check: String,
    outcome: watch::Sender<Outcome>,
}

/// A code the Mac showed. The first phone that sends it claims it; after that it's no use to another.
struct Offer {
    code: String,
    /// When the code, or the wait for the owner once a phone claimed it, runs out.
    expires: f64,
    claim: Option<Claim>,
    nonces: HashSet<String>,
}

impl Offer {
    fn end(&self, outcome: Outcome) {
        if let Some(c) = self.claim.as_ref().filter(|c| *c.outcome.borrow() == Outcome::Waiting) {
            c.outcome.send_replace(outcome);
        }
    }

    fn waits(&self) -> bool {
        self.claim.as_ref().is_some_and(|c| *c.outcome.borrow() == Outcome::Waiting)
    }
}

#[derive(Default)]
pub struct Pairings(Mutex<Vec<Offer>>);

impl Pairings {
    /// The offers that haven't run out; the others are told so and dropped.
    fn live(&self) -> parking_lot::MutexGuard<'_, Vec<Offer>> {
        let mut all = self.0.lock();
        let now = now_ts();
        all.retain(|o| {
            let live = now < o.expires;
            if !live {
                o.end(Outcome::Expired);
            }
            live
        });
        all
    }

    /// Ends every code and every phone still waiting: phone access was turned off.
    pub fn clear(&self) {
        self.0.lock().drain(..).for_each(|o| o.end(Outcome::Expired));
    }

    /// The phone waiting for the owner, for Taskboard's settings. Never the code.
    pub fn pending(&self) -> Value {
        let all = self.live();
        let Some((offer, c)) = all.iter().filter(|o| o.waits()).find_map(|o| o.claim.as_ref().map(|c| (o, c))) else {
            return Value::Null;
        };
        let software = [&c.asked.request, &c.asked.face].iter().any(|k| k.kind == KeyType::Software);
        let kind = if software { KeyType::Software } else { KeyType::SecureEnclave };
        json!({"pairing": c.id, "name": c.asked.name, "model": c.asked.model, "key_type": kind.as_str(), "check": c.check, "expires_at": iso(offer.expires)})
    }
}

/// The six digits both screens show: they match only when the phone and the Mac saw the same code and keys.
pub fn check_number(code: &str, asked: &Asked) -> String {
    let lines = ["taskboard-pair-check-v1", code, &asked.request.public, &asked.face.public].join("\n");
    let hash = Sha256::digest(lines.as_bytes());
    format!("{:06}", u32::from_be_bytes([hash[0], hash[1], hash[2], hash[3]]) % 1_000_000)
}

/// The link inside the QR code. `cert` is the certificate's fingerprint, for an https address.
pub fn link(mac: &str, name: &str, url: &str, cert: Option<&str>, code: &str) -> String {
    let safe = |s: &str| -> String {
        s.bytes()
            .map(|b| match b {
                b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => (b as char).to_string(),
                _ => format!("%{b:02X}"),
            })
            .collect()
    };
    let cert = cert.map(|c| format!("&cert={}", safe(c))).unwrap_or_default();
    format!("taskboard-pair://v1?mac={}&name={}&url={}{cert}&code={}", safe(mac), safe(name), safe(url), safe(code))
}

// ------------------------------------------------------------------ the Mac's side

/// `POST /phones/pair`: a new link, which ends the one before.
pub fn offer(app: &App) -> Result<Value> {
    use rand::RngCore;
    if !crate::phones::on(app)? {
        return err(409, "Turn phone access on first.");
    }
    let s = app.phone_access.status.lock().clone();
    let (Some(url), true, Some(id)) = (s.url, s.state.is_healthy(), app.phone_access.identity.lock().clone()) else {
        return err(409, s.why.unwrap_or_else(|| crate::phone_net::here("Phones can't reach this Mac right now.")));
    };
    let mut code = [0u8; 32];
    rand::rngs::OsRng.fill_bytes(&mut code);
    let code = b64(&code);
    let expires = now_ts() + CODE_LASTS;
    let cert = url.starts_with("https").then_some(id.fingerprint.as_str());
    let link = link(&id.mac, &app.phone_access.name(), &url, cert, &code);
    let mut all = app.phone_access.pairings.live();
    // A phone that already got its answer keeps it, so it can ask again after a dropped connection.
    all.retain(|o| {
        let answered = o.claim.is_some() && !o.waits();
        if !answered {
            o.end(Outcome::Expired);
        }
        answered
    });
    all.push(Offer { code, expires, claim: None, nonces: HashSet::new() });
    Ok(json!({"link": link, "expires_at": iso(expires)}))
}

/// The owner's yes. The phone is saved before it hears.
pub fn confirm(app: &App, pairing: &str) -> Result<()> {
    decide(app, pairing, |asked| Ok(Outcome::Paired(crate::phones::add(app, asked)?)))
}

pub fn decline(app: &App, pairing: &str) -> Result<()> {
    decide(app, pairing, |_| Ok(Outcome::Declined))
}

fn decide(app: &App, pairing: &str, outcome: impl FnOnce(&Asked) -> Result<Outcome>) -> Result<()> {
    let all = app.phone_access.pairings.live();
    let claim = all.iter().filter(|o| o.waits()).filter_map(|o| o.claim.as_ref()).find(|c| c.id == pairing);
    let Some(claim) = claim else {
        return err(409, "That iPhone isn't waiting to be paired anymore. Show a new code.");
    };
    let outcome = outcome(&claim.asked)?;
    claim.outcome.send_replace(outcome);
    Ok(())
}

// ------------------------------------------------------------------ the phone's side

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Request {
    code: String,
    name: String,
    model: String,
    request_key: PublicKey,
    face_key: PublicKey,
}

/// A name fit to show on the Mac: not empty, not long, and nothing that hides or reorders the text around it.
fn showable(s: &str) -> bool {
    let odd = |c: char| c.is_control() || matches!(c, '\u{200b}'..='\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{2069}' | '\u{feff}');
    !s.trim().is_empty() && s.chars().count() <= LONGEST && !s.chars().any(odd)
}

fn read(body: &[u8]) -> std::result::Result<(String, Asked), Code> {
    let bad = |why: &str| Err(Code::BadRequest(why.into()));
    let Ok(r) = serde_json::from_slice::<Request>(body) else {
        return bad("Pairing takes code, name, model, request_key and face_key.");
    };
    if !showable(&r.name) || !showable(&r.model) {
        return bad("The name and model are 1 to 60 characters.");
    }
    if !r.request_key.valid() || !r.face_key.valid() || r.request_key.public == r.face_key.public {
        return bad("The keys are two different P-256 public keys.");
    }
    Ok((r.code, Asked { name: r.name, model: r.model, request: r.request_key, face: r.face_key }))
}

/// Where a phone's pairing stands, and what tells it more.
#[derive(Debug)]
pub struct Wait {
    pub pairing: String,
    pub check: String,
    expires: f64,
    pub outcome: watch::Receiver<Outcome>,
}

/// Checks a phone's pairing request and ties the code to its keys. The same phone may ask again with
/// the same code to hear how it went.
pub fn ask(app: &App, headers: &HeaderMap, method: &str, target: &str, body: &[u8]) -> std::result::Result<Wait, Code> {
    let head = Head::read(headers)?;
    let (Some(face), PHONE) = (head.face, head.phone.as_str()) else { return Err(Code::Unsigned) };
    let mac = app.phone_access.mac_id().ok_or(Code::Failed)?;
    let (code, asked) = read(body)?;
    let software = [&asked.request, &asked.face].iter().any(|k| k.kind == KeyType::Software);
    if software && app.trust().released() {
        return Err(Code::SoftwareKey);
    }
    let signed = Signed { mac: &mac, method, target, body };
    if !asked.request.signed(&signed.lines(Signer::Request, &head), &head.signature) || !asked.face.signed(&signed.lines(Signer::Face, &head), &face) {
        return Err(Code::BadSignature);
    }
    let now = now_ts();
    if !head.in_window((now * 1000.0) as i64) {
        return Err(Code::Clock((now * 1000.0) as i64));
    }
    let mut all = app.phone_access.pairings.live();
    // Every code is compared, so the time taken says nothing about any of them.
    let found = all.iter().map(|o| same(&o.code, &code)).collect::<Vec<_>>().iter().position(|hit| *hit);
    let offer = &mut all[found.ok_or(Code::BadCode)?];
    if offer.claim.as_ref().is_some_and(|c| c.asked.request != asked.request || c.asked.face != asked.face) {
        return Err(Code::BadCode);
    }
    if !offer.nonces.insert(head.nonce) {
        return Err(Code::Replayed);
    }
    if offer.claim.is_none() {
        offer.expires = now + CONFIRM_WITHIN;
        let check = check_number(&code, &asked);
        app.info(format!("phones: {} asks to be paired", asked.name));
        offer.claim = Some(Claim { id: fresh_id("p_"), asked, check, outcome: watch::channel(Outcome::Waiting).0 });
    }
    let expires = offer.expires;
    let c = offer.claim.as_ref().ok_or(Code::Failed)?;
    if let Outcome::Paired(id) = &*c.outcome.borrow() {
        // Removed again since: this code doesn't bring it back.
        if crate::phones::find(app, id).map_err(|_| Code::Failed)?.is_none() {
            return Err(Code::BadCode);
        }
    }
    Ok(Wait { pairing: c.id.clone(), check: c.check.clone(), expires, outcome: c.outcome.subscribe() })
}

/// The event that ends the wait.
fn last_event(app: &App, outcome: &Outcome) -> Bytes {
    let mac = app.phone_access.name();
    let refused = |code: &str, error: String| frame(None, "refused", &json!({"code": code, "error": error}));
    let paired = |id: &str| -> Result<Option<Bytes>> {
        let Some(p) = crate::phones::find(app, id)? else { return Ok(None) };
        let alerts: Value = p.s("alerts").and_then(|a| serde_json::from_str(a).ok()).unwrap_or_else(crate::phones::all_alerts);
        Ok(Some(frame(None, "paired", &json!({"phone": {"id": id, "name": p.v("name")}, "mac": crate::phone_rows::mac(app)?, "alerts": alerts}))))
    };
    match outcome {
        Outcome::Paired(id) => match paired(id) {
            Ok(Some(b)) => b,
            Ok(None) => refused("declined", format!("This iPhone was turned down on {mac}.")),
            Err(e) => {
                app.info(format!("phones: {id} is paired but its answer failed: {e}"));
                // The phone asks again with the same code and gets it then.
                Bytes::new()
            }
        },
        Outcome::Declined => refused("declined", format!("This iPhone was turned down on {mac}.")),
        _ => refused("expired", format!("Nobody confirmed this iPhone on {mac} in time.")),
    }
}

/// The answer to an accepted pairing request: `waiting`, then how it went, then the end.
pub fn stream(app: Arc<App>, wait: Wait) -> Response {
    struct S {
        app: Arc<App>,
        wait: Wait,
        told: bool,
        over: bool,
    }
    let events = futures_util::stream::unfold(S { app, wait, told: false, over: false }, |mut s| async move {
        if s.over {
            return None;
        }
        let quiet = tokio::time::Instant::now() + KEEPALIVE;
        loop {
            let now = s.wait.outcome.borrow_and_update().clone();
            if now != Outcome::Waiting {
                s.over = true;
                let app = s.app.clone();
                let last = tokio::task::spawn_blocking(move || last_event(&app, &now)).await.unwrap_or_default();
                return Some((last, s));
            }
            if !s.told {
                s.told = true;
                let w = &s.wait;
                return Some((frame(None, "waiting", &json!({"pairing": w.pairing, "check": w.check, "expires_at": iso(w.expires)})), s));
            }
            // By the wall clock, looked at every second: a timer alone stands still while the Mac sleeps.
            if now_ts() >= s.wait.expires {
                drop(s.app.phone_access.pairings.live());
                if *s.wait.outcome.borrow() == Outcome::Waiting {
                    return None;
                }
                continue;
            }
            tokio::select! {
                _ = s.wait.outcome.changed() => {}
                _ = tokio::time::sleep(Duration::from_secs(1)) => {
                    if tokio::time::Instant::now() >= quiet {
                        return Some((Bytes::from_static(STILL_HERE), s));
                    }
                }
            }
        }
    });
    let body = futures_util::StreamExt::map(events, Ok::<_, std::convert::Infallible>);
    ([(header::CONTENT_TYPE, "text/event-stream"), (header::CACHE_CONTROL, "no-store")], Body::from_stream(body)).into_response()
}

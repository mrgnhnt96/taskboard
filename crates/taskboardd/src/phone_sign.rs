//! What a phone signs and how the daemon checks it (docs/PHONE-API.md, "Signing"): the headers, the
//! signed lines, the two P-256 keys, and the refusals with their codes. Nothing here knows about
//! routes, pairing or storage.

use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use p256::ecdsa::signature::Verifier;
use p256::ecdsa::{Signature, VerifyingKey};
use serde::Deserialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

/// The phone API's version, and the oldest one still spoken.
pub const API: i64 = 1;
pub const MIN_API: i64 = 1;
/// How far a request's time may be from the Mac's clock, either way.
pub const WINDOW_MS: i64 = 60_000;
/// The biggest body a phone may send.
pub const MAX_BODY: usize = 256 * 1024;

pub fn b64(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Base64url without padding, only when it holds exactly `N` bytes written the one canonical way.
fn exactly<const N: usize>(text: &str) -> Option<[u8; N]> {
    URL_SAFE_NO_PAD.decode(text).ok()?.try_into().ok()
}

/// A random id: `prefix` and 12 letters and digits.
pub fn fresh_id(prefix: &str) -> String {
    use rand::{distributions::Alphanumeric, rngs::OsRng, Rng};
    let tail: String = OsRng.sample_iter(&Alphanumeric).take(12).map(char::from).collect();
    format!("{prefix}{tail}")
}

/// Compares without stopping at the first difference.
pub fn same(a: &str, b: &str) -> bool {
    a.len() == b.len() && a.bytes().zip(b.bytes()).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

/// Where a phone says it keeps a key. Its word, not a proof.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum KeyType {
    SecureEnclave,
    Software,
}

impl KeyType {
    pub fn as_str(self) -> &'static str {
        match self {
            KeyType::SecureEnclave => "secure_enclave",
            KeyType::Software => "software",
        }
    }
}

/// One of a phone's public keys, as it sent it: 65 bytes, base64url.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PublicKey {
    #[serde(rename = "type")]
    pub kind: KeyType,
    pub public: String,
}

impl PublicKey {
    fn verifying(&self) -> Option<VerifyingKey> {
        let point: [u8; 65] = exactly(&self.public)?;
        VerifyingKey::from_sec1_bytes(&point).ok()
    }

    /// The key is a point on the curve.
    pub fn valid(&self) -> bool {
        self.verifying().is_some()
    }

    /// `signature` is this key's over `lines`. A high `s` counts: CryptoKit doesn't normalise it.
    pub fn signed(&self, lines: &str, signature: &[u8; 64]) -> bool {
        let (Some(key), Ok(sig)) = (self.verifying(), Signature::from_slice(signature)) else { return false };
        key.verify(lines.as_bytes(), &sig).is_ok()
    }
}

/// Which of the two keys signs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Signer {
    Request,
    Face,
}

/// The parts of a request that its signature covers, besides those in its headers.
#[derive(Debug, Clone, Copy)]
pub struct Signed<'a> {
    pub mac: &'a str,
    pub method: &'a str,
    /// Path and query exactly as sent.
    pub target: &'a str,
    pub body: &'a [u8],
}

impl Signed<'_> {
    pub fn lines(&self, signer: Signer, head: &Head) -> String {
        let body: String = Sha256::digest(self.body).iter().map(|b| format!("{b:02x}")).collect();
        self.lines_with(signer, head, &body)
    }

    /// The lines for a body whose SHA-256 is `body`, for one that isn't here yet.
    pub fn lines_with(&self, signer: Signer, head: &Head, body: &str) -> String {
        let first = match signer {
            Signer::Request => "taskboard-phone-v1",
            Signer::Face => "taskboard-phone-face-v1",
        };
        [first, self.mac, &head.phone, self.method, self.target, body, &head.time.to_string(), &head.nonce].join("\n")
    }
}

/// A request's signing headers.
#[derive(Debug, Clone)]
pub struct Head {
    pub phone: String,
    /// Milliseconds since 1970.
    pub time: i64,
    pub nonce: String,
    pub signature: [u8; 64],
    pub face: Option<[u8; 64]>,
}

/// A header's value when it's there exactly once.
fn once<'a>(headers: &'a HeaderMap, name: &str) -> Option<&'a str> {
    let mut all = headers.get_all(name).iter();
    let first = all.next()?;
    all.next().is_none().then(|| first.to_str().ok()).flatten()
}

impl Head {
    /// Reads the headers: the API version first (an app too old or new is told so even when the rest
    /// changed), then each one once and well formed.
    pub fn read(headers: &HeaderMap) -> Result<Head, Code> {
        Head::read_for(headers, MIN_API..=API)
    }

    /// `read`, for a Mac that speaks the versions `apis`.
    pub fn read_for(headers: &HeaderMap, apis: std::ops::RangeInclusive<i64>) -> Result<Head, Code> {
        let digits = |s: &str| (!s.is_empty() && s.len() <= 16 && s.bytes().all(|b| b.is_ascii_digit())).then(|| s.parse::<i64>().ok()).flatten();
        let api = once(headers, "x-phone-api").and_then(digits).ok_or(Code::Unsigned)?;
        if api < *apis.start() {
            return Err(Code::OldApp);
        }
        if api > *apis.end() {
            return Err(Code::OldMac);
        }
        let read = || {
            let phone = once(headers, "x-phone-id").filter(|p| (1..=64).contains(&p.len()) && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_'))?;
            // As the phone wrote it, so what's signed is what was sent.
            let time = once(headers, "x-phone-time").filter(|t| !t.starts_with('0')).and_then(digits)?;
            let nonce = once(headers, "x-phone-nonce").filter(|n| exactly::<16>(n).is_some())?;
            let signature = exactly(once(headers, "x-phone-signature")?)?;
            let face = match headers.contains_key("x-phone-face-signature") {
                true => Some(exactly(once(headers, "x-phone-face-signature")?)?),
                false => None,
            };
            Some(Head { phone: phone.into(), time, nonce: nonce.into(), signature, face })
        };
        read().ok_or(Code::Unsigned)
    }

    /// The request's time is close enough to `now_ms`, the Mac's clock.
    pub fn in_window(&self, now_ms: i64) -> bool {
        (self.time - now_ms).abs() <= WINDOW_MS
    }
}

/// Why a phone's request is refused, or what the board said no to.
#[derive(Debug, Clone, PartialEq)]
pub enum Code {
    BadRequest(String),
    Unsigned,
    Unpaired,
    BadSignature,
    /// The Mac's time, in milliseconds.
    Clock(i64),
    Replayed,
    SoftwareKey,
    BadCode,
    NotListed,
    WrongMethod,
    TooBig,
    OldApp,
    OldMac,
    NeedsFaceId,
    /// Too many bad attempts: how many seconds to wait.
    SlowDown(u64),
    NotAllowed,
    NotFound(String),
    Conflict(String),
    /// Who dealt with it, as a sentence.
    AlreadyHandled(String),
    /// The open backlog items like the new task: `ref` and `title`.
    BacklogMatch(Vec<Value>),
    RequestIdReused,
    /// With its status, 501 or 503.
    Unavailable(u16, String),
    Failed,
}

impl Code {
    pub fn status(&self) -> StatusCode {
        match self {
            Code::BadRequest(_) => StatusCode::BAD_REQUEST,
            Code::Unsigned | Code::Unpaired | Code::BadSignature | Code::Clock(_) | Code::Replayed => StatusCode::UNAUTHORIZED,
            Code::SoftwareKey | Code::BadCode | Code::NeedsFaceId | Code::NotAllowed => StatusCode::FORBIDDEN,
            Code::NotListed | Code::NotFound(_) => StatusCode::NOT_FOUND,
            Code::Conflict(_) | Code::AlreadyHandled(_) | Code::BacklogMatch(_) | Code::RequestIdReused => StatusCode::CONFLICT,
            Code::SlowDown(_) => StatusCode::TOO_MANY_REQUESTS,
            Code::Unavailable(status, _) => StatusCode::from_u16(*status).unwrap_or(StatusCode::SERVICE_UNAVAILABLE),
            Code::WrongMethod => StatusCode::METHOD_NOT_ALLOWED,
            Code::TooBig => StatusCode::PAYLOAD_TOO_LARGE,
            Code::OldApp | Code::OldMac => StatusCode::UPGRADE_REQUIRED,
            Code::Failed => StatusCode::INTERNAL_SERVER_ERROR,
        }
    }

    /// The answer's body. `mac` is the Mac's name.
    pub fn json(&self, mac: &str) -> Value {
        let (code, error) = match self {
            Code::BadRequest(why) => ("bad_request", why.clone()),
            Code::Unsigned => ("unsigned", "This request isn't signed.".into()),
            Code::Unpaired => ("unpaired", format!("This iPhone isn't paired with {mac}.")),
            Code::BadSignature => ("bad_signature", format!("{mac} couldn't check this request's signature.")),
            Code::Clock(_) => ("clock", format!("This iPhone's clock and {mac}'s are more than a minute apart.")),
            Code::Replayed => ("replayed", format!("{mac} already had this request.")),
            Code::SoftwareKey => ("software_key", format!("{mac} only pairs with a real iPhone.")),
            Code::BadCode => ("bad_code", "That code has expired. Show a new one on the Mac.".into()),
            Code::NotListed => ("not_listed", format!("{mac} doesn't have this.")),
            Code::WrongMethod => ("wrong_method", format!("{mac} doesn't take that kind of request here.")),
            Code::TooBig => ("too_big", "That's too long to send.".into()),
            Code::OldApp => ("old_app", format!("Update Taskboard on this iPhone to use {mac}.")),
            Code::OldMac => ("old_mac", format!("Update Taskboard on {mac}.")),
            Code::NeedsFaceId => ("needs_face_id", "This needs Face ID.".into()),
            Code::SlowDown(_) => ("slow_down", "Too many failed requests. Try again in a minute.".into()),
            Code::NotAllowed => ("not_allowed", "An iPhone can't do that.".into()),
            Code::NotFound(why) => ("not_found", why.clone()),
            Code::Conflict(why) => ("conflict", why.clone()),
            Code::AlreadyHandled(how) => ("already_handled", how.clone()),
            Code::BacklogMatch(_) => ("backlog_match", "The backlog already has something like this.".into()),
            Code::RequestIdReused => ("request_id_reused", "Something else was already sent as this request.".into()),
            Code::Unavailable(_, why) => ("unavailable", why.clone()),
            Code::Failed => ("failed", format!("Something went wrong on {mac}.")),
        };
        let mut v = json!({"error": error, "code": code});
        match self {
            Code::Clock(now) => v["now"] = json!(now),
            Code::BacklogMatch(like) => v["matches"] = json!(like),
            Code::OldApp | Code::OldMac => {
                v["api"] = json!(API);
                v["min_api"] = json!(MIN_API);
            }
            _ => {}
        }
        v
    }

    pub fn answer(&self, mac: &str) -> Response {
        let mut res = (self.status(), axum::Json(self.json(mac))).into_response();
        if let Code::SlowDown(secs) = self {
            res.headers_mut().insert(axum::http::header::RETRY_AFTER, HeaderValue::from(*secs));
        }
        res
    }
}

/// The header every answer to a phone names its Mac in.
pub fn name_mac(res: &mut Response, mac: &str) {
    if let Ok(v) = HeaderValue::from_str(mac) {
        res.headers_mut().insert(HeaderName::from_static("x-taskboard-mac"), v);
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn fixture(name: &str) -> Value {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/phone-api").join(name);
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    pub(crate) fn headers(v: &Value) -> HeaderMap {
        let pair = |(k, v): (&String, &Value)| (HeaderName::from_bytes(k.as_bytes()).unwrap(), HeaderValue::from_str(v.as_str().unwrap()).unwrap());
        v.as_object().unwrap().iter().map(pair).collect()
    }

    /// Every case in signing.json that's about headers, keys, signatures and time comes out as listed.
    #[test]
    fn the_contracts_signed_requests() {
        let f = fixture("signing.json");
        let now = f["now"].as_i64().unwrap();
        let key = |which: &str| PublicKey { kind: KeyType::SecureEnclave, public: f["keys"][which]["public"].as_str().unwrap().into() };
        let mut checked = 0;
        for c in f["cases"].as_array().unwrap() {
            let name = c["name"].as_str().unwrap();
            let want = c["code"].as_str();
            // Routes, fields, paired phones, key types and used nonces are other modules' checks, as is
            // a Mac with another range of versions.
            if matches!(want, Some("not_listed" | "wrong_method" | "bad_request" | "unpaired" | "software_key" | "replayed")) || c.get("mac_api").is_some() {
                continue;
            }
            checked += 1;
            let body = c["body"].as_str().unwrap_or("");
            let signed = Signed { mac: f["mac"].as_str().unwrap(), method: c["method"].as_str().unwrap(), target: c["target"].as_str().unwrap(), body: body.as_bytes() };
            let got = Head::read(&headers(&c["headers"])).and_then(|h| {
                if !key("request").signed(&signed.lines(Signer::Request, &h), &h.signature) {
                    return Err(Code::BadSignature);
                }
                if !h.in_window(now) {
                    return Err(Code::Clock(now));
                }
                Ok(h.face.map(|s| key("face").signed(&signed.lines(Signer::Face, &h), &s)))
            });
            match want {
                None => assert_ne!(got.unwrap(), Some(false), "{name}"),
                Some("needs_face_id") => assert_ne!(got.unwrap(), Some(true), "{name}"),
                Some(code) => assert_eq!(got.unwrap_err().json("Studio")["code"], code, "{name}"),
            }
        }
        assert!(checked >= 20, "{checked}");
    }

    #[test]
    fn a_header_sent_twice_or_badly_is_unsigned() {
        let good = headers(&fixture("pairing.json")["request"]["headers"]);
        assert!(Head::read(&good).is_ok());
        for name in ["x-phone-api", "x-phone-id", "x-phone-time", "x-phone-nonce", "x-phone-signature", "x-phone-face-signature"] {
            let mut twice = good.clone();
            twice.append(HeaderName::from_static(name), good[name].clone());
            assert_eq!(Head::read(&twice).unwrap_err(), Code::Unsigned, "{name} twice");
            let mut bad = good.clone();
            bad.insert(HeaderName::from_static(name), HeaderValue::from_static("not it!"));
            assert_eq!(Head::read(&bad).unwrap_err(), Code::Unsigned, "{name} malformed");
        }
        let mut padded = good.clone();
        padded.insert("x-phone-time", HeaderValue::from_static("01790000000000"));
        assert_eq!(Head::read(&padded).unwrap_err(), Code::Unsigned);
    }

    #[test]
    fn the_refusals_read_as_the_contract_has_them() {
        let listed = fixture("errors.json");
        let listed = listed.as_array().cloned().unwrap_or_else(|| listed["errors"].as_array().unwrap().clone());
        for code in [
            Code::Unsigned,
            Code::Unpaired,
            Code::BadSignature,
            Code::Clock(1790000000000),
            Code::Replayed,
            Code::SoftwareKey,
            Code::BadCode,
            Code::NotListed,
            Code::WrongMethod,
            Code::TooBig,
            Code::OldMac,
            Code::NeedsFaceId,
            Code::SlowDown(60),
            Code::NotAllowed,
            Code::Failed,
        ] {
            let mine = code.json("Studio");
            let theirs = listed.iter().find(|e| e["answer"]["code"] == mine["code"]).unwrap();
            assert_eq!(mine, theirs["answer"]);
            assert_eq!(code.status().as_u16() as i64, theirs["status"].as_i64().unwrap());
        }
    }
}

//! Apple's push service (APNs): the token key, and the HTTP/2 client that sends with it. What to send,
//! to which phone and when is `phone_push`'s.
//!
//! The key is one item in the login Keychain, put there by `taskboardd push-key <file.p8>` and read
//! when the first push needs it. It has no `Debug`, and nothing here puts it in an error or a log line.
//!
//! The client has a small runtime of its own, so a slow answer from Apple holds up the push thread alone.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::time::{Duration, Instant};

use axum::body::Body;
use base64::engine::general_purpose::STANDARD;
use base64::Engine;
use hyper::client::conn::http2::SendRequest;
use hyper_util::rt::{TokioExecutor, TokioIo};
use p256::ecdsa::signature::Signer;
use p256::ecdsa::{Signature, SigningKey};
use p256::pkcs8::{DecodePrivateKey, EncodePrivateKey};
use serde_json::{json, Value};
use tokio_rustls::rustls;

use crate::phone_sign::b64;

/// The iPhone app's bundle id.
pub const TOPIC: &str = "com.mrgnhnt.taskboard.ios";
/// The Apple team the app is signed with, which a push key belongs to unless `--team` says otherwise.
pub const TEAM: &str = "U2G2XV3688";
/// The Keychain item the key is kept in.
const SERVICE: &str = "taskboard-apns";

/// Apple refuses a provider token older than an hour, and a new one more often than every 20 minutes.
const TOKEN_FOR: Duration = Duration::from_secs(50 * 60);
const TIMEOUT: Duration = Duration::from_secs(20);
/// A connection unused for this long is made again: the network under it may have gone.
const IDLE_FOR: Duration = Duration::from_secs(300);

// ------------------------------------------------------------------ the key

/// A push key: Apple's ids for it, and the secret itself.
#[derive(Clone)]
pub struct Key {
    pub id: String,
    pub team: String,
    secret: SigningKey,
}

/// Apple's ids are ten capital letters and digits.
fn apple_id(s: &str) -> bool {
    s.len() == 10 && s.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit())
}

impl Key {
    /// From the text of the .p8 file Apple gives out.
    pub fn from_pem(pem: &str, id: &str, team: &str) -> Result<Key, String> {
        let secret = SigningKey::from_pkcs8_pem(pem.trim()).map_err(|_| "That file isn't a push key: Apple's is a .p8 file that starts with BEGIN PRIVATE KEY.")?;
        Key::new(secret, id, team)
    }

    fn new(secret: SigningKey, id: &str, team: &str) -> Result<Key, String> {
        for (what, v) in [("key", id), ("team", team)] {
            if !apple_id(v) {
                return Err(format!("{v:?} isn't a {what} id: Apple's are ten capital letters and digits."));
            }
        }
        Ok(Key { id: id.into(), team: team.into(), secret })
    }

    /// As the Keychain keeps it: the ids as the account, the secret on one line.
    fn stored(&self) -> Result<(String, String), String> {
        let der = self.secret.to_pkcs8_der().map_err(|_| "Couldn't read that key.")?;
        Ok((format!("{}.{}", self.id, self.team), STANDARD.encode(der.as_bytes())))
    }

    fn from_stored(account: &str, secret: &str) -> Result<Key, String> {
        let bad = if cfg!(windows) { "The push key in Credential Manager can't be read. Set it up again with taskboardd push-key." } else { "The push key in the Keychain can't be read. Set it up again with taskboardd push-key." };
        let (id, team) = account.split_once('.').ok_or(bad)?;
        let der = STANDARD.decode(secret).map_err(|_| bad)?;
        Key::new(SigningKey::from_pkcs8_der(&der).map_err(|_| bad)?, id, team)
    }

    /// The provider token Apple checks: who sends, signed at `iat`.
    fn token(&self, iat: i64) -> String {
        let head = b64(json!({"alg": "ES256", "kid": self.id}).to_string().as_bytes());
        let claims = b64(json!({"iss": self.team, "iat": iat}).to_string().as_bytes());
        let text = format!("{head}.{claims}");
        let sig: Signature = self.secret.sign(text.as_bytes());
        format!("{text}.{}", b64(&sig.to_bytes()))
    }

    pub fn same(&self, other: &Key) -> bool {
        self.id == other.id && self.team == other.team && self.secret == other.secret
    }
}

/// The key set up on this Mac, if there is one.
pub fn load() -> Result<Option<Key>, String> {
    crate::accounts::keychain_read(SERVICE)?.map(|(account, secret)| Key::from_stored(&account, &secret)).transpose()
}

/// The key id in the name Apple gives the file: `AuthKey_ABC123DEFG.p8`.
fn id_in_name(path: &Path) -> Option<String> {
    let name = path.file_stem()?.to_str()?;
    let id = name.rsplit_once("AuthKey_")?.1.get(..10)?;
    apple_id(id).then(|| id.to_string())
}

/// `taskboardd push-key <file>`: puts the key in the Keychain and says which one it is.
pub fn set_up(path: &Path, id: Option<&str>, team: Option<&str>) -> Result<String, String> {
    let id = match id {
        Some(id) => id.to_string(),
        None => id_in_name(path).ok_or("The file's name has no key id in it (AuthKey_ABC123DEFG.p8), so say it: --key-id ABC123DEFG.")?,
    };
    let pem = std::fs::read_to_string(path).map_err(|e| format!("Couldn't read {}: {e}", path.display()))?;
    let key = Key::from_pem(&pem, &id, team.unwrap_or(TEAM))?;
    let (account, secret) = key.stored()?;
    crate::accounts::keychain_set(SERVICE, &account, &secret)?;
    Ok(format!("Push key {} (team {}) is in {}. The board uses it within 10 minutes.", key.id, key.team, if cfg!(windows) { crate::accounts::KEYCHAIN } else { "the login Keychain" }))
}

/// `taskboardd push-key --forget`.
pub fn forget() -> &'static str {
    crate::accounts::keychain_delete(SERVICE);
    if cfg!(windows) {
        return "The push key is out of Credential Manager. The board stops sending within 10 minutes.";
    }
    "The push key is out of the Keychain. The board stops sending within 10 minutes."
}

// ------------------------------------------------------------------ sending

/// One push, for one phone.
pub struct Push {
    pub token: String,
    pub sandbox: bool,
    /// The key of what it's about; None for a background push.
    pub collapse: Option<String>,
    pub payload: Value,
}

impl Push {
    /// The headers that say what kind of push this is.
    pub fn headers(&self) -> Vec<(&'static str, String)> {
        let kind = if self.collapse.is_some() { ("alert", "10") } else { ("background", "5") };
        let mut h = vec![("apns-topic", TOPIC.to_string()), ("apns-push-type", kind.0.into()), ("apns-priority", kind.1.into())];
        h.extend(self.collapse.clone().map(|k| ("apns-collapse-id", k)));
        h
    }
}

/// What became of a push.
#[derive(Debug, Clone, PartialEq)]
pub enum Sent {
    Yes,
    /// The phone's token is no good any more: nothing sent to it arrives.
    BadToken(String),
    /// Apple doesn't take the key.
    BadKey(String),
    /// Apple won't ever take this one push.
    Never(String),
    /// Apple is busy, or asks for fewer: the same push can go later.
    Busy(String),
    /// Apple couldn't be reached.
    Offline(String),
}

/// What Apple's answer means. `reason` is its word for it.
fn outcome(status: u16, reason: &str) -> Sent {
    let said = if reason.is_empty() { format!("HTTP {status}") } else { format!("{status} {reason}") };
    match (status, reason) {
        (200, _) => Sent::Yes,
        (410, _) | (400, "BadDeviceToken" | "DeviceTokenNotForTopic" | "MissingDeviceToken") => Sent::BadToken(said),
        (401 | 403, _) => Sent::BadKey(said),
        (429, _) | (500.., _) => Sent::Busy(said),
        _ => Sent::Never(said),
    }
}

/// Where pushes go instead of Apple, for the tests.
#[derive(Clone)]
pub struct Stand {
    pub at: SocketAddr,
    pub roots: Arc<rustls::RootCertStore>,
}

struct Open {
    to: SendRequest<Body>,
    used: Instant,
}

/// The connection to Apple, one for each environment, kept while it's in use.
pub struct Client {
    rt: Option<tokio::runtime::Runtime>,
    tls: tokio_rustls::TlsConnector,
    stand: Option<Stand>,
    open: HashMap<bool, Open>,
    /// The key in use and its provider token, with when that was made.
    token: Option<(Key, String, Instant)>,
}

fn host(sandbox: bool) -> &'static str {
    if sandbox {
        "api.sandbox.push.apple.com"
    } else {
        "api.push.apple.com"
    }
}

impl Client {
    pub fn new(stand: Option<Stand>) -> Result<Client, String> {
        let roots = match &stand {
            Some(s) => s.roots.clone(),
            None => Arc::new(rustls::RootCertStore { roots: webpki_roots::TLS_SERVER_ROOTS.to_vec() }),
        };
        let mut tls = rustls::ClientConfig::builder_with_provider(Arc::new(rustls::crypto::ring::default_provider()))
            .with_safe_default_protocol_versions()
            .map_err(|e| e.to_string())?
            .with_root_certificates(roots)
            .with_no_client_auth();
        tls.alpn_protocols = vec![b"h2".to_vec()];
        let rt = tokio::runtime::Builder::new_multi_thread().worker_threads(1).thread_name("apns").enable_all().build().map_err(|e| e.to_string())?;
        Ok(Client { rt: Some(rt), tls: Arc::new(tls).into(), stand, open: HashMap::new(), token: None })
    }

    fn token(&mut self, key: &Key) -> String {
        if let Some((k, token, at)) = &self.token {
            if k.same(key) && at.elapsed() < TOKEN_FOR {
                return token.clone();
            }
        }
        let token = key.token(chrono::Utc::now().timestamp());
        self.token = Some((key.clone(), token.clone(), Instant::now()));
        token
    }

    /// Sends one push and waits for Apple's answer, `TIMEOUT` at most for each try.
    pub fn send(&mut self, key: &Key, push: &Push) -> Sent {
        let mut out = self.try_once(key, push);
        // The Mac slept or its clock moved: the token is older than it looks.
        if matches!(&out, Sent::BadKey(why) if why.ends_with("ExpiredProviderToken")) {
            self.token = None;
            out = self.try_once(key, push);
        }
        out
    }

    fn try_once(&mut self, key: &Key, push: &Push) -> Sent {
        let token = self.token(key);
        let Some(rt) = self.rt.take() else { return Sent::Offline("the push client is closed".into()) };
        let reused = self.open.get(&push.sandbox).is_some_and(|o| !o.to.is_closed() && o.used.elapsed() < IDLE_FOR);
        if !reused {
            self.open.remove(&push.sandbox);
        }
        let mut got = rt.block_on(self.exchange(&token, push));
        if got.is_err() && reused {
            // Apple closes a connection it's done with, and a network change leaves a dead one.
            self.open.remove(&push.sandbox);
            got = rt.block_on(self.exchange(&token, push));
        }
        self.rt = Some(rt);
        match got {
            Ok((status, reason)) => outcome(status, &reason),
            Err(why) => {
                self.open.remove(&push.sandbox);
                Sent::Offline(why)
            }
        }
    }

    async fn exchange(&mut self, token: &str, push: &Push) -> Result<(u16, String), String> {
        tokio::time::timeout(TIMEOUT, async {
            if !self.open.contains_key(&push.sandbox) {
                let to = self.connect(push.sandbox).await?;
                self.open.insert(push.sandbox, Open { to, used: Instant::now() });
            }
            let open = self.open.get_mut(&push.sandbox).expect("opened above");
            let mut req = hyper::Request::post(format!("https://{}/3/device/{}", host(push.sandbox), push.token)).header("authorization", format!("bearer {token}"));
            for (k, v) in push.headers() {
                req = req.header(k, v);
            }
            let req = req.body(Body::from(push.payload.to_string())).map_err(|e| e.to_string())?;
            open.to.ready().await.map_err(|e| e.to_string())?;
            let answer = open.to.send_request(req).await.map_err(|e| e.to_string())?;
            open.used = Instant::now();
            let status = answer.status().as_u16();
            let body = axum::body::to_bytes(Body::new(answer.into_body()), 16 * 1024).await.unwrap_or_default();
            let reason = serde_json::from_slice::<Value>(&body).ok().and_then(|v| v["reason"].as_str().map(str::to_string)).unwrap_or_default();
            Ok((status, reason))
        })
        .await
        .unwrap_or_else(|_| Err("Apple didn't answer in time".into()))
    }

    async fn connect(&self, sandbox: bool) -> Result<SendRequest<Body>, String> {
        let name = host(sandbox);
        let tcp = match &self.stand {
            Some(s) => tokio::net::TcpStream::connect(s.at).await,
            None => tokio::net::TcpStream::connect((name, 443)).await,
        };
        let tcp = tcp.map_err(|e| e.to_string())?;
        let _ = tcp.set_nodelay(true);
        let server = rustls::pki_types::ServerName::try_from(name).map_err(|e| e.to_string())?;
        let tls = self.tls.connect(server, tcp).await.map_err(|e| e.to_string())?;
        let (to, conn) = hyper::client::conn::http2::handshake(TokioExecutor::new(), TokioIo::new(tls)).await.map_err(|e| e.to_string())?;
        tokio::spawn(conn);
        Ok(to)
    }
}

impl Drop for Client {
    fn drop(&mut self) {
        if let Some(rt) = self.rt.take() {
            rt.shutdown_background();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use p256::ecdsa::signature::Verifier;
    use p256::pkcs8::LineEnding;

    fn pem() -> (SigningKey, String) {
        let key = SigningKey::random(&mut rand::rngs::OsRng);
        let pem = key.to_pkcs8_pem(LineEnding::LF).unwrap().to_string();
        (key, pem)
    }

    #[test]
    fn a_key_survives_the_keychain_and_signs_what_apple_checks() {
        let (secret, pem) = pem();
        let key = Key::from_pem(&pem, "ABC123DEFG", TEAM).unwrap();
        let (account, stored) = key.stored().unwrap();
        assert_eq!(account, format!("ABC123DEFG.{TEAM}"));
        assert!(!stored.chars().any(|c| c == '"' || c == '\\' || c.is_whitespace()), "one line `security` takes");
        let back = Key::from_stored(&account, &stored).unwrap();
        assert!(back.same(&key));

        let token = back.token(1_790_000_000);
        let parts: Vec<&str> = token.split('.').collect();
        let read = |s: &str| base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(s).unwrap();
        assert_eq!(serde_json::from_slice::<Value>(&read(parts[0])).unwrap(), json!({"alg": "ES256", "kid": "ABC123DEFG"}));
        assert_eq!(serde_json::from_slice::<Value>(&read(parts[1])).unwrap(), json!({"iss": TEAM, "iat": 1_790_000_000}));
        let sig = Signature::from_slice(&read(parts[2])).unwrap();
        secret.verifying_key().verify(format!("{}.{}", parts[0], parts[1]).as_bytes(), &sig).unwrap();
    }

    #[test]
    fn a_wrong_file_or_id_is_refused_without_showing_the_file() {
        let (_, pem) = pem();
        let said = Key::from_pem("-----BEGIN PRIVATE KEY-----\nc2VjcmV0\n-----END PRIVATE KEY-----", "ABC123DEFG", TEAM).err().unwrap();
        assert!(!said.contains("c2VjcmV0"), "{said}");
        assert!(Key::from_pem(&pem, "abc", TEAM).is_err());
        assert!(Key::from_pem(&pem, "ABC123DEFG", "U2").is_err());
    }

    #[test]
    fn the_key_id_comes_from_apples_file_name() {
        assert_eq!(id_in_name(Path::new("/x/AuthKey_ABC123DEFG.p8")).as_deref(), Some("ABC123DEFG"));
        assert_eq!(id_in_name(Path::new("Push | AuthKey_ABC123DEFG.p8")).as_deref(), Some("ABC123DEFG"));
        assert_eq!(id_in_name(Path::new("AuthKey_short.p8")), None);
        assert_eq!(id_in_name(Path::new("key.p8")), None);
    }

    #[test]
    fn apples_answers_are_told_apart() {
        assert_eq!(outcome(200, ""), Sent::Yes);
        assert!(matches!(outcome(410, "Unregistered"), Sent::BadToken(_)));
        assert!(matches!(outcome(400, "BadDeviceToken"), Sent::BadToken(_)));
        assert!(matches!(outcome(403, "InvalidProviderToken"), Sent::BadKey(_)));
        assert!(matches!(outcome(429, "TooManyRequests"), Sent::Busy(_)));
        assert!(matches!(outcome(503, "Shutdown"), Sent::Busy(_)));
        assert!(matches!(outcome(400, "PayloadEmpty"), Sent::Never(_)));
        assert!(matches!(outcome(413, "PayloadTooLarge"), Sent::Never(_)));
    }
}

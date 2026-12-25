//! Phone access to this Mac (docs/PHONE-API.md): the paired phones, and the main API's `/phones`
//! routes, whose posts count only as the owner's own clicks in Taskboard.app (`apporigin`). Off until
//! it's turned on there.
//!
//! The parts: who this Mac is (`phone_id`), what a phone signs (`phone_sign`), pairing (`phone_pair`),
//! the listener phones connect to (`phone_listen`, `phone_net`, `phone_bonjour`), the way in over
//! Tailscale (`phone_away`), what they let through (`phone_guard`), their open event streams
//! (`phone_events`, on `app.phones`), and notifications (`phone_push`, `phone_push_text`, `apns`).

use std::sync::{Arc, Weak};

use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::p;
use crate::phone_id::Identity;
use crate::phone_listen::{Guests, Listener, Machine, Poke, Status};
use crate::phone_pair::Pairings;
use crate::phone_sign::fresh_id;
use crate::util::{err, now_iso, ApiError, Result, Row, RowExt};

/// `push_token` and `push_env` are what the phone registered for notifications; `alerts` is the JSON of
/// its alert choices; the key types are what the phone declared, not a proof.
///
/// `phone_nonces` are the requests each phone already made (`phone_guard`).
pub const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS phones(
  id TEXT PRIMARY KEY, name TEXT NOT NULL, model TEXT,
  request_key TEXT NOT NULL UNIQUE, request_key_type TEXT NOT NULL,
  face_key TEXT NOT NULL, face_key_type TEXT NOT NULL,
  push_token TEXT, push_env TEXT, alerts TEXT NOT NULL,
  paired_at TEXT NOT NULL, last_seen TEXT);
CREATE TABLE IF NOT EXISTS phone_nonces(
  phone TEXT NOT NULL, nonce TEXT NOT NULL, time INTEGER NOT NULL, PRIMARY KEY(phone, nonce)) WITHOUT ROWID;
";

const ON: &str = "phones_on";

/// `[phones]` in config.toml.
#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
pub struct PhonesConfig {
    /// The port phones connect to; unset: the last one used, or a free one.
    pub port: Option<u16>,
    /// Without a team signature, serve HTTPS with the pinned certificate on localhost too, as on a
    /// network. A signed daemon always serves HTTPS.
    pub local_https: bool,
}

impl PhonesConfig {
    /// With `TASKBOARD_PHONE_PORT` and `TASKBOARD_PHONE_HTTPS` over it, for several boards side by side.
    pub fn with_env(mut self, env: impl Fn(&str) -> Option<String>) -> PhonesConfig {
        if let Some(port) = env("TASKBOARD_PHONE_PORT").and_then(|v| v.trim().parse().ok()) {
            self.port = Some(port);
        }
        if let Some(v) = env("TASKBOARD_PHONE_HTTPS") {
            self.local_https = matches!(v.as_str(), "1" | "true" | "on" | "yes");
        }
        self
    }
}

/// What phone access keeps in memory.
pub struct Phones {
    app: once_cell::sync::OnceCell<Weak<App>>,
    pub(crate) identity: Mutex<Option<Arc<Identity>>>,
    pub(crate) pairings: Pairings,
    pub(crate) listener: Mutex<Listener>,
    /// How the listener was at the last look; apart from it, so reading it never waits for one.
    pub(crate) status: Mutex<Status>,
    pub(crate) machine: Mutex<Arc<dyn Machine>>,
    pub(crate) wake: Poke,
    pub(crate) away: crate::phone_away::Away,
    /// The connections open now, whichever way they came in.
    pub(crate) guests: Arc<Guests>,
    /// Bad attempts by address.
    pub(crate) limit: crate::phone_guard::Limit,
    name: Mutex<String>,
}

impl Phones {
    pub fn new() -> Phones {
        Phones {
            app: Default::default(),
            identity: Default::default(),
            pairings: Default::default(),
            listener: Default::default(),
            status: Default::default(),
            machine: Mutex::new(Arc::new(crate::phone_net::ThisMac)),
            wake: Poke::new(),
            away: Default::default(),
            guests: Default::default(),
            limit: Default::default(),
            name: Default::default(),
        }
    }

    pub(crate) fn serve(&self, app: &Arc<App>) {
        let _ = self.app.set(Arc::downgrade(app));
    }

    pub(crate) fn app(&self) -> Weak<App> {
        self.app.get().cloned().unwrap_or_default()
    }

    /// Puts another Mac under the listener, for the tests.
    pub fn use_machine(&self, machine: Arc<dyn Machine>) {
        *self.machine.lock() = machine;
    }

    /// Something the listener depends on may have changed (the Mac woke): look again now.
    pub fn poke(&self) {
        self.wake.poke();
        self.away.wake.poke();
    }

    /// The Mac's name as phones show it.
    pub fn name(&self) -> String {
        let mut name = self.name.lock();
        if name.is_empty() {
            *name = self.machine.lock().clone().name();
        }
        name.clone()
    }

    pub(crate) fn refresh_name(&self) {
        let now = self.machine.lock().clone().name();
        *self.name.lock() = now;
    }

    /// The Mac id, once phone access has been on in this launch.
    pub fn mac_id(&self) -> Option<String> {
        self.identity.lock().as_ref().map(|i| i.mac.clone())
    }
}

impl Default for Phones {
    fn default() -> Self {
        Phones::new()
    }
}

// ------------------------------------------------------------------ the paired phones

pub fn on(app: &App) -> Result<bool> {
    Ok(app.db.get_setting(ON)?.as_deref() == Some("1"))
}

/// The alerts a phone starts with: all of them.
pub fn all_alerts() -> Value {
    json!({"question": true, "approve": true, "broken": true, "idle": true, "finished": true})
}

pub fn find(app: &App, id: &str) -> Result<Option<Row>> {
    app.db.q1("SELECT * FROM phones WHERE id = ?", p![id])
}

/// Saves a phone the owner just confirmed. One that pairs again with the same key takes the place of
/// its old self.
pub(crate) fn add(app: &App, asked: &crate::phone_pair::Asked) -> Result<String> {
    let old = app.db.q1("SELECT id FROM phones WHERE request_key = ?", p![asked.request.public.clone()])?;
    if let Some(old) = old {
        remove(app, &old.st("id"))?;
    }
    let (id, now) = (fresh_id("ph_"), now_iso());
    app.db.insert(
        "phones",
        vec![
            ("id", json!(id)),
            ("name", json!(asked.name)),
            ("model", json!(asked.model)),
            ("request_key", json!(asked.request.public)),
            ("request_key_type", json!(asked.request.kind.as_str())),
            ("face_key", json!(asked.face.public)),
            ("face_key_type", json!(asked.face.kind.as_str())),
            ("alerts", json!(all_alerts().to_string())),
            ("paired_at", json!(now)),
            ("last_seen", json!(now)),
        ],
    )?;
    app.info(format!("phones: paired {} ({id})", asked.name));
    Ok(id)
}

/// Ends a phone's access: its keys, push token and choices go, and its open streams close. False when
/// it wasn't paired. What it set to run stays set.
pub fn remove(app: &App, id: &str) -> Result<bool> {
    let gone = app.db.changed("DELETE FROM phones WHERE id = ?", p![id])? > 0;
    crate::phone_push::forget(app, id)?;
    app.phones.remove(id);
    app.db.x("DELETE FROM phone_nonces WHERE phone = ?", p![id])?;
    app.db.x("DELETE FROM phone_requests WHERE phone = ?", p![id])?;
    if gone {
        app.info(format!("phones: removed {id}"));
    }
    Ok(gone)
}

pub(crate) fn forget_all(app: &App) -> Result<()> {
    for phone in app.db.q("SELECT id FROM phones", p![])? {
        remove(app, &phone.st("id"))?;
    }
    Ok(())
}

// ------------------------------------------------------------------ the main API

/// `GET /phones`.
pub fn state(app: &App) -> Result<Value> {
    let software = crate::phone_sign::KeyType::Software.as_str();
    let phones: Vec<Value> = app
        .db
        .q("SELECT * FROM phones ORDER BY paired_at, id", p![])?
        .iter()
        .map(|p| {
            let kind = if p.s("request_key_type") == Some(software) { software } else { p.s("face_key_type").unwrap_or(software) };
            json!({"id": p.v("id"), "name": p.v("name"), "model": p.v("model"), "key_type": kind, "paired_at": p.v("paired_at"), "last_seen": p.v("last_seen")})
        })
        .collect();
    let s = app.phone_access.status.lock().clone();
    Ok(json!({
        "on": on(app)?, "state": s.state.as_str(), "why": s.why, "url": s.url,
        "away": crate::phone_away::state(app)?,
        "phones": phones, "pending": app.phone_access.pairings.pending(),
    }))
}

/// The posts under `/phones`. `from_app`: the owner's own click in Taskboard.app.
pub fn post(app: &App, path: &[&str], body: &Value, from_app: bool) -> Result<Value> {
    if !from_app {
        return err(403, crate::phone_net::here("Phones are paired and removed in Taskboard's settings on this Mac."));
    }
    match path {
        [] => set(app, body)?,
        ["pair"] => return crate::phone_pair::offer(app),
        ["pair", id, "confirm"] => crate::phone_pair::confirm(app, id)?,
        ["pair", id, "decline"] => crate::phone_pair::decline(app, id)?,
        [id, "remove"] => {
            if !remove(app, id)? {
                return err(404, "That phone isn't paired.");
            }
        }
        _ => return err(404, "There's nothing at that address."),
    }
    state(app)
}

/// `POST /phones`: turns phone access, and the way in over Tailscale, on or off.
fn set(app: &App, body: &Value) -> Result<()> {
    let flag = |k: &str| match body.get(k) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => Err(ApiError::new(400, format!("`{k}` is true or false."))),
    };
    let (want, away) = (flag("on")?, flag("away")?);
    if away == Some(true) {
        if !want.unwrap_or(on(app)?) {
            return err(409, "Turn phone access on first.");
        }
        if !app.trust().released() {
            return err(409, "Tailscale only works with a released version of Taskboard.");
        }
    }
    let away = if want == Some(false) { Some(false) } else { away };
    if let Some(want) = want {
        app.db.set_setting(ON, want.then_some("1"))?;
        crate::phone_listen::apply(app);
        app.phone_access.wake.poke();
    }
    if let Some(away) = away {
        crate::phone_away::set(app, away)?;
        crate::phone_away::apply(app, crate::phone_away::CLICK);
        app.phone_access.away.wake.poke();
    }
    Ok(())
}

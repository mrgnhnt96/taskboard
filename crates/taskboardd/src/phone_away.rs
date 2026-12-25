//! Reaching the Mac away from home, over Tailscale (docs/PHONE-API.md, "Reaching the Mac"). Optional,
//! and apart from the local network's listener: nothing here holds that one up or takes it down.
//!
//! Turned on, the board listens on a port of its own on localhost and has `tailscale serve` pass on
//! what the tailnet sends to one HTTPS port. Never funnel, which is the open internet: a port that has
//! it isn't taken, one of ours that gets it loses it, and a request that came through it is refused.
//!
//! What `tailscale serve` already does for others stays as it is. An entry counts as ours only when
//! it's written down here (`OURS`, before it's added) and still leads to the port written down with it.
//!
//! Stopping the daemon leaves the entry in place: the setting is still on, the next start listens on
//! the same port, and phones keep the address they know. Turning the setting off removes it, later if
//! Tailscale can't be asked just then.
//!
//! Only a daemon with a team signature runs the Tailscale command at all.

use std::path::PathBuf;
use std::result::Result as Std;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::app::App;
use crate::phone_net::here;
use crate::phone_listen::{publish, Listener, Poke, State, Status};
use crate::proc::{self, Output, RunError};
use crate::util::Result;

const ON: &str = "phones_away";
/// The address phones have, kept while the setting is on.
const URL: &str = "phones_away_url";
/// The port on localhost.
const PORT: &str = "phones_away_port";
/// The `Served` entries that were asked for and not yet seen gone.
const OURS: &str = "phones_away_serve";

/// Below the range macOS hands out to apps that ask for any port, so none ends up on ours by chance
/// while the daemon is stopped.
const LOCAL_PORTS: std::ops::RangeInclusive<u16> = 9447..=9459;
/// Not 443, 8443 or 10000: those are the ports funnel can open.
const HTTPS_PORTS: std::ops::RangeInclusive<u16> = 8444..=8460;

/// How long a click may wait for Tailscale. The app gives up on an answer after 20 seconds.
pub(crate) const CLICK: Duration = Duration::from_secs(12);
const LOOK: Duration = Duration::from_secs(20);
/// How long one run of the command may take.
const COMMAND: Duration = Duration::from_secs(5);

const HEALTHY: Duration = Duration::from_secs(60);
const DOWN: Duration = Duration::from_secs(30);
const NOT_REMOVED: Duration = Duration::from_secs(600);
const OFF: Duration = Duration::from_secs(3600);

/// What it keeps in memory.
#[derive(Default)]
pub struct Away {
    listener: Mutex<Listener>,
    status: Mutex<Status>,
    /// Held while Tailscale is asked; apart from `listener`, so turning it off closes the port at once.
    look: Mutex<()>,
    pub(crate) wake: Poke,
}

// ------------------------------------------------------------------ the setting

/// Whether it's turned on. Without a team signature it never is, whatever the database says.
pub fn on(app: &App) -> Result<bool> {
    Ok(app.trust().released() && crate::phones::on(app)? && app.db.get_setting(ON)?.as_deref() == Some("1"))
}

pub(crate) fn set(app: &App, on: bool) -> Result<()> {
    publish(app, || {
        if !on {
            app.db.set_setting(URL, None)?;
        }
        app.db.set_setting(ON, on.then_some("1"))
    })
}

/// The Mac's Tailscale address while it's on, even when it's down: a phone told there is none forgets
/// the one it has.
pub fn url(app: &App) -> Result<Option<String>> {
    if !on(app)? {
        return Ok(None);
    }
    app.db.get_setting(URL)
}

/// `away` in `GET /phones`.
pub fn state(app: &App) -> Result<Value> {
    let (on, mut s) = (on(app)?, app.phone_access.away.status.lock().clone());
    // The setting changed and Tailscale wasn't asked since.
    if on != (s.state != State::Off) {
        s = match on {
            true => Status { state: State::Down, why: Some("Waiting for Tailscale.".into()), url: None },
            false => Status::default(),
        };
    }
    Ok(json!({"on": on, "state": s.state.as_str(), "why": s.why, "url": url(app)?}))
}

// ------------------------------------------------------------------ following it

/// The "phones-away" thread.
pub fn watch(app: Arc<App>) {
    if !app.trust().released() {
        return;
    }
    while !app.stopping() {
        let wait = apply(&app, LOOK);
        app.phone_access.away.wake.wait(wait);
    }
    door(&app);
}

/// Brings the port and `tailscale serve` in line with the setting, in about `within`. Returns when to
/// look again.
pub fn apply(app: &App, within: Duration) -> Duration {
    if !app.trust().released() {
        return OFF;
    }
    let (away, until) = (&app.phone_access.away, Instant::now() + within);
    door(app);
    let Some(_look) = away.look.try_lock_for(within) else {
        away.wake.poke();
        return DOWN;
    };
    // Again, now that no other look can come in between.
    let door = door(app);
    if app.stopping() {
        return OFF;
    }
    let (status, wait) = match door.map(|port| port.and_then(|port| up(app, port, until))) {
        Some(Ok(())) => (Status { state: State::Healthy, ..Default::default() }, HEALTHY),
        Some(Err(why)) => (Status { state: State::Down, why: Some(why), url: None }, DOWN),
        None => match take_out(app, until) {
            Ok(()) => (Status::default(), OFF),
            Err(why) => {
                let why = format!("Tailscale still lists an address for Taskboard, but nothing answers there. {why}");
                (Status { why: Some(why), ..Default::default() }, NOT_REMOVED)
            }
        },
    };
    let before = std::mem::replace(&mut *away.status.lock(), status.clone());
    if before != status {
        app.info(format!("phones over Tailscale: {}{}", status.state.as_str(), status.why.map_or(String::new(), |w| format!(": {w}"))));
    }
    wait
}

/// Opens or closes the port on localhost. None when it's off, else the port or why there isn't one.
fn door(app: &App) -> Option<Std<u16, String>> {
    let mut l = app.phone_access.away.listener.lock();
    // Read under the lock, so an older look can't undo a newer click.
    match on(app) {
        Ok(true) if !app.stopping() => {}
        Ok(_) => {
            l.shut();
            return None;
        }
        Err(e) => return Some(Err(e.message)),
    }
    let saved = app.db.get_setting(PORT).ok().flatten().and_then(|p| p.parse::<u16>().ok());
    let port = l.behind_tailscale(app, saved.into_iter().chain(LOCAL_PORTS));
    if let Ok(port) = port {
        if saved != Some(port) {
            let _ = app.db.set_setting(PORT, Some(&port.to_string()));
        }
    }
    Some(port)
}

/// Has Tailscale pass its requests on to `port`. Err says why it doesn't.
fn up(app: &App, port: u16, until: Instant) -> Std<(), String> {
    let cli = Cli::find(app, until).ok_or_else(|| here("Tailscale isn't installed on this Mac."))?;
    let me = cli.me()?;
    me.ready?;
    let mut config = cli.config()?;
    let mut ours = ours(app)?;
    let taken = |p: u16| config.uses(p) && !ours.iter().any(|s| s.host == me.host && s.port == p && config.has(s));
    let before = ours.iter().filter(|s| s.host == me.host).map(|s| s.port);
    let https = before.chain(HTTPS_PORTS).find(|p| !taken(*p));
    let https = https.ok_or("Every port Taskboard could use in Tailscale is taken by something else.")?;
    let mine = Served { host: me.host, port: https, target: format!("http://127.0.0.1:{port}") };

    if !config.has(&mine) || config.funnel(&mine) {
        if !on(app).map_err(|e| e.message)? {
            return Err("It was just turned off.".into());
        }
        if !ours.contains(&mine) {
            ours.push(mine.clone());
            save(app, &ours)?;
        }
        // On a port that has funnel, this also ends the funnel.
        let said = cli.run(&["serve", "--bg", &format!("--https={https}"), "--set-path=/", &mine.target]);
        config = cli.config()?;
        if !config.has(&mine) {
            let said = said?;
            app.info(format!("phones over Tailscale: serve ended with {:?}: {}", said.code, said.stderr.trim()));
            return Err("Tailscale didn't take Taskboard's address.".into());
        }
        if config.funnel(&mine) {
            cli.remove(&mine)?;
            return Err(here("Tailscale Funnel is on for Taskboard's port, which would open it to the internet. Turn Funnel off on this Mac."));
        }
    }

    // An earlier port of ours goes; it's struck off once a look finds it gone.
    let kept = |s: &Served| s.host != mine.host || *s == mine || (s.port != mine.port && config.has(s));
    for old in ours.iter().filter(|s| s.host == mine.host && **s != mine && kept(s)) {
        cli.remove(old)?;
    }
    if !ours.iter().all(kept) {
        ours.retain(kept);
        save(app, &ours)?;
    }
    let url = format!("https://{}:{}", mine.host, mine.port);
    if app.db.get_setting(URL).map_err(|e| e.message)?.as_ref() != Some(&url) {
        let write = || if on(app)? { app.db.set_setting(URL, Some(&url)) } else { Ok(()) };
        publish(app, write).map_err(|e| e.message)?;
    }
    Ok(())
}

/// Takes what's ours out of `tailscale serve`. Err says why it's still there.
fn take_out(app: &App, until: Instant) -> Std<(), String> {
    let mut ours = ours(app)?;
    // Without the command there's no Tailscale to serve anything. It may come back.
    let Some(cli) = Cli::find(app, until).filter(|_| !ours.is_empty()) else { return Ok(()) };
    let me = cli.me()?;
    let mut config = cli.config()?;
    let live: Vec<&Served> = ours.iter().filter(|s| s.host == me.host && config.has(s)).collect();
    for s in &live {
        cli.remove(s)?;
    }
    if !live.is_empty() {
        config = cli.config()?;
    }
    // The command only changes what's under the Mac's current name. Under another one (another
    // account), it can't be reached now, and is removed if that name comes back.
    ours.retain(|s| s.host != me.host || config.has(s));
    save(app, &ours)?;
    match ours.iter().any(|s| s.host == me.host) {
        true => Err("Tailscale didn't remove it.".into()),
        false => Ok(()),
    }
}

// ------------------------------------------------------------------ what's ours

/// One address `tailscale serve` was asked to pass on.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
struct Served {
    host: String,
    port: u16,
    target: String,
}

fn ours(app: &App) -> Std<Vec<Served>, String> {
    let saved = app.db.get_setting(OURS).map_err(|e| e.message)?;
    Ok(saved.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default())
}

fn save(app: &App, ours: &[Served]) -> Std<(), String> {
    let text = (!ours.is_empty()).then(|| json!(ours).to_string());
    app.db.set_setting(OURS, text.as_deref()).map_err(|e| e.message)
}

// ------------------------------------------------------------------ the Tailscale command

struct Cli {
    program: PathBuf,
    until: Instant,
}

/// This Mac on its tailnet.
struct Me {
    host: String,
    /// Why it can't have an HTTPS address, if it can't.
    ready: Std<(), String>,
}

impl Cli {
    fn find(app: &App, until: Instant) -> Option<Cli> {
        let machine = app.phone_access.machine.lock().clone();
        machine.tailscale().map(|program| Cli { program, until })
    }

    fn run(&self, args: &[&str]) -> Std<Output, String> {
        let left = self.until.saturating_duration_since(Instant::now()).min(COMMAND);
        let late = || "Tailscale didn't answer in time.".to_string();
        if left.is_zero() {
            return Err(late());
        }
        let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        // The command inside Tailscale.app is the app itself, and opens as one without this.
        let env = [("TAILSCALE_BE_CLI".to_string(), "1".to_string())];
        proc::run_with(&self.program, &args, None, left.as_secs_f64(), &env, None).map_err(|e| match e {
            RunError::TimedOut => late(),
            RunError::Spawn(e) => format!("Tailscale's command can't be run: {e}."),
        })
    }

    fn me(&self) -> Std<Me, String> {
        let out = self.run(&["status", "--json", "--peers=false"])?;
        let status: Value = serde_json::from_str(&out.stdout).map_err(|_| here("Tailscale isn't running. Open it on this Mac."))?;
        me(&status)
    }

    fn config(&self) -> Std<ServeConfig, String> {
        let out = self.run(&["serve", "status", "--json"])?;
        match serde_json::from_str(&out.stdout) {
            Ok(v @ (Value::Object(_) | Value::Null)) if out.code == Some(0) => Ok(ServeConfig(v)),
            _ => Err("Tailscale didn't say which addresses it already has.".into()),
        }
    }

    fn remove(&self, s: &Served) -> Std<(), String> {
        self.run(&["serve", &format!("--https={}", s.port), "--set-path=/", "off"]).map(|_| ())
    }
}

/// Reads `tailscale status --json`.
fn me(status: &Value) -> Std<Me, String> {
    let why = match status["BackendState"].as_str().unwrap_or_default() {
        "Running" => None,
        "NeedsLogin" => Some("Tailscale is signed out. Sign in to it on this Mac."),
        "NeedsMachineAuth" => Some("This Mac is waiting to be approved in Tailscale's admin console."),
        "Stopped" => Some("Tailscale is disconnected. Connect it on this Mac."),
        "Starting" => Some("Tailscale is starting."),
        _ => Some("Tailscale isn't running. Open it on this Mac."),
    };
    if let Some(why) = why {
        return Err(here(why));
    }
    let host = status["Self"]["DNSName"].as_str().unwrap_or_default().trim_end_matches('.').to_lowercase();
    let https = status["CertDomains"].as_array().is_some_and(|all| all.iter().filter_map(Value::as_str).any(|d| d.eq_ignore_ascii_case(&host)));
    let ready = if status["CurrentTailnet"]["MagicDNSEnabled"] == json!(false) || host.is_empty() {
        Err("MagicDNS is off in Tailscale. Turn it on in Tailscale's admin console, under DNS.")
    } else if !host.ends_with(".ts.net") {
        Err("This Mac's name in Tailscale doesn't end in .ts.net, so phones can't use it.")
    } else if !https {
        Err("HTTPS is off in Tailscale. Turn on HTTPS certificates in Tailscale's admin console, under DNS.")
    } else {
        Ok(())
    };
    Ok(Me { host, ready: ready.map_err(here) })
}

/// `tailscale serve status --json`.
struct ServeConfig(Value);

impl ServeConfig {
    /// Whether anything at all is on this port, for anyone, for good or only while a command runs.
    fn uses(&self, port: u16) -> bool {
        let (key, end) = (port.to_string(), format!(":{port}"));
        self.any(|c| {
            let named = |part: &str| c[part].as_object().is_some_and(|all| all.keys().any(|k| k.ends_with(&end)));
            c["TCP"].get(&key).is_some() || named("Web") || named("AllowFunnel")
        })
    }

    fn has(&self, s: &Served) -> bool {
        self.0["Web"][s.at()]["Handlers"]["/"]["Proxy"] == json!(s.target)
    }

    fn funnel(&self, s: &Served) -> bool {
        self.any(|c| c["AllowFunnel"][s.at()] == json!(true))
    }

    /// Asks about the lasting config and about each one that ends with the command that set it.
    fn any(&self, ask: impl Fn(&Value) -> bool) -> bool {
        ask(&self.0) || self.0["Foreground"].as_object().is_some_and(|all| all.values().any(&ask))
    }
}

impl Served {
    /// Its name in Tailscale's config.
    fn at(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(change: impl FnOnce(&mut Value)) -> Value {
        let mut v = json!({
            "BackendState": "Running", "Self": {"DNSName": "Studio.tail0000.ts.net."},
            "CurrentTailnet": {"MagicDNSEnabled": true}, "CertDomains": ["studio.tail0000.ts.net"],
        });
        change(&mut v);
        v
    }

    #[test]
    fn why_tailscale_cant_be_used_is_said() {
        let ok = me(&status(|_| {})).ok().unwrap();
        assert_eq!((ok.host.as_str(), ok.ready), ("studio.tail0000.ts.net", Ok(())));
        for (state, says) in [
            ("NeedsLogin", "signed out"),
            ("NeedsMachineAuth", "approved"),
            ("Stopped", "disconnected"),
            ("Starting", "starting"),
            ("NoState", "isn't running"),
        ] {
            let why = me(&status(|v| v["BackendState"] = json!(state))).err().unwrap();
            assert!(why.contains(says), "{state}: {why}");
        }
        let unready = |change: fn(&mut Value)| me(&status(change)).ok().unwrap().ready.unwrap_err();
        assert!(unready(|v| v["CertDomains"] = Value::Null).starts_with("HTTPS is off"));
        assert!(unready(|v| v["CurrentTailnet"]["MagicDNSEnabled"] = json!(false)).starts_with("MagicDNS is off"));
        assert!(unready(|v| v["Self"]["DNSName"] = json!("")).starts_with("MagicDNS is off"));
        assert!(unready(|v| v["Self"]["DNSName"] = json!("studio.example.com.")).contains(".ts.net"));
    }

    #[test]
    fn a_port_anyone_uses_is_taken() {
        let c = ServeConfig(json!({
            "TCP": {"8444": {"TCPForward": "127.0.0.1:22"}},
            "Web": {"studio.tail0000.ts.net:8445": {"Handlers": {"/": {"Proxy": "http://127.0.0.1:3000"}}}},
            "AllowFunnel": {"studio.tail0000.ts.net:8446": true},
            "Foreground": {"abc": {"TCP": {"8447": {"HTTPS": true}}, "AllowFunnel": {"studio.tail0000.ts.net:8448": true}}},
        }));
        assert_eq!((8443..=8450).filter(|p| c.uses(*p)).collect::<Vec<u16>>(), [8444, 8445, 8446, 8447, 8448]);
        let at = |port, target: &str| Served { host: "studio.tail0000.ts.net".into(), port, target: target.into() };
        assert!(c.has(&at(8445, "http://127.0.0.1:3000")));
        assert!(!c.has(&at(8445, "http://127.0.0.1:9447")) && !c.has(&at(8444, "http://127.0.0.1:3000")));
        assert!(c.funnel(&at(8446, "")) && c.funnel(&at(8448, "")) && !c.funnel(&at(8445, "")));
        assert!((8443..=8450).all(|p| !ServeConfig(Value::Null).uses(p)));
    }
}

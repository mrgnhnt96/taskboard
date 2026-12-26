//! The port phones connect to (docs/PHONE-API.md, "Reaching the Mac").
//!
//! A release (on a Mac, one with a team signature) has it as HTTPS on the Mac's private network
//! addresses, each bound by itself: never all addresses, never a public one. Any other build has it on
//! this Mac's localhost alone, for simulators. Which of the two is decided by the daemon itself
//! (`apporigin::Trust::released`), so nothing in config.toml opens a network address.
//!
//! `apply` brings the listener in line with the setting and the network; the "phones" thread (`watch`)
//! runs it again when the network changes, the Mac wakes or Bonjour drops out, and every so often anyway.
//!
//! `phone_away` has a listener of its own, on localhost, for what `tailscale serve` passes on.
//!
//! What a request may ask, and the checks it has to pass, are `phone_guard`'s.

use std::io::ErrorKind;
#[cfg(unix)]
use std::io::{Read, Write};
use std::future::Future;
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
#[cfg(unix)]
use std::os::fd::{AsRawFd, RawFd};
#[cfg(unix)]
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{mpsc, Arc, Weak};
use std::task::{Context, Poll};
use std::time::{Duration, Instant};

use axum::body::Body;
use axum::http::{header, HeaderValue, Method, Request, Response};
use futures_util::StreamExt;
use hyper_util::rt::{TokioIo, TokioTimer};
use parking_lot::Mutex;
use tokio::io::{AsyncRead, AsyncWrite, ReadBuf};
use tokio::task::{JoinHandle, JoinSet};

use crate::app::App;
use crate::phone_id::Identity;
use crate::phone_files;
use crate::phone_guard::{self, Asked, To};
use crate::phone_net::{Routes, HERE, THIS_MAC};
use crate::phone_sign::{self, Code};

/// The port tried first on a network.
const PORT: u16 = 8443;
const SAVED_PORT: &str = "phones_port";
/// Connections open at once: those that had a request accepted, and the others. Together they stay well
/// under the 256 files launchd lets the daemon open.
const MOST: usize = 64;
const MOST_STRANGERS: usize = 24;
/// How long a connection may last without an accepted request.
const STRANGER: Duration = Duration::from_secs(45);
const HANDSHAKE: Duration = Duration::from_secs(10);
/// How long a phone may take to send a request's headers, and then its body.
const SLOWEST: Duration = Duration::from_secs(30);
/// How long a phone may take none of what it's being sent. An open event stream sends every 20 seconds.
const STUCK: Duration = Duration::from_secs(30);
/// Tailscale adds it to a request from the open internet, and drops it from any other.
const FUNNEL: &str = "tailscale-funnel-request";
pub const PAIR: &str = "/tasks/api/phone/pair";

// ------------------------------------------------------------------ what it needs of the Mac

/// One address of one of the Mac's network interfaces.
#[derive(Debug, Clone, PartialEq)]
pub struct Network {
    pub interface: String,
    pub index: u32,
    pub ip: IpAddr,
}

/// What Bonjour tells the network.
#[derive(Debug, Clone, PartialEq)]
pub struct Advert {
    pub index: u32,
    pub port: u16,
    pub mac: String,
    pub cert: String,
}

/// A service that's being advertised, until it's dropped.
pub trait Ad: Send {
    /// Readable when Bonjour has news. Windows has none to give: it's asked at each look.
    #[cfg(unix)]
    fn fd(&self) -> RawFd;
    /// Takes the news in, without waiting. Err: it isn't advertised anymore, and why.
    fn check(&mut self) -> Result<(), String>;
}

/// The Mac under the listener; the tests have one of their own.
pub trait Machine: Send + Sync {
    fn name(&self) -> String;
    /// Every address of the interfaces that are up, public ones too.
    fn networks(&self) -> Vec<Network>;
    /// The address the Mac itself uses to reach other networks.
    fn main_address(&self) -> Option<IpAddr>;
    fn bind(&self, at: SocketAddr) -> std::io::Result<std::net::TcpListener>;
    /// The macOS firewall keeps other devices out of this process.
    fn blocked(&self) -> bool;
    fn advertise(&self, ad: &Advert) -> Result<Box<dyn Ad>, String>;
    /// Tailscale's command, when it's installed.
    fn tailscale(&self) -> Option<PathBuf> {
        None
    }
}

/// Whether `ip` is one only devices on the same network can reach: the ranges a phone accepts, less Tailscale's.
pub fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local(),
        IpAddr::V6(v6) => v6.segments()[0] & 0xfe00 == 0xfc00 && !tailnet(ip),
    }
}

/// Whether `ip` is one Tailscale gives its devices.
pub fn tailnet(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.octets()[0] == 100 && ip.octets()[1] & 0xc0 == 64,
        IpAddr::V6(ip) => ip.segments()[..3] == [0xfd7a, 0x115c, 0xa1e0],
    }
}

/// Wakes a thread out of its wait.
#[cfg(unix)]
pub struct Poke(Option<(UnixStream, UnixStream)>);

/// Wakes a thread out of its wait. Its clones all wake the same one.
#[cfg(windows)]
#[derive(Clone)]
pub struct Poke(Arc<(Mutex<bool>, parking_lot::Condvar)>);

#[cfg(windows)]
impl Poke {
    pub fn new() -> Poke {
        Poke(Arc::new((Mutex::new(false), parking_lot::Condvar::new())))
    }

    pub fn poke(&self) {
        *self.0 .0.lock() = true;
        self.0 .1.notify_all();
    }

    /// Returns after `most`, or once it's poked.
    pub(crate) fn wait(&self, most: Duration) {
        let mut poked = self.0 .0.lock();
        self.0 .1.wait_while_for(&mut poked, |p| !*p, most);
        *poked = false;
    }
}

#[cfg(unix)]
impl Poke {
    pub fn new() -> Poke {
        let pair = UnixStream::pair().ok();
        Poke(pair.filter(|(a, b)| a.set_nonblocking(true).is_ok() && b.set_nonblocking(true).is_ok()))
    }

    pub fn poke(&self) {
        if let Some((tx, _)) = &self.0 {
            // A full pipe is a wake already on its way.
            let _ = (&*tx).write(&[1]);
        }
    }

    fn fd(&self) -> RawFd {
        self.0.as_ref().map_or(-1, |(_, rx)| rx.as_raw_fd())
    }

    /// Returns after `most`, or once it's poked.
    pub(crate) fn wait(&self, most: Duration) {
        let mut fd = libc::pollfd { fd: self.fd(), events: libc::POLLIN, revents: 0 };
        // SAFETY: one live pollfd; a negative fd is only waited out.
        unsafe { libc::poll(&mut fd, 1, most.as_millis().min(i32::MAX as u128) as i32) };
        self.drain();
    }

    fn drain(&self) {
        let mut buf = [0u8; 64];
        while self.0.as_ref().is_some_and(|(_, rx)| (&*rx).read(&mut buf).is_ok_and(|n| n > 0)) {}
    }
}

impl Default for Poke {
    fn default() -> Self {
        Poke::new()
    }
}

// ------------------------------------------------------------------ its state

#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub enum State {
    #[default]
    Off,
    Down,
    Healthy,
}

impl State {
    pub fn as_str(self) -> &'static str {
        match self {
            State::Off => "off",
            State::Down => "down",
            State::Healthy => "healthy",
        }
    }

    pub fn is_healthy(self) -> bool {
        self == State::Healthy
    }
}

/// How phone access is doing, as Taskboard's settings show it.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Status {
    pub state: State,
    /// Why it's down, or what doesn't work while phones can still connect.
    pub why: Option<String>,
    pub url: Option<String>,
}

/// One address that's being listened on.
struct Door {
    network: Network,
    port: u16,
    task: JoinHandle<()>,
    /// Hangs up once the task, and its socket with it, is gone.
    gone: mpsc::Receiver<()>,
}

#[derive(Default)]
pub struct Listener {
    runtime: Option<tokio::runtime::Runtime>,
    doors: Vec<Door>,
    ads: Vec<(Advert, Box<dyn Ad>)>,
}

impl Listener {
    /// Stops listening on the addresses `keep` refuses. Their ports are free when this returns, and
    /// their connections end with them.
    fn close(&mut self, keep: impl Fn(&Door) -> bool) {
        let (kept, closed): (Vec<Door>, Vec<Door>) = self.doors.drain(..).partition(|d| keep(d));
        self.doors = kept;
        closed.iter().for_each(|d| d.task.abort());
        for d in closed {
            let _ = d.gone.recv_timeout(Duration::from_secs(2));
        }
    }

    fn open(&mut self, visit: &Arc<Visit>, network: &Network, socket: std::net::TcpListener) -> std::io::Result<()> {
        if self.runtime.is_none() {
            self.runtime = Some(tokio::runtime::Builder::new_multi_thread().worker_threads(2).thread_name("phones-net").enable_all().build()?);
        }
        let Some(runtime) = &self.runtime else { return Ok(()) };
        let port = socket.local_addr()?.port();
        socket.set_nonblocking(true)?;
        let _in = runtime.enter();
        let socket = tokio::net::TcpListener::from_std(socket)?;
        let (here, gone) = mpsc::channel();
        let task = runtime.spawn(serve(Held { socket, _here: here }, visit.clone()));
        self.doors.push(Door { network: network.clone(), port, task, gone });
        Ok(())
    }

    /// Listens on localhost alone, on the first free port of `ports`, for what `tailscale serve` passes
    /// on. It's plain HTTP: Tailscale ends the phone's HTTPS on this Mac.
    pub(crate) fn behind_tailscale(&mut self, app: &App, ports: impl Iterator<Item = u16>) -> Result<u16, String> {
        self.close(|d| !d.task.is_finished());
        if let Some(d) = self.doors.first() {
            return Ok(d.port);
        }
        let phones = &app.phone_access;
        let id = phones.identity.lock().clone().ok_or("Phone access is still starting.")?;
        let visit = Arc::new(Visit { app: phones.app(), id, https: false, local: true, forwarded: true, guests: phones.guests.clone() });
        let machine = phones.machine.lock().clone();
        let at = Network { interface: "lo0".into(), index: 0, ip: Ipv4Addr::LOCALHOST.into() };
        let mut why = String::new();
        for port in ports {
            let opened = machine.bind(SocketAddr::new(at.ip, port)).and_then(|s| self.open(&visit, &at, s));
            match (opened, self.doors.first()) {
                (Ok(()), Some(d)) => return Ok(d.port),
                (Err(e), _) => why = format!(": {e}"),
                _ => {}
            }
        }
        Err(format!("Taskboard has no free port for Tailscale{why}."))
    }

    pub(crate) fn shut(&mut self) {
        self.close(|_| false);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        // Dropping a runtime waits for its threads, which isn't allowed from another runtime's.
        if let Some(r) = self.runtime.take() {
            r.shutdown_background();
        }
    }
}

// ------------------------------------------------------------------ following the setting and the network

/// Brings the listener in line with the setting, the network and the firewall. True when something
/// isn't right and is worth another look soon.
pub fn apply(app: &App) -> bool {
    let phones = &app.phone_access;
    let mut l = phones.listener.lock();
    // Read under the lock, so an older look can't undo a newer click.
    let on = !app.stopping() && crate::phones::on(app).unwrap_or(false);
    let (status, soon) = match on {
        true => up(app, &mut l),
        false => {
            l.ads.clear();
            l.close(|_| false);
            phones.pairings.clear();
            (Status::default(), false)
        }
    };
    let before = std::mem::replace(&mut *phones.status.lock(), status.clone());
    let _ = publish(app, || Ok(()));
    if before != status {
        let detail = [status.url, status.why].into_iter().flatten().collect::<Vec<_>>().join(", ");
        app.info(format!("phones: {}{}{detail}", status.state.as_str(), if detail.is_empty() { "" } else { ": " }));
    }
    soon
}

/// Brings what phones are told of this Mac up to date, after `write` changed a setting it depends on.
/// The write wakes the thread that tells them, which waits here for the rest.
pub(crate) fn publish(app: &App, write: impl FnOnce() -> crate::util::Result<()>) -> crate::util::Result<()> {
    let phones = &app.phone_access;
    let mut who = app.phones.identity.lock();
    write()?;
    let on = !app.stopping() && crate::phones::on(app).unwrap_or(false);
    let local_url = phones.status.lock().url.clone();
    *who = crate::phone_rows::Identity {
        id: phones.mac_id().unwrap_or_default(),
        name: if on { phones.name() } else { String::new() },
        local_url,
        // Told there's none, a phone forgets the one it has: not for a read that failed.
        away_url: crate::phone_away::url(app).unwrap_or_else(|_| who.away_url.clone()),
    };
    Ok(())
}

fn up(app: &App, l: &mut Listener) -> (Status, bool) {
    let phones = &app.phone_access;
    let machine = phones.machine.lock().clone();
    let down = |why: String| (Status { state: State::Down, why: Some(why), url: None }, true);
    phones.refresh_name();
    let known = phones.identity.lock().clone();
    let first = known.is_none();
    let id = match known.map_or_else(|| crate::phone_id::load(app).map(Arc::new), Ok) {
        Ok(id) => id,
        Err(why) => return down(why),
    };
    *phones.identity.lock() = Some(id.clone());
    if first {
        phones.away.wake.poke();
    }

    let released = app.trust().released();
    let here = |ip: IpAddr| Network { interface: "lo0".into(), index: 0, ip };
    let wanted = match released {
        true => machine.networks().into_iter().filter(|n| private(n.ip)).collect(),
        false => vec![here(Ipv4Addr::LOCALHOST.into()), here(Ipv6Addr::LOCALHOST.into())],
    };
    l.close(|d| wanted.contains(&d.network) && !d.task.is_finished());
    if wanted.is_empty() {
        l.ads.clear();
        return down(format!("{THIS_MAC} isn't on a local network."));
    }
    let https = released || app.cfg.phones.local_https;
    let visit = Arc::new(Visit { app: phones.app(), id: id.clone(), https, local: !released, forwarded: false, guests: phones.guests.clone() });
    let failed = open_all(app, l, &*machine, &visit, &wanted, released);
    let Some(port) = l.doors.first().map(|d| d.port) else {
        l.ads.clear();
        return down(failed.unwrap_or_else(|| format!("Phones can't connect to {HERE}.")));
    };
    let url = match released {
        true => format!("https://{}", SocketAddr::new(best(&l.doors, machine.main_address()), port)),
        false => format!("http{}://localhost:{port}", if https { "s" } else { "" }),
    };
    // Without a network address there's nothing to advertise and nothing the firewall looks at.
    let unfound = if released { advertise(app, l, &*machine, &id, port) } else { None };
    if released && machine.blocked() {
        let why = "The macOS firewall is blocking Taskboard. Allow it in System Settings › Network › Firewall.";
        return (Status { state: State::Down, why: Some(why.into()), url: Some(url) }, true);
    }
    let soon = failed.is_some() && released || unfound.is_some();
    (Status { state: State::Healthy, why: unfound, url: Some(url) }, soon)
}

/// Listens on every wanted address that isn't yet, all on one port: the one in use, the one in the
/// config, or the last one used, moving on when another app has it. Returns why an address couldn't be
/// listened on.
fn open_all(app: &App, l: &mut Listener, machine: &dyn Machine, visit: &Arc<Visit>, wanted: &[Network], released: bool) -> Option<String> {
    let missing: Vec<&Network> = wanted.iter().filter(|n| !l.doors.iter().any(|d| d.network == **n)).collect();
    if missing.is_empty() {
        return None;
    }
    let saved = || app.db.get_setting(SAVED_PORT).ok().flatten().and_then(|p| p.parse::<u16>().ok());
    let ports: Vec<u16> = match (l.doors.first(), app.cfg.phones.port) {
        (Some(d), _) => vec![d.port],
        (None, Some(port)) => vec![port],
        (None, None) => saved().into_iter().chain(released.then_some(PORT)).chain([0, 0, 0]).collect(),
    };
    let mut why = None;
    for (i, port) in ports.iter().enumerate() {
        let (mut port, mut taken) = (*port, false);
        let mut sockets = vec![];
        why = None;
        for n in &missing {
            match machine.bind(SocketAddr::new(n.ip, port)) {
                Ok(s) => {
                    port = s.local_addr().map_or(port, |a| a.port());
                    sockets.push((*n, s));
                }
                Err(e) if e.kind() == ErrorKind::AddrInUse => {
                    taken = true;
                    why = Some(format!("Another app is using port {port}."));
                }
                Err(e) => why = why.or(Some(format!("Phones can't connect to {HERE}: {e}."))),
            }
        }
        if taken && i + 1 < ports.len() {
            continue;
        }
        for (n, s) in sockets {
            if let Err(e) = l.open(visit, n, s) {
                why = Some(format!("Phones can't connect to {HERE}: {e}."));
            }
        }
        break;
    }
    if let (Some(d), None) = (l.doors.first(), app.cfg.phones.port) {
        let _ = app.db.set_setting(SAVED_PORT, Some(&d.port.to_string()));
    }
    why
}

/// The address to give phones: the one the Mac itself goes out by, else Wi-Fi or Ethernet before other
/// interfaces, IPv4 before IPv6, and one the Mac made up for itself last.
fn best(doors: &[Door], main: Option<IpAddr>) -> IpAddr {
    let rank = |n: &Network| {
        let made_up = matches!(n.ip, IpAddr::V4(ip) if ip.is_link_local());
        (Some(n.ip) != main, made_up, !crate::phone_net::is_own(&n.interface), n.ip.is_ipv6(), n.index, n.ip)
    };
    doors.iter().map(|d| &d.network).min_by_key(|n| rank(n)).map_or(Ipv4Addr::LOCALHOST.into(), |n| n.ip)
}

/// Advertises the listener on each network it's on. Returns why phones can't find it, if they can't:
/// the address in the pairing link still works then.
fn advertise(app: &App, l: &mut Listener, machine: &dyn Machine, id: &Identity, port: u16) -> Option<String> {
    let mut wanted: Vec<Advert> = vec![];
    for d in &l.doors {
        if !wanted.iter().any(|a| a.index == d.network.index) {
            wanted.push(Advert { index: d.network.index, port, mac: id.mac.clone(), cert: id.fingerprint.clone() });
        }
    }
    let mut failed = None;
    l.ads.retain_mut(|(ad, live)| {
        let ok = live.check().map_err(|e| failed = Some(e)).is_ok();
        ok && wanted.contains(ad)
    });
    // One that just failed gets its next try at the next look.
    if failed.is_none() {
        for ad in wanted {
            if !l.ads.iter().any(|(a, _)| *a == ad) {
                match machine.advertise(&ad) {
                    Ok(live) => l.ads.push((ad, live)),
                    Err(e) => failed = Some(e),
                }
            }
        }
    }
    let e = failed?;
    app.info(format!("phones: Bonjour: {e}"));
    if !cfg!(target_os = "macos") {
        return Some(format!("Phones may not find {HERE} again after its address changes."));
    }
    Some("Phones may not find this Mac again after its address changes. Allow Taskboard in System Settings › Privacy & Security › Local Network.".into())
}

/// The "phones" thread.
pub fn watch(app: Arc<App>) {
    let routes = Routes::open(&app.phone_access.wake);
    while !app.stopping() {
        let soon = apply(&app);
        let state = app.phone_access.status.lock().state;
        let wait = match state {
            State::Off => Duration::from_secs(3600),
            _ if soon => Duration::from_secs(10),
            _ => Duration::from_secs(60),
        };
        wait_for_news(&app, &routes, state, wait);
    }
    apply(&app);
}

/// Returns after `wait`, or once there's a reason to look again.
#[cfg(windows)]
fn wait_for_news(app: &App, routes: &Routes, _: State, wait: Duration) {
    app.phone_access.wake.wait(wait);
    routes.settle();
}

/// Returns after `wait`, or once there's a reason to look again.
#[cfg(unix)]
fn wait_for_news(app: &App, routes: &Routes, state: State, wait: Duration) {
    let mut fds = vec![app.phone_access.wake.fd()];
    if state != State::Off {
        fds.push(routes.fd());
        fds.extend(app.phone_access.listener.lock().ads.iter().map(|(_, ad)| ad.fd()));
    }
    let until = std::time::Instant::now() + wait;
    loop {
        let left = until.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            return;
        }
        let mut polled: Vec<libc::pollfd> = fds.iter().map(|fd| libc::pollfd { fd: *fd, events: libc::POLLIN, revents: 0 }).collect();
        // SAFETY: `polled` is a live array of that length.
        let n = unsafe { libc::poll(polled.as_mut_ptr(), polled.len() as libc::nfds_t, left.as_millis().min(i32::MAX as u128) as i32) };
        if n < 0 && std::io::Error::last_os_error().kind() != ErrorKind::Interrupted {
            app.sleep(5.0);
            return;
        }
        if n <= 0 {
            continue;
        }
        if polled[0].revents != 0 {
            app.phone_access.wake.drain();
            return;
        }
        if polled.len() > 1 && polled[1].revents != 0 {
            if !routes.changed() {
                continue;
            }
            // A change comes as a burst of messages, and an address takes a moment to be usable.
            std::thread::sleep(Duration::from_millis(500));
            routes.changed();
            return;
        }
        // Bonjour: news that isn't trouble needs no look at anything else.
        let mut l = app.phone_access.listener.lock();
        if l.ads.iter_mut().any(|(_, ad)| ad.check().is_err()) {
            drop(l);
            app.sleep(1.0);
            return;
        }
    }
}

// ------------------------------------------------------------------ the connections

/// What every connection shares.
struct Visit {
    app: Weak<App>,
    id: Arc<Identity>,
    https: bool,
    /// Only this Mac's own simulators.
    local: bool,
    /// `tailscale serve` is what connects here, so the address a request came from is in its header.
    forwarded: bool,
    guests: Arc<Guests>,
}

/// The connections open now, on every address together.
#[derive(Default)]
pub(crate) struct Guests(Mutex<(u64, Vec<Guest>)>);

struct Guest {
    n: u64,
    from: IpAddr,
    /// It had a request accepted.
    known: bool,
    leave: Arc<tokio::sync::Notify>,
}

/// One connection's place among them.
struct Place {
    guests: Arc<Guests>,
    from: IpAddr,
    n: u64,
    leave: Arc<tokio::sync::Notify>,
}

impl Place {
    /// None for a connection from somewhere phones don't come from. With no place left for another
    /// stranger, the oldest one from the address that has the most makes room, so nobody on the network
    /// can keep a phone out by holding connections open.
    fn take(visit: &Visit, from: IpAddr) -> Option<Place> {
        let from = from.to_canonical();
        if !from.is_loopback() && (visit.local || !private(from)) {
            return None;
        }
        let mut guests = visit.guests.0.lock();
        let (last, all) = &mut *guests;
        let strangers = |from: Option<IpAddr>| all.iter().filter(|g| !g.known && from.is_none_or(|ip| ip == g.from)).count();
        if strangers(None) >= MOST_STRANGERS {
            let oldest = (0..all.len()).filter(|i| !all[*i].known).max_by_key(|i| (strangers(Some(all[*i].from)), std::cmp::Reverse(all[*i].n)));
            all.remove(oldest?).leave.notify_one();
        }
        *last += 1;
        let leave = Arc::new(tokio::sync::Notify::new());
        all.push(Guest { n: *last, from, known: false, leave: leave.clone() });
        Some(Place { guests: visit.guests.clone(), from, n: *last, leave })
    }

    /// A request of its was accepted: it may stay, while there's room.
    fn welcome(&self) {
        let mut guests = self.guests.0.lock();
        let room = guests.1.iter().filter(|g| g.known).count() < MOST;
        if let Some(g) = guests.1.iter_mut().find(|g| g.n == self.n) {
            g.known |= room;
        }
    }

    /// Its requests come from `from`, by way of `tailscale serve`.
    fn sent_by(&self, from: IpAddr) {
        if let Some(g) = self.guests.0.lock().1.iter_mut().find(|g| g.n == self.n) {
            g.from = from;
        }
    }

    fn known(&self) -> bool {
        self.guests.0.lock().1.iter().any(|g| g.n == self.n && g.known)
    }

    /// Returns once the connection has to end.
    async fn over(&self) {
        let _ = tokio::time::timeout(STRANGER, self.leave.notified()).await;
        if self.known() {
            self.leave.notified().await;
        }
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        self.guests.0.lock().1.retain(|g| g.n != self.n);
    }
}

/// A socket, and the word that it's gone. The fields drop in this order, the socket first, even when the
/// task holding them is stopped before it ever ran.
struct Held {
    socket: tokio::net::TcpListener,
    _here: mpsc::Sender<()>,
}

/// Takes one address's connections until the task is stopped, which ends them too.
async fn serve(held: Held, visit: Arc<Visit>) {
    let mut open = JoinSet::new();
    loop {
        tokio::select! {
            next = held.socket.accept() => match next {
                Ok((stream, from)) => {
                    if let Some(place) = Place::take(&visit, from.ip()) {
                        open.spawn(connection(visit.clone(), place, stream));
                    }
                }
                // Out of files, or the phone hung up already.
                Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
            },
            Some(_) = open.join_next(), if !open.is_empty() => {}
        }
    }
}

async fn connection(visit: Arc<Visit>, place: Place, stream: tokio::net::TcpStream) {
    let _ = stream.set_nodelay(true);
    let stream = Moving { stream, stuck: None };
    let talk = async {
        if !visit.https {
            return requests(&visit, &place, stream).await;
        }
        let tls = tokio_rustls::TlsAcceptor::from(visit.id.tls.clone());
        if let Ok(Ok(stream)) = tokio::time::timeout(HANDSHAKE, tls.accept(stream)).await {
            requests(&visit, &place, stream).await;
        }
    };
    tokio::select! {
        _ = talk => {}
        _ = place.over() => {}
    }
}

async fn requests(visit: &Visit, place: &Place, stream: impl tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin) {
    let answer = hyper::service::service_fn(|req: Request<hyper::body::Incoming>| async move {
        let app = visit.app.upgrade();
        let res = match &app {
            Some(app) => answer(app.clone(), visit, place, req.map(Body::new)).await,
            None => Err(Code::Failed),
        };
        let mut res = match res {
            Ok(res) => {
                place.welcome();
                res
            }
            // The connection ends with a refusal.
            Err(code) => {
                let mut res = code.answer(&app.map_or(THIS_MAC.into(), |app| app.phone_access.name()));
                res.headers_mut().insert(header::CONNECTION, HeaderValue::from_static("close"));
                res
            }
        };
        res.headers_mut().insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
        phone_sign::name_mac(&mut res, &visit.id.mac);
        Ok::<_, std::convert::Infallible>(res)
    });
    let mut http = hyper::server::conn::http1::Builder::new();
    let _ = http.timer(TokioTimer::new()).header_read_timeout(SLOWEST).serve_connection(TokioIo::new(stream), answer).await;
}

/// A connection that fails once it has had something to send for `STUCK` and the other side took none of
/// it: a phone that went out of reach doesn't keep its place, or its event stream, until TCP gives up.
struct Moving<S> {
    stream: S,
    stuck: Option<Pin<Box<tokio::time::Sleep>>>,
}

impl<S> Moving<S> {
    fn watch<T>(&mut self, cx: &mut Context<'_>, sent: Poll<std::io::Result<T>>) -> Poll<std::io::Result<T>> {
        if sent.is_ready() {
            self.stuck = None;
            return sent;
        }
        let wait = self.stuck.get_or_insert_with(|| Box::pin(tokio::time::sleep(STUCK)));
        wait.as_mut().poll(cx).map(|_| Err(ErrorKind::TimedOut.into()))
    }
}

impl<S: AsyncRead + Unpin> AsyncRead for Moving<S> {
    fn poll_read(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &mut ReadBuf<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_read(cx, buf)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for Moving<S> {
    fn poll_write(mut self: Pin<&mut Self>, cx: &mut Context<'_>, buf: &[u8]) -> Poll<std::io::Result<usize>> {
        let sent = Pin::new(&mut self.stream).poll_write(cx, buf);
        self.watch(cx, sent)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

/// Answers one request from a phone. `Err` is a refusal; what the board itself says no to is an answer.
async fn answer(app: Arc<App>, visit: &Visit, place: &Place, req: Request<Body>) -> Result<Response<Body>, Code> {
    let (head, body) = req.into_parts();
    let (method, path) = (head.method.as_str(), head.uri.path());
    let from = phone_guard::source(visit.forwarded, place.from, &head.headers);
    if visit.forwarded {
        if !tailnet(from) || head.headers.contains_key(FUNNEL) {
            return Err(Code::NotAllowed);
        }
        place.sent_by(from);
    }
    let route = match (path, &head.method) {
        (PAIR, &Method::POST) => None,
        (PAIR, _) => return Err(Code::WrongMethod),
        _ => Some(phone_guard::find(method, path)?),
    };
    let limit = &app.phone_access.limit;
    if let Some(secs) = limit.stopped(from, Instant::now()) {
        return Err(Code::SlowDown(secs));
    }
    let pairing = route.is_none();
    let res = match route {
        None => pair(app.clone(), head, body).await,
        Some(route) if route.route.to == To::Upload => take_file(app.clone(), visit.id.mac.clone(), place, route, head, body).await,
        Some(route) => carry_out(app.clone(), visit.id.mac.clone(), route, head, body).await,
    };
    if let Err(code) = &res {
        if (pairing || phone_guard::bad_attempt(code)) && limit.refused(from, Instant::now()) {
            app.info(format!("phones: too many bad requests from {from}, the last {}; refusing it for a minute", code.json(HERE)["code"]));
        }
    }
    res
}

async fn pair(app: Arc<App>, head: axum::http::request::Parts, body: Body) -> Result<Response<Body>, Code> {
    let body = whole(body).await?;
    let app_too = app.clone();
    let wait = tokio::task::spawn_blocking(move || crate::phone_pair::ask(&app_too, &head.headers, head.method.as_str(), target(&head), &body));
    let wait = wait.await.map_err(|_| Code::Failed)??;
    Ok(crate::phone_pair::stream(app, wait))
}

/// Checks a request for one of the listed routes and does what it asks.
async fn carry_out(app: Arc<App>, mac: String, route: phone_guard::Match, head: axum::http::request::Parts, body: Body) -> Result<Response<Body>, Code> {
    let body = whole(body).await?;
    let last_event = head.headers.get("last-event-id").and_then(|v| v.to_str().ok()).map(String::from);
    let (app_too, name) = (app.clone(), app.phone_access.name());
    let events = route.route.to == To::Events;
    let done = tokio::task::spawn_blocking(move || {
        let asked = Asked { method: head.method.as_str(), target: target(&head), headers: &head.headers, body: &body };
        let checked = phone_guard::check(&app_too, &mac, phone_sign::MIN_API..=phone_sign::API, phone_guard::now_ms(), &route, asked)?;
        let phone = checked.phone.clone();
        let res = if events { None } else { Some(phone_guard::answer(&app_too, &route, checked).unwrap_or_else(|no| no.answer(&name))) };
        Ok::<_, Code>((phone, res))
    });
    let done = done.await.map_err(|e| {
        app.info(format!("phones: a request crashed: {e}"));
        Code::Failed
    })?;
    match done? {
        (_, Some(res)) => Ok(res),
        (phone, None) => stream(app, phone, last_event).await,
    }
}

/// Takes a file a phone sends. The request is checked before any of the file is read, so nothing from a
/// stranger is saved, and the file is saved as it comes, never held whole.
async fn take_file(app: Arc<App>, mac: String, place: &Place, route: phone_guard::Match, head: axum::http::request::Parts, body: Body) -> Result<Response<Body>, Code> {
    let long = head.headers.get(axum::http::header::CONTENT_LENGTH).and_then(|v| v.to_str().ok()).and_then(|v| v.parse::<u64>().ok());
    if long.is_some_and(|n| n > phone_files::MAX) {
        return Err(Code::TooBig);
    }
    let crashed = |_| Code::Failed;
    let app_too = app.clone();
    let checked = tokio::task::spawn_blocking(move || {
        let asked = Asked { method: head.method.as_str(), target: target(&head), headers: &head.headers, body: &[] };
        phone_guard::check(&app_too, &mac, phone_sign::MIN_API..=phone_sign::API, phone_guard::now_ms(), &route, asked)
    });
    let checked = checked.await.map_err(crashed)??;
    // From here the send may take as long as it moves.
    place.welcome();
    let mut parts = body.into_data_stream();
    let mut next = async || match tokio::time::timeout(STUCK, parts.next()).await {
        Err(_) => Err(Code::BadRequest("The file took too long to arrive.".into())),
        Ok(Some(Err(_))) => Err(Code::BadRequest("The file was cut off.".into())),
        Ok(part) => Ok(part.and_then(Result::ok)),
    };
    let ok = |v: serde_json::Value| axum::response::IntoResponse::into_response(axum::Json(v));
    if let Some(first) = checked.again {
        // Read to its end, or the phone may not see the answer for the bytes it's still sending.
        let mut read = 0;
        while let Ok(Some(part)) = next().await {
            read += part.len() as u64;
            if read > phone_files::MAX {
                break;
            }
        }
        return Ok(ok(first));
    }
    let mut file = phone_files::Part::new(&app).map_err(|e| {
        app.info(format!("phones: a file can't be saved: {e}"));
        Code::Failed
    })?;
    while let Some(part) = next().await? {
        file.add(&part)?;
    }
    let (phone, fields) = (checked.phone, checked.fields);
    let kept = tokio::task::spawn_blocking(move || phone_files::keep(&app, &phone, &fields, file));
    Ok(ok(kept.await.map_err(crashed)??))
}

/// `GET /phone/events` for a phone that was just checked.
async fn stream(app: Arc<App>, phone: String, last_event: Option<String>) -> Result<Response<Body>, Code> {
    let res = crate::phone_events::respond(app.clone(), phone.clone(), last_event).await.map_err(|_| Code::Failed)?;
    // Removed between its check and here: `remove` closed the streams that were open, so this one too.
    let there = tokio::task::spawn_blocking(move || {
        let there = crate::phones::find(&app, &phone).is_ok_and(|p| p.is_some());
        if !there {
            app.phones.remove(&phone);
        }
        there
    });
    match there.await {
        Ok(true) => Ok(res),
        Ok(false) => Err(Code::Unpaired),
        Err(_) => Err(Code::Failed),
    }
}

/// Path and query exactly as sent.
fn target(head: &axum::http::request::Parts) -> &str {
    head.uri.path_and_query().map_or("", |t| t.as_str())
}

async fn whole(body: Body) -> Result<Vec<u8>, Code> {
    tokio::time::timeout(SLOWEST, read_body(body)).await.map_err(|_| Code::BadRequest("The request took too long to arrive.".into()))?
}

async fn read_body(body: Body) -> Result<Vec<u8>, Code> {
    let mut all = vec![];
    let mut parts = body.into_data_stream();
    while let Some(part) = parts.next().await {
        let part = part.map_err(|_| Code::BadRequest("The request was cut off.".into()))?;
        if all.len() + part.len() > phone_sign::MAX_BODY {
            return Err(Code::TooBig);
        }
        all.extend_from_slice(&part);
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_addresses_of_the_same_network_are_private() {
        for ip in ["10.0.0.4", "172.16.0.1", "172.31.255.1", "192.168.1.20", "169.254.7.7", "fd12:3456::1", "fc00::1"] {
            assert!(private(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["8.8.8.8", "172.32.0.1", "100.101.102.103", "0.0.0.0", "127.0.0.1", "2001:db8::1", "fe80::1", "::", "::1", "fd7a:115c:a1e0::5"] {
            assert!(!private(ip.parse().unwrap()), "{ip}");
        }
    }

    fn visit(local: bool, dir: &std::path::Path) -> (Arc<App>, Arc<Visit>) {
        let app = App::for_tests(crate::config::Config::for_tests(dir));
        let id = Arc::new(crate::phone_id::load(&app).unwrap());
        let visit = Visit { app: Arc::downgrade(&app), id, https: true, local, forwarded: false, guests: Default::default() };
        (app, Arc::new(visit))
    }

    #[test]
    fn a_connection_from_elsewhere_isnt_taken() {
        let dir = tempfile::tempdir().unwrap();
        let ip = |s: &str| s.parse::<IpAddr>().unwrap();
        let (_app, near) = visit(false, dir.path());
        assert!(Place::take(&near, ip("8.8.8.8")).is_none());
        assert!(Place::take(&near, ip("2001:db8::1")).is_none());
        assert!(Place::take(&near, ip("::ffff:192.168.1.9")).is_some());
        let (_app, local) = visit(true, dir.path());
        assert!(Place::take(&local, ip("192.168.1.9")).is_none());
        assert!(Place::take(&local, ip("127.0.0.1")).is_some());
    }

    #[test]
    fn only_tailscales_own_addresses_are_its_devices() {
        for ip in ["100.64.0.1", "100.127.255.254", "fd7a:115c:a1e0::5"] {
            assert!(tailnet(ip.parse().unwrap()), "{ip}");
        }
        for ip in ["100.63.0.1", "100.128.0.1", "192.168.1.20", "127.0.0.1", "fd7a:115c:a1e1::5", "::1"] {
            assert!(!tailnet(ip.parse().unwrap()), "{ip}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn holding_connections_open_keeps_no_phone_out() {
        let dir = tempfile::tempdir().unwrap();
        let (_app, near) = visit(false, dir.path());
        let take = |s: &str| Place::take(&near, s.parse().unwrap()).unwrap();
        let count = || near.guests.0.lock().1.len();
        let told = |p: &Place| futures_util::FutureExt::now_or_never(p.leave.notified()).is_some();

        let paired = take("192.168.1.5");
        paired.welcome();
        let phone = take("192.168.1.6");
        let hogs: Vec<Place> = (0..MOST_STRANGERS + 5).map(|i| take(if i % 3 == 0 { "192.168.1.8" } else { "192.168.1.9" })).collect();
        assert_eq!(count(), MOST_STRANGERS + 1);
        // The busiest address gave way, its oldest first; the phones didn't.
        assert_eq!(hogs.iter().filter(|p| told(p)).count(), 6);
        assert!(!told(&paired) && !told(&phone) && !told(hogs.last().unwrap()));
        drop(hogs);
        assert_eq!(count(), 2);

        // A stranger's time runs out; one with an accepted request stays.
        let start = tokio::time::Instant::now();
        phone.over().await;
        assert_eq!(start.elapsed().as_secs(), STRANGER.as_secs());
        assert!(tokio::time::timeout(Duration::from_secs(3600), paired.over()).await.is_err());

        let known: Vec<Place> = (0..MOST + 1).map(|_| take("192.168.1.5")).inspect(|p| p.welcome()).collect();
        assert_eq!(known.iter().filter(|p| p.known()).count(), MOST - 1);
    }

    #[tokio::test(start_paused = true)]
    async fn a_phone_that_takes_nothing_is_let_go() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let (near, mut far) = tokio::io::duplex(8);
        let mut near = Moving { stream: near, stuck: None };
        // Slow is fine, as long as some of it is taken.
        let slow = tokio::spawn(async move {
            for _ in 0..4 {
                tokio::time::sleep(STUCK - Duration::from_secs(1)).await;
                far.read_exact(&mut [0u8; 8]).await.unwrap();
            }
            far
        });
        near.write_all(&[0; 40]).await.unwrap();
        let _far = slow.await.unwrap();
        let start = tokio::time::Instant::now();
        assert_eq!(near.write_all(&[0; 8]).await.unwrap_err().kind(), ErrorKind::TimedOut);
        assert_eq!(start.elapsed(), STUCK);
    }
}

//! The port phones connect to (docs/PHONE-API.md, "Reaching the Mac").
//!
//! With a team signature (a release) it's HTTPS on the Mac's private network addresses, each bound by
//! itself: never all addresses, never a public one. Without one it's this Mac's localhost alone, for
//! simulators. Which of the two is decided by the daemon's own signature (`apporigin::Trust`), so
//! nothing in config.toml opens a network address.
//!
//! `apply` brings the listener in line with the setting and the network; the "phones" thread (`watch`)
//! runs it again when the network changes, the Mac wakes or Bonjour drops out, and every so often anyway.

use std::io::{ErrorKind, Read, Write};
use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::os::fd::{AsRawFd, RawFd};
use std::os::unix::net::UnixStream;
use std::sync::{mpsc, Arc, Weak};
use std::time::Duration;

use axum::body::Body;
use axum::http::{Method, Request, Response};
use futures_util::StreamExt;
use hyper_util::rt::{TokioIo, TokioTimer};
use parking_lot::Mutex;
use tokio::task::{JoinHandle, JoinSet};

use crate::app::App;
use crate::phone_id::Identity;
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
    /// Readable when Bonjour has news.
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
}

/// Whether `ip` is one only devices on the same network can reach: the ranges a phone accepts, less Tailscale's.
pub fn private(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.segments()[0] & 0xfe00 == 0xfc00 && ip.segments()[..3] != [0xfd7a, 0x115c, 0xa1e0],
    }
}

/// Wakes the "phones" thread out of its wait.
pub struct Poke(Option<(UnixStream, UnixStream)>);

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
    guests: Arc<Guests>,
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
        let task = runtime.spawn(serve(here, visit.clone(), socket));
        self.doors.push(Door { network: network.clone(), port, task, gone });
        Ok(())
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
    *app.phones.identity.lock() = crate::phone_rows::Identity {
        id: phones.mac_id().unwrap_or_default(),
        name: if on { phones.name() } else { String::new() },
        local_url: status.url.clone(),
        away_url: None,
    };
    let before = std::mem::replace(&mut *phones.status.lock(), status.clone());
    if before != status {
        let detail = [status.url, status.why].into_iter().flatten().collect::<Vec<_>>().join(", ");
        app.info(format!("phones: {}{}{detail}", status.state.as_str(), if detail.is_empty() { "" } else { ": " }));
    }
    soon
}

fn up(app: &App, l: &mut Listener) -> (Status, bool) {
    let phones = &app.phone_access;
    let machine = phones.machine.lock().clone();
    let down = |why: String| (Status { state: State::Down, why: Some(why), url: None }, true);
    phones.refresh_name();
    let known = phones.identity.lock().clone();
    let id = match known.map_or_else(|| crate::phone_id::load(app).map(Arc::new), Ok) {
        Ok(id) => id,
        Err(why) => return down(why),
    };
    *phones.identity.lock() = Some(id.clone());

    let signed = app.trust().team_signed();
    let here = |ip: IpAddr| Network { interface: "lo0".into(), index: 0, ip };
    let wanted = match signed {
        true => machine.networks().into_iter().filter(|n| private(n.ip)).collect(),
        false => vec![here(Ipv4Addr::LOCALHOST.into()), here(Ipv6Addr::LOCALHOST.into())],
    };
    l.close(|d| wanted.contains(&d.network) && !d.task.is_finished());
    if wanted.is_empty() {
        l.ads.clear();
        return down("This Mac isn't on a local network.".into());
    }
    let https = signed || app.cfg.phones.local_https;
    let visit = Arc::new(Visit { app: phones.app(), id: id.clone(), https, local: !signed, guests: l.guests.clone() });
    let failed = open_all(app, l, &*machine, &visit, &wanted, signed);
    let Some(port) = l.doors.first().map(|d| d.port) else {
        l.ads.clear();
        return down(failed.unwrap_or_else(|| "Phones can't connect to this Mac.".into()));
    };
    let url = match signed {
        true => format!("https://{}", SocketAddr::new(best(&l.doors, machine.main_address()), port)),
        false => format!("http{}://localhost:{port}", if https { "s" } else { "" }),
    };
    // Without a network address there's nothing to advertise and nothing the firewall looks at.
    let unfound = if signed { advertise(app, l, &*machine, &id, port) } else { None };
    if signed && machine.blocked() {
        let why = "The macOS firewall is blocking Taskboard. Allow it in System Settings › Network › Firewall.";
        return (Status { state: State::Down, why: Some(why.into()), url: Some(url) }, true);
    }
    let soon = failed.is_some() && signed || unfound.is_some();
    (Status { state: State::Healthy, why: unfound, url: Some(url) }, soon)
}

/// Listens on every wanted address that isn't yet, all on one port: the one in use, the one in the
/// config, or the last one used, moving on when another app has it. Returns why an address couldn't be
/// listened on.
fn open_all(app: &App, l: &mut Listener, machine: &dyn Machine, visit: &Arc<Visit>, wanted: &[Network], signed: bool) -> Option<String> {
    let missing: Vec<&Network> = wanted.iter().filter(|n| !l.doors.iter().any(|d| d.network == **n)).collect();
    if missing.is_empty() {
        return None;
    }
    let saved = || app.db.get_setting(SAVED_PORT).ok().flatten().and_then(|p| p.parse::<u16>().ok());
    let ports: Vec<u16> = match (l.doors.first(), app.cfg.phones.port) {
        (Some(d), _) => vec![d.port],
        (None, Some(port)) => vec![port],
        (None, None) => saved().into_iter().chain(signed.then_some(PORT)).chain([0, 0, 0]).collect(),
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
                Err(e) => why = why.or(Some(format!("Phones can't connect to this Mac: {e}."))),
            }
        }
        if taken && i + 1 < ports.len() {
            continue;
        }
        for (n, s) in sockets {
            if let Err(e) = l.open(visit, n, s) {
                why = Some(format!("Phones can't connect to this Mac: {e}."));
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
        (Some(n.ip) != main, made_up, !n.interface.starts_with("en"), n.ip.is_ipv6(), n.index, n.ip)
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
    Some("Phones may not find this Mac again after its address changes. Allow Taskboard in System Settings › Privacy & Security › Local Network.".into())
}

/// The "phones" thread.
pub fn watch(app: Arc<App>) {
    let routes = crate::phone_net::Routes::open();
    while !app.stopping() {
        let soon = apply(&app);
        let state = app.phone_access.status.lock().state;
        let wait = match state {
            State::Off => Duration::from_secs(3600),
            _ if soon => Duration::from_secs(10),
            _ => Duration::from_secs(60),
        };
        let mut fds = vec![app.phone_access.wake.fd()];
        if state != State::Off {
            fds.push(routes.fd());
            fds.extend(app.phone_access.listener.lock().ads.iter().map(|(_, ad)| ad.fd()));
        }
        wait_for_news(&app, &routes, &fds, wait);
    }
    apply(&app);
}

/// Returns after `wait`, or once there's a reason to look again.
fn wait_for_news(app: &App, routes: &crate::phone_net::Routes, fds: &[RawFd], wait: Duration) {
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
        Some(Place { guests: visit.guests.clone(), n: *last, leave })
    }

    /// A request of its was accepted: it may stay, while there's room.
    fn welcome(&self) {
        let mut guests = self.guests.0.lock();
        let room = guests.1.iter().filter(|g| g.known).count() < MOST;
        if let Some(g) = guests.1.iter_mut().find(|g| g.n == self.n) {
            g.known |= room;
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

/// Takes one address's connections until the task is stopped, which ends them too. `_here` comes first
/// so that it's dropped last, after the socket.
async fn serve(_here: mpsc::Sender<()>, visit: Arc<Visit>, socket: tokio::net::TcpListener) {
    let mut open = JoinSet::new();
    loop {
        tokio::select! {
            next = socket.accept() => match next {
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
            Some(app) => answer(app.clone(), req.map(Body::new)).await,
            None => Err(Code::Failed),
        };
        let mut res = match res {
            Ok(res) => {
                place.welcome();
                res
            }
            // The connection ends with a refusal.
            Err(code) => {
                let mut res = code.answer(&app.map_or("This Mac".into(), |app| app.phone_access.name()));
                res.headers_mut().insert(axum::http::header::CONNECTION, axum::http::HeaderValue::from_static("close"));
                res
            }
        };
        phone_sign::name_mac(&mut res, &visit.id.mac);
        Ok::<_, std::convert::Infallible>(res)
    });
    let mut http = hyper::server::conn::http1::Builder::new();
    let _ = http.timer(TokioTimer::new()).header_read_timeout(SLOWEST).serve_connection(TokioIo::new(stream), answer).await;
}

/// Answers one request from a phone. The board's other routes aren't here: anything not named is refused.
async fn answer(app: Arc<App>, req: Request<Body>) -> Result<Response<Body>, Code> {
    let (head, body) = req.into_parts();
    match (head.uri.path(), &head.method) {
        (PAIR, &Method::POST) => {}
        (PAIR, _) => return Err(Code::WrongMethod),
        _ => return Err(Code::NotListed),
    }
    let body = tokio::time::timeout(SLOWEST, read_body(body)).await.map_err(|_| Code::BadRequest("The request took too long to arrive.".into()))??;
    let app_too = app.clone();
    let wait = tokio::task::spawn_blocking(move || {
        let target = head.uri.path_and_query().map_or("", |t| t.as_str());
        crate::phone_pair::ask(&app_too, &head.headers, head.method.as_str(), target, &body)
    });
    let wait = wait.await.map_err(|_| Code::Failed)??;
    Ok(crate::phone_pair::stream(app, wait))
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
        let visit = Visit { app: Arc::downgrade(&app), id, https: true, local, guests: Default::default() };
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
}

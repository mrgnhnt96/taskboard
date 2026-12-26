//! What the app does its own way on Linux: one app per board, links passed from one launch to the
//! next, and handing files to the desktop.
//!
//! The app listens on an abstract Unix socket named after its user and the board's data folder. There
//! is no file to be left behind: the name goes with the process, however it ends. A launch that finds
//! the name taken hands its links to the app holding it, which comes to the front, and goes. Every user
//! on the machine shares these names, so each end checks that the other is the same user.
//!
//! A link can act (`?do=start`), and the board takes what this app does for its owner's own click. Midna's
//! link menus send such links on purpose, but so can any program a terminal runs. So a link's act counts only
//! when no agent or Midna terminal started the launch that sent it, as the daemon judges the app itself
//! ([`taskboardd::apporigin::linux`], which also says what that can't stop).
use std::io::{ErrorKind, Read, Write};
use std::os::fd::AsRawFd;
use std::os::linux::net::SocketAddrExt;
use std::os::unix::net::{SocketAddr, UnixListener, UnixStream};
use std::path::{Path, PathBuf};
use std::time::Duration;

use taskboardd::apporigin::linux::Process;

use crate::app::{link_act, without_act};

/// How long either end waits for the other.
const TIMEOUT: Duration = Duration::from_secs(2);
/// The most one launch can hand over.
const CAP: u64 = 64 * 1024;

/// What [`claim`] decided.
pub enum Claim {
    /// This is the board's one app: what other launches send arrives at the socket.
    First(UnixListener),
    /// Another app had it, and took the links.
    HandedOver,
    /// The name can't be had, or its holder didn't answer; run anyway.
    Alone,
}

/// The links among a launch's arguments: what the desktop passes for a clicked `<scheme>://` link.
pub fn links(args: &[String]) -> Vec<String> {
    args.iter().skip(1).filter(|a| a.contains("://")).cloned().collect()
}

/// Become this board's one app, or hand `msgs` (links, or none: come to the front) to the one running.
pub fn claim(msgs: &[String]) -> Claim {
    claim_named(&app_name(), msgs)
}

/// The name this board's app listens on.
fn app_name() -> String {
    let data = taskboardd::config::Config::load().map(|c| c.data).unwrap_or_else(|_| taskboardd::config::default_data_dir());
    // SAFETY: a plain query.
    let uid = unsafe { libc::geteuid() };
    format!("taskboard-app-{uid}-{:016x}", fnv(&data.to_string_lossy()))
}

/// Asks the board's app to quit, and waits until it has. False when it's still there after 10s.
pub fn quit_running() -> bool {
    quit_named(&app_name(), Duration::from_secs(10))
}

fn quit_named(name: &str, wait: Duration) -> bool {
    let until = std::time::Instant::now() + wait;
    loop {
        // Asked again each time: an app that was still starting may not have been listening.
        match send(name, &["--quit".to_string()]) {
            Ok(false) => return true,
            Err(e) => crate::log::info(format!("asking the app to quit: {e}")),
            Ok(true) => {}
        }
        if std::time::Instant::now() >= until {
            return false;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
}

fn claim_named(name: &str, msgs: &[String]) -> Claim {
    let why = match SocketAddr::from_abstract_name(name).and_then(|a| UnixListener::bind_addr(&a)) {
        Ok(l) => return Claim::First(l),
        Err(e) if e.kind() == ErrorKind::AddrInUse => match send(name, msgs) {
            Ok(true) => return Claim::HandedOver,
            Ok(false) => "it's another user's, or just closed".to_string(),
            Err(e) => e.to_string(),
        },
        Err(e) => e.to_string(),
    };
    crate::log::info(format!("couldn't be the board's one app: {why}"));
    Claim::Alone
}

/// FNV-1a: the same in every build, unlike std's hasher.
fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3))
}

/// Is the other end of `s` run by this user?
fn same_user(s: &UnixStream) -> bool {
    let mut cred = libc::ucred { pid: 0, uid: u32::MAX, gid: u32::MAX };
    let mut len = size_of::<libc::ucred>() as libc::socklen_t;
    // SAFETY: `cred` and `len` are ours, and `len` is `cred`'s size.
    let ok = unsafe { libc::getsockopt(s.as_raw_fd(), libc::SOL_SOCKET, libc::SO_PEERCRED, (&raw mut cred).cast(), &mut len) } == 0;
    // SAFETY: a plain query.
    ok && cred.uid == unsafe { libc::geteuid() }
}

/// Hands `msgs` to the app listening on `name`. False when there's none, or it's another user's.
fn send(name: &str, msgs: &[String]) -> std::io::Result<bool> {
    let mut s = match UnixStream::connect_addr(&SocketAddr::from_abstract_name(name)?) {
        Ok(s) => s,
        Err(e) if e.kind() == ErrorKind::ConnectionRefused => return Ok(false),
        Err(e) => return Err(e),
    };
    if !same_user(&s) {
        return Ok(false);
    }
    s.set_write_timeout(Some(TIMEOUT))?;
    s.set_read_timeout(Some(TIMEOUT))?;
    s.write_all(msgs.join("\n").as_bytes())?;
    s.shutdown(std::net::Shutdown::Write)?;
    // Wait until it has them (it closes its end): this process goes next.
    let _ = s.read(&mut [0u8; 1]);
    Ok(true)
}

/// `msgs` as the app may take them from their sender: one that isn't its owner (`Err` says why) can open a
/// link's task or goal, not act on it. The sender is only looked at when a link acts.
fn allowed(msgs: Vec<String>, sender: impl FnOnce() -> Result<(), String>) -> Vec<String> {
    if !msgs.iter().any(|m| link_act(m)) {
        return msgs;
    }
    let Err(why) = sender() else { return msgs };
    crate::log::info(format!("a link was opened but not acted on, which only the owner may: {why}"));
    msgs.into_iter().map(|m| if link_act(&m) { without_act(&m) } else { m }).collect()
}

/// Passes what each later launch hands over on to `tx`, on a thread of its own.
pub fn listen(listener: UnixListener, tx: async_channel::Sender<Vec<String>>) {
    let _ = std::thread::Builder::new().name("links".into()).spawn(move || {
        for s in listener.incoming() {
            let Ok(s) = s else {
                // Out of file descriptors, say: don't spin.
                std::thread::sleep(Duration::from_millis(200));
                continue;
            };
            if !same_user(&s) || s.set_read_timeout(Some(TIMEOUT)).is_err() {
                continue;
            }
            let sender = Process::of(s.as_raw_fd());
            let mut body = String::new();
            if (&s).take(CAP).read_to_string(&mut body).is_err() {
                continue;
            }
            let msgs = body.lines().map(str::trim).filter(|l| !l.is_empty()).map(str::to_string).collect();
            // `s` stays open until this is done: the sender waits for that, and has to be there to be looked at.
            let msgs = allowed(msgs, || sender.as_ref().ok_or("what sent it can't be read")?.outside());
            if tx.send_blocking(msgs).is_err() {
                return;
            }
        }
    });
}

/// Opens a file or folder in what the desktop opens it with, off the calling thread.
pub fn open(path: &Path) {
    let path = path.to_path_buf();
    std::thread::spawn(move || xdg_open(&path));
}

/// Waits for `xdg-open`, which some desktops keep around as long as the program it started.
fn xdg_open(path: &Path) {
    match std::process::Command::new("xdg-open").arg(path).stdin(std::process::Stdio::null()).status() {
        Ok(s) if s.success() => {}
        Ok(s) => crate::log::info(format!("couldn't open {} (xdg-open: {s})", path.display())),
        Err(e) => crate::log::info(format!("couldn't open {} (xdg-open: {e})", path.display())),
    }
}

/// Shows `path` selected in the desktop's file manager; with none that can, opens its folder.
pub fn reveal(path: &Path) {
    if let Err(e) = show_items(path) {
        crate::log::info(format!("no file manager to show {} in: {e}", path.display()));
        xdg_open(path.parent().unwrap_or(path));
    }
}

fn show_items(path: &Path) -> zbus::Result<()> {
    let bus = zbus::blocking::Connection::session()?;
    let uris = [file_uri(path)];
    bus.call_method(Some("org.freedesktop.FileManager1"), "/org/freedesktop/FileManager1", Some("org.freedesktop.FileManager1"), "ShowItems", &(&uris[..], ""))?;
    Ok(())
}

fn file_uri(path: &Path) -> String {
    use std::os::unix::ffi::OsStrExt;
    let mut uri = String::from("file://");
    for b in path.as_os_str().as_bytes() {
        match b {
            b'/' | b'-' | b'_' | b'.' | b'~' => uri.push(*b as char),
            b if b.is_ascii_alphanumeric() => uri.push(*b as char),
            b => uri.push_str(&format!("%{b:02X}")),
        }
    }
    uri
}

/// The app's own folder for what it remembers between launches.
pub fn state_dir() -> PathBuf {
    taskboardd::config::xdg("XDG_STATE_HOME", "~/.local/state").join("com.mrgnhnt.taskboard")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_second_launch_hands_its_links_to_the_first() {
        let name = format!("taskboard-app-test-{}", std::process::id());
        let link = "taskboard://task/T3".to_string();
        assert!(!send(&name, std::slice::from_ref(&link)).unwrap(), "nothing listens yet");
        let Claim::First(listener) = claim_named(&name, &[]) else { panic!("the name is free") };
        let (tx, rx) = async_channel::unbounded();
        listen(listener, tx);
        for msgs in [vec![link.clone(), "taskboard://goal/G1".into()], vec![]] {
            assert!(matches!(claim_named(&name, &msgs), Claim::HandedOver));
            assert_eq!(rx.recv_blocking().unwrap(), msgs);
        }
    }

    #[test]
    fn only_the_owners_links_act() {
        let msgs = |links: &[&str]| links.iter().map(|l| l.to_string()).collect::<Vec<_>>();
        let acts = msgs(&["taskboard://task/T3?do=start", "taskboard://goal/G1?view=backlog", "taskboard://x#/goal/G1?do=run"]);
        assert_eq!(allowed(acts.clone(), || Ok(())), acts);
        assert_eq!(
            allowed(acts, || Err("midnad (pid 4) started it".into())),
            msgs(&["taskboard://task/T3", "taskboard://goal/G1?view=backlog", "taskboard:///goal/G1"])
        );
        let plain = msgs(&["taskboard://task/T3", "--quit"]);
        assert_eq!(allowed(plain.clone(), || panic!("nothing acts")), plain);
    }

    /// The launch [`a_launch_an_agent_started_cannot_act`] starts; nothing without its name to send to.
    #[test]
    fn hand_over_from_a_process_of_its_own() {
        let Ok(name) = std::env::var("TASKBOARD_TEST_HAND_OVER") else { return };
        assert!(send(&name, &["taskboard://task/T3?do=start".to_string()]).unwrap());
    }

    /// Whatever the listening process itself started counts as an agent's, as the daemon's children do.
    #[test]
    fn a_launch_an_agent_started_cannot_act() {
        let name = format!("taskboard-app-test-agent-{}", std::process::id());
        let Claim::First(listener) = claim_named(&name, &[]) else { panic!("the name is free") };
        let (tx, rx) = async_channel::unbounded();
        listen(listener, tx);
        let sent = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", "linux::tests::hand_over_from_a_process_of_its_own"])
            .env("TASKBOARD_TEST_HAND_OVER", &name)
            .output()
            .unwrap();
        assert!(sent.status.success(), "{}", String::from_utf8_lossy(&sent.stdout));
        assert_eq!(rx.try_recv().unwrap(), vec!["taskboard://task/T3"]);
    }

    #[test]
    fn quitting_waits_until_the_app_is_gone() {
        let name = format!("taskboard-app-test-quit-{}", std::process::id());
        assert!(quit_named(&name, Duration::ZERO), "nothing runs");
        let Claim::First(listener) = claim_named(&name, &[]) else { panic!("the name is free") };
        let (go, gone) = std::sync::mpsc::channel::<()>();
        let app = std::thread::spawn(move || {
            let mut asked = String::new();
            (&listener.accept().unwrap().0).read_to_string(&mut asked).unwrap();
            gone.recv().unwrap();
            asked
        });
        assert!(!quit_named(&name, Duration::ZERO), "asked, but still there");
        go.send(()).unwrap();
        assert_eq!(app.join().unwrap(), "--quit");
        assert!(quit_named(&name, Duration::from_secs(5)));
    }

    #[test]
    fn links_are_the_arguments_with_a_scheme() {
        let args = ["app", "--after", "taskboard://task/T3", "x"].map(String::from);
        assert_eq!(links(&args), vec!["taskboard://task/T3"]);
        assert!(links(&["taskboard://app".to_string()]).is_empty(), "the program itself isn't one");
    }

    #[test]
    fn a_file_uri_escapes_what_a_uri_cannot_hold() {
        assert_eq!(file_uri(Path::new("/home/alex/My board#1.zip")), "file:///home/alex/My%20board%231.zip");
    }
}

//! Linux: is the process on the other end of the app socket the app as its owner opened it?
//!
//! Linux has no code signatures and no audit token, so the answer is put together from what the kernel
//! says of the peer. All of this has to hold, and whatever can't be read is a no:
//! - It runs as this user (`SO_PEERCRED`).
//! - Its pid is held by a pidfd from when it connected until the answer is in ([`Process`]), so each
//!   `/proc` read below is about the process that connected, not a later one with its pid.
//! - It runs the released app: the bytes of `/proc/<pid>/exe` end in a signature ([`super::signature`]) by
//!   the key this daemon was built with ([`app_key`]). The file's name and place count for nothing: the
//!   .deb's app and the one in an AppImage's mount, which moves at each launch, pass the same check, and
//!   a renamed copy of another program doesn't. A daemon built without the key takes nobody for the app.
//! - It wasn't started by an agent ([`outside`]): none of its ancestors, up to init, is Midna's daemon or
//!   terminals, Claude or taskboardd; it isn't in midnad's or taskboardd's systemd service; its environment
//!   isn't one of Midna's terminals' or Claude's; and nothing traces it. midnad takes in the orphans of its
//!   terminals (it's their subreaper), so a process that detached there (`setsid`, `nohup`, a double fork)
//!   still has midnad for an ancestor. The environment and the service tell one whose midnad is gone.
//!
//! # What this can't stop
//!
//! Agents run as the owner's own user, and Linux puts no wall between two programs of one user. This tells
//! the app from an agent that goes about its work: its shells, scripts, `tb`, whatever it starts or leaves
//! running. It doesn't stop a program written to get around it, which can:
//! - start the real app outside of its own processes (`systemd-run --user`, D-Bus, cron) and then drive its
//!   window: under X11 any program can send it clicks and keys;
//! - open a link that acts (`taskboard://task/T3?do=start`) from outside in the same way: the running app checks
//!   that no agent started whatever hands it the link, as this checks the app;
//! - get its code into the app it starts that way (`LD_PRELOAD`, `LD_LIBRARY_PATH`, a toolkit's module
//!   folder), or into the running app with `ptrace` where `kernel.yama.ptrace_scope` is 0;
//! - from outside in the same way, connect and send a request, then `exec` the real app before it's read;
//! - go by another name with its executable hidden (`prctl(PR_SET_DUMPABLE, 0)`) and start the app itself, with
//!   none of Midna's or Claude's marks in its environment: such an ancestor is known by its name and command
//!   line alone ([`executable`]);
//! - use an older release of the app, whose signature is as good, or serve a changing file over FUSE;
//! - leave the daemon out of it: change the board's SQLite file or config.toml, or run a daemon of its own in
//!   this one's place.
//!
//! Root can do all of that and more. Before Linux 6.5 the kernel names the peer by pid alone, so the pid could
//! be another process's if the peer exits between connecting and being held; before 5.3 nothing can be held,
//! and nobody is the app. Where `/proc` hides processes (`hidepid`), nobody is either.

use std::fs::File;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use parking_lot::Mutex;

use super::signature;
use crate::leftovers::{parse_stat, words};

/// The public half of the key that signs the app, the one updates are signed with
/// (`TASKBOARD_UPDATE_PUBKEY` when this was built). A debug build takes one from `TASKBOARD_APP_PUBKEY` when
/// it runs instead, for the tests; a release that did would take the key of whoever starts it.
pub fn app_key() -> Option<[u8; 32]> {
    if cfg!(debug_assertions) {
        return signature::public_key(&std::env::var("TASKBOARD_APP_PUBKEY").ok()?);
    }
    option_env!("TASKBOARD_UPDATE_PUBKEY").and_then(signature::public_key)
}

/// A process that connected to the app socket. While `held` says it's alive, `pid` is its own.
#[derive(Debug)]
pub struct Process {
    pid: i32,
    held: OwnedFd,
}

impl Process {
    /// The process that connected `sock`. None for another user's, for one outside this pid namespace, and
    /// when the kernel can't hold it.
    pub fn of(sock: RawFd) -> Option<Arc<Process>> {
        let cred: libc::ucred = sockopt(sock, libc::SO_PEERCRED).ok()?;
        if cred.pid <= 0 || cred.uid != unsafe { libc::geteuid() } {
            return None;
        }
        // Linux 6.5 has a pidfd of the very process that connected. Only a kernel without the option
        // gets the pid opened instead: any other failure says the process is gone.
        let fd = match sockopt::<libc::c_int>(sock, libc::SO_PEERPIDFD) {
            Ok(fd) => fd,
            Err(e) if e.raw_os_error() == Some(libc::ENOPROTOOPT) => pidfd_open(cred.pid),
            Err(_) => -1,
        };
        // SAFETY: the kernel just made this descriptor for this call.
        (fd >= 0).then(|| Arc::new(Process { pid: cred.pid, held: unsafe { OwnedFd::from_raw_fd(fd) } }))
    }

    /// `Ok` when it still runs and nothing says an agent started it ([`outside`]); else what does. The app asks
    /// this about whoever hands it a link that acts.
    pub fn outside(&self) -> Result<(), String> {
        outside(self.pid)?;
        // Last: what was read above was this process's only if it still runs.
        if self.alive() { Ok(()) } else { Err("what sent it is gone".into()) }
    }

    /// Whether it still runs: a pidfd becomes readable when its process exits.
    fn alive(&self) -> bool {
        let mut p = libc::pollfd { fd: self.held.as_raw_fd(), events: libc::POLLIN, revents: 0 };
        unsafe { libc::poll(&mut p, 1, 0) == 0 }
    }
}

fn pidfd_open(pid: i32) -> libc::c_int {
    unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) as libc::c_int }
}

fn sockopt<T: Copy>(sock: RawFd, name: libc::c_int) -> std::io::Result<T> {
    let mut v = std::mem::MaybeUninit::<T>::zeroed();
    let mut len = std::mem::size_of::<T>() as libc::socklen_t;
    if unsafe { libc::getsockopt(sock, libc::SOL_SOCKET, name, v.as_mut_ptr().cast(), &mut len) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    if len as usize != std::mem::size_of::<T>() {
        return Err(std::io::ErrorKind::InvalidData.into());
    }
    // SAFETY: the kernel filled all of it, and T is a plain C value.
    Ok(unsafe { v.assume_init() })
}

/// Why a peer isn't the owner's app.
#[derive(Debug, PartialEq)]
pub enum No {
    /// It runs some other program, or can't be read.
    NotTheApp,
    /// It is the app, but not as its owner opened it.
    Agent(String),
}

/// Whether `p` is the app signed with `key`, opened by its owner.
pub fn check(p: &Process, key: &[u8; 32]) -> Result<(), No> {
    if !runs_the_app(p.pid, key) {
        return Err(No::NotTheApp);
    }
    outside(p.pid).map_err(No::Agent)?;
    // Last: what was read above was this process's only if it still runs.
    if p.alive() { Ok(()) } else { Err(No::NotTheApp) }
}

/// The board log's line about the app being refused, once for each process of it.
pub fn why_refused(p: &Process, key: &[u8; 32]) -> Option<String> {
    static TOLD: Mutex<Vec<i32>> = Mutex::new(vec![]);
    let No::Agent(why) = check(p, key).err()? else { return None };
    let mut told = TOLD.lock();
    if told.contains(&p.pid) {
        return None;
    }
    told.push(p.pid);
    Some(format!("the app (pid {}) can't do what only its owner may: {why}. Quit it and open it from the applications menu.", p.pid))
}

/// A process found to run the signed app. The app makes many requests, and reading all of it takes a while.
/// The start time tells the process from a later one with its pid; the rest, from another program it became.
/// The change time is the kernel's own, unlike the modification time, which anyone can set.
#[derive(Clone, PartialEq)]
struct Seen {
    pid: i32,
    start: i64,
    /// Device, inode, size, change time.
    file: (u64, u64, u64, i64, i64),
    key: [u8; 32],
}

/// Whether `pid` runs an executable signed with `key`.
fn runs_the_app(pid: i32, key: &[u8; 32]) -> bool {
    static SEEN: Mutex<Vec<Seen>> = Mutex::new(vec![]);
    // This opens the file the process runs, even when its path names another by now, or nothing.
    let Ok(mut exe) = File::open(format!("/proc/{pid}/exe")) else { return false };
    // Most callers aren't the app, and end here.
    if signature::read(&mut exe).is_none() {
        return false;
    }
    let (Ok(m), Some((_, stat))) = (exe.metadata(), stat(pid)) else { return false };
    let this = Seen { pid, start: stat.start, file: (m.dev(), m.ino(), m.len(), m.ctime(), m.ctime_nsec()), key: *key };
    if SEEN.lock().contains(&this) {
        return true;
    }
    let ok = signature::verify(&mut exe, key).unwrap_or(false);
    if ok {
        let mut seen = SEEN.lock();
        seen.push(this);
        if seen.len() > 16 {
            seen.remove(0);
        }
    }
    ok
}

fn stat(pid: i32) -> Option<(String, crate::leftovers::Stat)> {
    parse_stat(&String::from_utf8_lossy(&std::fs::read(format!("/proc/{pid}/stat")).ok()?))
}

/// Programs whose children are never the owner's app, by how their names start.
const AGENTS: [&str; 4] = ["midnad", "midna-pty", "claude", "taskboardd"];
/// What Claude Code runs in when it isn't a program of its own.
const RUNTIMES: [&str; 3] = ["node", "bun", "deno"];
/// Set in every terminal of Midna's, and in whatever Claude Code runs.
const MARKS: [&str; 2] = ["MIDNA_SESSION=", "CLAUDECODE="];
/// No app is this many processes below init.
const LONGEST_LINE: usize = 256;

/// `Ok` when nothing says an agent started `pid`; else what does.
pub fn outside(pid: i32) -> Result<(), String> {
    // An ancestor that exits while this reads leaves a gap: read again, rather than refuse the app for a
    // launcher that was just finishing.
    let line = (0..5).find_map(|_| ancestors(pid)).ok_or("what started it can't be read")?;
    if let Some(a) = line.iter().find(|a| a.pid == std::process::id() as i32 || a.is_an_agents()) {
        return Err(format!("{} (pid {}) started it", a.name, a.pid));
    }
    let read = |what: &str| std::fs::read(format!("/proc/{pid}/{what}")).map_err(|_| format!("its {what} can't be read"));
    if let Some(unit) = agents_unit(&String::from_utf8_lossy(&read("cgroup")?)) {
        return Err(format!("it's in the service {unit}"));
    }
    if words(&read("environ")?).iter().any(|w| MARKS.iter().any(|m| w.starts_with(m))) {
        return Err("it was started from a Midna terminal or by Claude".into());
    }
    match tracer(&String::from_utf8_lossy(&read("status")?)) {
        Some(0) => Ok(()),
        Some(by) => Err(format!("another process (pid {by}) is tracing it")),
        None => Err("its status can't be read".into()),
    }
}

/// A process above the peer.
#[derive(Debug, Default)]
struct Ancestor {
    pid: i32,
    /// The name it goes by, which the kernel cuts at 15 characters.
    name: String,
    /// Its executable, when the kernel shows it ([`executable`]).
    exe: Option<PathBuf>,
    /// Its command line.
    line: Vec<String>,
}

impl Ancestor {
    /// Whether it's Midna's daemon or terminals, Claude or taskboardd.
    fn is_an_agents(&self) -> bool {
        let file = |p: Option<&Path>| p.and_then(Path::file_name).unwrap_or_default().to_string_lossy().into_owned();
        let called = [self.name.clone(), file(self.exe.as_deref()), file(self.line.first().map(Path::new))];
        let named = |names: &[&str]| names.iter().any(|n| called.iter().any(|c| c.starts_with(n)));
        // Claude Code's own installer names the executable after its version.
        let versioned = self.exe.as_ref().is_some_and(|e| e.to_string_lossy().contains("/claude/versions/"));
        named(&AGENTS) || versioned || named(&RUNTIMES) && self.line.iter().any(|w| w.to_lowercase().contains("claude"))
    }
}

/// The processes above `pid`, nearest first, all the way up to init. None when any of them can't be read,
/// or when the line ends before init: what's further up could be a terminal.
fn ancestors(pid: i32) -> Option<Vec<Ancestor>> {
    let mut line: Vec<Ancestor> = vec![];
    let (mut child, mut parent) = (pid, i32::try_from(stat(pid)?.1.ppid).ok()?);
    while child != 1 {
        if parent <= 0 || line.len() >= LONGEST_LINE {
            return None;
        }
        let (name, up) = stat(parent)?;
        let a = Ancestor { pid: parent, name, exe: executable(parent)?, line: words(&std::fs::read(format!("/proc/{parent}/cmdline")).ok()?) };
        // Still the parent, so what was just read is the parent's and not a later process's.
        if stat(child)?.1.ppid != i64::from(parent) {
            return None;
        }
        line.push(a);
        (child, parent) = (parent, i32::try_from(up.ppid).ok()?);
    }
    Some(line)
}

/// The path `pid` runs. `Some(None)` when the kernel keeps it from this user, as it does for another user's
/// process, for sshd's, and for a desktop session's when it may do more than this daemon (systemd gives some
/// the right to set a wake-up alarm). Refusing those would refuse the app on most desktops, so such an
/// ancestor goes by its name and command line, which anyone can read. None when it can't be read otherwise.
fn executable(pid: i32) -> Option<Option<PathBuf>> {
    match std::fs::read_link(format!("/proc/{pid}/exe")) {
        Ok(p) => Some(Some(p)),
        Err(e) => (e.kind() == std::io::ErrorKind::PermissionDenied).then_some(None),
    }
}

/// The service of midnad's or taskboardd's that a `/proc/<pid>/cgroup` is in, if it's in one.
fn agents_unit(cgroup: &str) -> Option<&str> {
    let ours = |part: &&str| *part == crate::systemd::UNIT || part.starts_with("com.mrgnhnt.midna.") && part.ends_with("daemon.service");
    cgroup.lines().filter_map(|l| l.splitn(3, ':').nth(2)).flat_map(|path| path.split('/')).find(ours)
}

/// Who traces the process of a `/proc/<pid>/status`: 0 for nobody.
fn tracer(status: &str) -> Option<i32> {
    status.lines().find_map(|l| l.strip_prefix("TracerPid:"))?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    fn ancestor(name: &str, exe: &str, line: &[&str]) -> Ancestor {
        Ancestor { pid: 40, name: name.into(), exe: (!exe.is_empty()).then(|| exe.into()), line: line.iter().map(|w| w.to_string()).collect() }
    }

    #[test]
    fn an_agents_processes_are_known_by_name_or_program() {
        for (name, exe, line) in [
            ("midnad", "/usr/bin/midnad", &["/usr/bin/midnad"][..]),
            ("midnad", "", &[]),
            ("midnad", "/usr/bin/midnad (deleted)", &[]),
            ("midna-pty", "/usr/bin/midna-pty", &[]),
            ("claude", "/home/a/.local/share/claude/versions/2.1.0", &["claude"]),
            ("2.1.0", "/home/a/.local/share/claude/versions/2.1.0", &["claude"]),
            ("renamed", "/opt/claude", &[]),
            ("taskboardd", "/usr/lib/taskboard/taskboardd", &["taskboardd", "serve"]),
            ("node", "/usr/bin/node", &["node", "/usr/lib/node_modules/@anthropic-ai/claude-code/cli.js"]),
            ("MainThread", "/usr/bin/node", &["node", "/home/a/.Claude/x.js"]),
            ("bun", "", &["bun", "claude"]),
            ("MainThread", "", &["/usr/bin/node", "/opt/claude/cli.js"]),
            ("x", "", &["/usr/bin/midnad"]),
        ] {
            assert!(ancestor(name, exe, line).is_an_agents(), "{name} {exe} {line:?}");
        }
        for (name, exe, line) in [
            ("systemd", "", &["/usr/lib/systemd/systemd", "--user"][..]),
            ("gnome-shell", "/usr/bin/gnome-shell", &["/usr/bin/gnome-shell"]),
            ("midna-app", "/usr/bin/midna-app", &["midna-app"]),
            ("node", "/usr/bin/node", &["node", "/srv/menu.js"]),
            ("bash", "/usr/bin/bash", &["bash", "/home/claude/open.sh"]),
        ] {
            assert!(!ancestor(name, exe, line).is_an_agents(), "{name} {exe} {line:?}");
        }
    }

    #[test]
    fn the_line_goes_all_the_way_to_init() {
        let me = std::process::id() as i32;
        let line = (0..5).find_map(|_| ancestors(me)).expect("readable");
        assert_eq!(line[0].pid, std::os::unix::process::parent_id() as i32);
        assert_eq!(line.last().unwrap().pid, 1);
        assert!(ancestors(i32::MAX).is_none(), "a process that isn't there");
    }

    #[test]
    fn the_daemons_own_children_are_refused() {
        let mut child = Command::new("sleep").arg("60").stdin(Stdio::null()).spawn().unwrap();
        let of = outside(child.id() as i32);
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(of.unwrap_err().contains(&format!("(pid {}) started it", std::process::id())));
        assert_eq!(outside(child.id() as i32).unwrap_err(), "what started it can't be read", "once it's gone");
    }

    #[test]
    fn midnads_and_taskboardds_services_are_told_from_others() {
        let at = |unit: &str| format!("0::/user.slice/user-1000.slice/user@1000.service/app.slice/{unit}\n");
        for unit in ["com.mrgnhnt.midna.daemon.service", "com.mrgnhnt.midna.dev.daemon.service", crate::systemd::UNIT] {
            assert_eq!(agents_unit(&at(unit)), Some(unit));
            assert_eq!(agents_unit(&format!("1:cpu:/\n{}", at(&format!("{unit}/below")))), Some(unit));
        }
        for unit in ["app-gnome-taskboard-4242.scope", "app-com.mrgnhnt.taskboard@1.service", "x-com.mrgnhnt.midna.daemon.service"] {
            assert_eq!(agents_unit(&at(unit)), None);
        }
    }

    #[test]
    fn a_tracer_is_read() {
        assert_eq!(tracer("Name:\tx\nTracerPid:\t0\nUid:\t1\n"), Some(0));
        assert_eq!(tracer("TracerPid:\t812\n"), Some(812));
        assert_eq!(tracer("Name:\tx\n"), None);
    }

    #[test]
    fn the_peer_is_held_and_seen_to_exit() {
        let (a, _b) = std::os::unix::net::UnixStream::pair().unwrap();
        let p = Process::of(a.as_raw_fd()).expect("this process");
        assert_eq!(p.pid, std::process::id() as i32);
        assert!(p.alive());
        let mut child = Command::new("true").spawn().unwrap();
        let held = pidfd_open(child.id() as i32);
        assert!(held >= 0);
        child.wait().unwrap();
        assert!(!Process { pid: child.id() as i32, held: unsafe { OwnedFd::from_raw_fd(held) } }.alive());
        // This test isn't signed.
        assert_eq!(check(&p, &[7; 32]), Err(No::NotTheApp));
        assert_eq!(why_refused(&p, &[7; 32]), None);
    }
}

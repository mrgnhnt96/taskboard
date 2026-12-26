//! Windows: is the process on the other end of the app socket the owner's Taskboard app?
//!
//! The app isn't signed on Windows, so this puts the answer together from what the kernel says about
//! the process that connected. All of it must hold, and anything that can't be read counts as no:
//! - **Which process**: `app.sock` is an AF_UNIX socket, and the kernel names the process that
//!   connected (`SIO_AF_UNIX_GETPEERPID`). A named pipe has the same question to ask, but its answer
//!   can be faked by opening the pipe through this machine's own file sharing (SMB). The process is
//!   opened as soon as the connection is taken and held as long as the connection is, so its pid
//!   can't go to another one meanwhile ([`Process`], [`Peer`](super::Peer)).
//! - It runs as this user ([`Process::same_user`]).
//! - It runs the installed app: the `taskboard-app.exe` beside this daemon. The kernel compares the
//!   file itself with the one the process was made from ([`Process::runs`]), so a copy with the same
//!   name elsewhere isn't it, nor is a program whose file was since swapped for the app. The file is
//!   opened anew for each check, so after an update it's the new app.
//! - It was started from the desktop: its line of parents leads to Windows Explorer, and nothing in
//!   the line is Midna's daemon or terminals, Claude, or this daemon ([`from_desktop`]). Windows
//!   doesn't give an orphan a new parent, so the line of a process whose launcher has exited stops
//!   there: it never gets to Explorer, and is refused. That is what a detached process looks like.
//!   The app starts itself again after an update or an install as Explorer's child for this reason,
//!   when it came from the desktop itself (`win::spawn_from_desktop` in the app).
//!
//! A process that passed once keeps passing while it runs: neither its file nor its parent can change,
//! and Explorer may be restarted, or an update may move the file aside, while the app is open.
//!
//! What this can't stop. Agents run as the owner's own user, and Windows puts no wall between two
//! programs of one user, so a program written to get around this can:
//! - replace `taskboard-app.exe` or `taskboardd.exe` in the install folder, which that user can write
//!   to, or put a DLL there that the app loads;
//! - write into the running app's memory, take over a handle of its, or click in its window;
//! - have Explorer start the app, or name Explorer as the parent of a process it starts. That only
//!   gets it the real app, so it still needs one of the others to say anything through it;
//! - run Claude or a terminal under another program's name;
//! - edit the board's data folder, with no daemon involved.
//!
//! Signing the app would close the first (the check would be for the signature, as on a Mac) and the
//! daemon could then refuse a changed file. The rest is what running agents as another user is for.
//! What this does stop is every plain way in: a request with the header, with the token file's
//! secret, from a terminal, from an agent's child or script, from `tb`, or from a copy of the app.
use std::ffi::c_void;
use std::fs::File;
use std::io;
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::{AsRawHandle, AsRawSocket, FromRawHandle, FromRawSocket, IntoRawSocket, OwnedHandle};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::mpsc;
use uds_windows::{UnixListener, UnixStream};
use windows_sys::Wdk::System::Threading::{NtQueryInformationProcess, ProcessBasicInformation, ProcessCommandLineInformation, ProcessImageFileMapping};
use windows_sys::Win32::Foundation::{FILETIME, HANDLE, WAIT_TIMEOUT};
use windows_sys::Win32::Networking::WinSock::{SIO_AF_UNIX_GETPEERPID, WSAIoctl};
use windows_sys::Win32::Security::{EqualSid, GetTokenInformation, TOKEN_QUERY, TOKEN_USER, TokenUser};
use windows_sys::Win32::Storage::FileSystem::{FILE_EXECUTE, FILE_READ_ATTRIBUTES, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE, SYNCHRONIZE};
use windows_sys::Win32::System::SystemInformation::GetSystemWindowsDirectoryW;
use windows_sys::Win32::System::Threading::{
    GetProcessTimes, OpenProcess, OpenProcessToken, PROCESS_BASIC_INFORMATION, PROCESS_NAME_WIN32, PROCESS_QUERY_INFORMATION,
    PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE, QueryFullProcessImageNameW, WaitForSingleObject,
};

use super::{Installed, Peer};

/// Programs the app is never started by when its owner starts it. Any name that begins like this
/// counts: an updater renames the program that's running (`claude.exe.old.…`).
const NEVER_THE_OWNER: [&str; 4] = ["midnad", "midna-pty", "claude", "taskboardd"];

/// Programs that run Claude Code from its npm package, whose own name says nothing.
const RUNTIMES: [&str; 3] = ["node", "bun", "deno"];

/// More parents than any real line has.
const LONGEST_LINE: usize = 64;

/// Whether `peer` is the installed app as its owner started it. `Err` says why not.
pub fn is_owner(installed: &Installed, peer: &Process) -> Result<(), String> {
    /// Processes that passed, held so that their pids stay theirs.
    static PASSED: Mutex<Vec<(Installed, Process)>> = Mutex::new(vec![]);
    let mut passed = PASSED.lock().unwrap_or_else(|e| e.into_inner());
    passed.retain(|(_, p)| p.alive());
    if passed.iter().any(|(i, p)| i == installed && p.same(peer)) {
        return Ok(());
    }
    if !peer.same_user() {
        return Err("it runs as another user".into());
    }
    if !peer.runs(&installed.app) {
        return Err(format!("it doesn't run {}", installed.app.display()));
    }
    from_desktop(peer, &installed.shell)?;
    if !peer.alive() {
        return Err("it exited".into());
    }
    passed.push((installed.clone(), peer.clone()));
    if passed.len() > 16 {
        passed.remove(0);
    }
    Ok(())
}

/// Whether `p` was started from the desktop: its line of parents leads to `shell`, with none of the
/// programs an agent runs under anywhere in it.
pub fn from_desktop(p: &Process, shell: &Path) -> Result<(), String> {
    let mut at = p.clone();
    let mut desktop = false;
    for _ in 0..LONGEST_LINE {
        let up = at.parent().and_then(|up| Some((up.name()?, up)));
        let Some((name, up)) = up else {
            return if desktop { Ok(()) } else { Err(format!("it wasn't started from the desktop (nothing can be read above pid {})", at.pid)) };
        };
        if NEVER_THE_OWNER.iter().any(|n| name.starts_with(n)) {
            return Err(format!("{name} (pid {}) started it", up.pid));
        }
        if RUNTIMES.contains(&name.as_str()) && up.command_line().is_none_or(|c| c.to_lowercase().contains("claude")) {
            return Err(format!("Claude Code (pid {}) started it", up.pid));
        }
        desktop = desktop || up.runs(shell);
        at = up;
    }
    Err("its line of parents has no end".into())
}

/// Windows Explorer, which starts what the owner opens from the desktop, the taskbar and the Start
/// menu. Its folder comes from the kernel, not from a variable someone could set.
pub fn explorer() -> Option<PathBuf> {
    let mut buf = [0u16; 512];
    // SAFETY: the call writes at most the length it's given.
    let n = unsafe { GetSystemWindowsDirectoryW(buf.as_mut_ptr(), buf.len() as u32) } as usize;
    (n > 0 && n < buf.len()).then(|| PathBuf::from(String::from_utf16_lossy(&buf[..n])).join("explorer.exe"))
}

/// A process, held open: while this lives, its pid is no other process's.
#[derive(Clone, Debug)]
pub struct Process {
    pub pid: u32,
    handle: Arc<OwnedHandle>,
    /// When it was made, in 100ns ticks.
    started: u64,
}

impl Process {
    pub fn open(pid: u32) -> Option<Process> {
        if pid == 0 {
            return None;
        }
        // Comparing files needs the full right, which another user's or an administrator's process
        // doesn't give; the rest of what's read here makes do with the limited one.
        let handle = [PROCESS_QUERY_INFORMATION, PROCESS_QUERY_LIMITED_INFORMATION].into_iter().find_map(|right| {
            // SAFETY: OpenProcess gives a handle of our own, or null.
            let h = unsafe { OpenProcess(right | PROCESS_SYNCHRONIZE, 0, pid) };
            (!h.is_null()).then(|| unsafe { OwnedHandle::from_raw_handle(h) })
        })?;
        let zero = FILETIME { dwLowDateTime: 0, dwHighDateTime: 0 };
        let (mut made, mut a, mut b, mut c) = (zero, zero, zero, zero);
        // SAFETY: a live handle and four locals to write to.
        if unsafe { GetProcessTimes(handle.as_raw_handle(), &mut made, &mut a, &mut b, &mut c) } == 0 {
            return None;
        }
        let started = (u64::from(made.dwHighDateTime) << 32) | u64::from(made.dwLowDateTime);
        Some(Process { pid, handle: Arc::new(handle), started })
    }

    /// The process that connected `s`, held.
    fn connected(s: &UnixStream) -> Option<Process> {
        let (mut pid, mut got) = (0u32, 0u32);
        // SAFETY: a live socket and a local u32 for the answer. Windows 10 leaves `got` at 0.
        let r = unsafe {
            WSAIoctl(s.as_raw_socket() as usize, SIO_AF_UNIX_GETPEERPID, std::ptr::null(), 0, (&raw mut pid).cast(), 4, &mut got, std::ptr::null_mut(), None)
        };
        if r != 0 {
            return None;
        }
        Process::open(pid)
    }

    fn raw(&self) -> HANDLE {
        self.handle.as_raw_handle()
    }

    fn same(&self, other: &Process) -> bool {
        self.pid == other.pid && self.started == other.started
    }

    fn alive(&self) -> bool {
        // SAFETY: a live handle, opened with the right to wait on it.
        unsafe { WaitForSingleObject(self.raw(), 0) == WAIT_TIMEOUT }
    }

    /// Whether it runs as the user this process does.
    fn same_user(&self) -> bool {
        // SAFETY: a process's pseudo handle is always good.
        let mine = user(unsafe { windows_sys::Win32::System::Threading::GetCurrentProcess() });
        let its = user(self.raw());
        let (Some(mine), Some(its)) = (mine, its) else { return false };
        // SAFETY: both buffers hold a whole TOKEN_USER, whose SID points into the same buffer.
        unsafe { EqualSid((*mine.as_ptr().cast::<TOKEN_USER>()).User.Sid, (*its.as_ptr().cast::<TOKEN_USER>()).User.Sid) != 0 }
    }

    /// Whether the program it runs is the file at `exe`: that very file, compared by the kernel with
    /// the one the process was made from. (The path the kernel gives for a process is only where its
    /// file was once.)
    pub fn runs(&self, exe: &Path) -> bool {
        let file = std::fs::OpenOptions::new()
            .access_mode(FILE_EXECUTE | FILE_READ_ATTRIBUTES | SYNCHRONIZE)
            .share_mode(FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE)
            .open(exe);
        let Ok(file): Result<File, _> = file else { return false };
        let mut h: HANDLE = file.as_raw_handle();
        // SAFETY: this class reads a file handle from the buffer and writes nothing back.
        let st = unsafe {
            NtQueryInformationProcess(self.raw(), ProcessImageFileMapping, (&raw mut h).cast::<c_void>(), size_of::<HANDLE>() as u32, std::ptr::null_mut())
        };
        st == 0
    }

    /// The process that started it, held. None when that one is gone or can't be opened.
    fn parent(&self) -> Option<Process> {
        // SAFETY: plain C data, for which zeroes are a value.
        let mut info: PROCESS_BASIC_INFORMATION = unsafe { std::mem::zeroed() };
        // SAFETY: a live handle and a local of the size given.
        let st = unsafe {
            NtQueryInformationProcess(self.raw(), ProcessBasicInformation, (&raw mut info).cast(), size_of::<PROCESS_BASIC_INFORMATION>() as u32, std::ptr::null_mut())
        };
        if st != 0 {
            return None;
        }
        // Windows keeps the pid of a parent that's gone, which may be a later process's by now.
        Process::open(u32::try_from(info.InheritedFromUniqueProcessId).ok()?).filter(|up| up.started <= self.started)
    }

    /// Its program's file name, in lower case and without `.exe`.
    fn name(&self) -> Option<String> {
        let mut buf = vec![0u16; 32_768];
        let mut len = buf.len() as u32;
        // SAFETY: the call writes at most `len` characters.
        if unsafe { QueryFullProcessImageNameW(self.raw(), PROCESS_NAME_WIN32, buf.as_mut_ptr(), &mut len) } == 0 {
            return None;
        }
        let path = String::from_utf16_lossy(&buf[..len as usize]).to_lowercase();
        let file = path.rsplit('\\').next()?;
        Some(file.strip_suffix(".exe").unwrap_or(file).to_string()).filter(|f| !f.is_empty())
    }

    /// The command line it was started with.
    fn command_line(&self) -> Option<String> {
        let mut buf = vec![0u64; 512];
        for _ in 0..3 {
            let size = (buf.len() * 8) as u32;
            let mut need = 0u32;
            // SAFETY: the call writes at most `size` bytes.
            let st = unsafe { NtQueryInformationProcess(self.raw(), ProcessCommandLineInformation, buf.as_mut_ptr().cast(), size, &mut need) };
            if st == 0 {
                // A UNICODE_STRING (its length in bytes, a u16, first; a pointer 8 bytes in), then the text.
                let chars = (buf[0] & 0xffff) as usize / 2;
                // SAFETY: the pointer the kernel wrote is to `chars` characters inside `buf`.
                return Some(String::from_utf16_lossy(unsafe { std::slice::from_raw_parts(buf[1] as usize as *const u16, chars) }));
            }
            if need <= size {
                return None;
            }
            buf = vec![0u64; (need as usize).div_ceil(8)];
        }
        None
    }
}

/// The TOKEN_USER of the user `process` runs as, in a buffer aligned for it.
fn user(process: HANDLE) -> Option<Vec<u64>> {
    let mut token: HANDLE = std::ptr::null_mut();
    // SAFETY: a live process handle; the token handle is ours to close.
    let token = unsafe {
        if OpenProcessToken(process, TOKEN_QUERY, &mut token) == 0 {
            return None;
        }
        OwnedHandle::from_raw_handle(token)
    };
    // A SID is at most 68 bytes.
    let mut buf = vec![0u64; 32];
    let mut len = 0u32;
    // SAFETY: the call writes at most the size it's given.
    let ok = unsafe { GetTokenInformation(token.as_raw_handle(), TokenUser, buf.as_mut_ptr().cast(), (buf.len() * 8) as u32, &mut len) };
    (ok != 0).then_some(buf)
}

/// The app socket, for `axum::serve`. tokio has no unix sockets on Windows, so a thread takes the
/// connections, and each then goes to tokio as the plain stream socket it is.
pub struct Listener {
    taken: mpsc::UnboundedReceiver<(std::net::TcpStream, Peer)>,
}

/// Binds the app socket at `path`, replacing a stale one. A path Windows can't bind (over 107 bytes)
/// is an error. The file takes the data folder's permissions; who connects is checked anyway.
pub fn bind(path: &Path) -> io::Result<Listener> {
    use std::os::windows::fs::MetadataExt;
    use windows_sys::Win32::Storage::FileSystem::FILE_ATTRIBUTE_REPARSE_POINT;
    match std::fs::symlink_metadata(path) {
        // Windows keeps a socket's file as a reparse point.
        Ok(m) if m.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 => std::fs::remove_file(path)?,
        Ok(_) => return Err(io::Error::other(format!("{} is there and isn't a socket", path.display()))),
        Err(_) => {}
    }
    let listener = UnixListener::bind(path)?;
    // Unbounded, so that the thread is always back in `accept`: a connection that waits there has a
    // process nobody holds yet.
    let (give, taken) = mpsc::unbounded_channel();
    std::thread::Builder::new().name("app-socket".into()).spawn(move || {
        while !give.is_closed() {
            let Ok((s, _)) = listener.accept() else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            // Here and now, before anything is read: the process that connected could exit, and its pid
            // go to another.
            let peer = Peer { audit_token: None, process: Process::connected(&s) };
            // SAFETY: a stream socket that nothing else owns now. Reading, writing and closing don't
            // depend on its address family, and nobody asks it for an address.
            let s = unsafe { std::net::TcpStream::from_raw_socket(s.into_raw_socket()) };
            if s.set_nonblocking(true).is_ok() && give.send((s, peer)).is_err() {
                return;
            }
        }
    })?;
    Ok(Listener { taken })
}

impl axum::serve::Listener for Listener {
    type Io = tokio::net::TcpStream;
    type Addr = Peer;

    async fn accept(&mut self) -> (Self::Io, Self::Addr) {
        loop {
            match self.taken.recv().await {
                Some((s, peer)) => {
                    if let Ok(s) = tokio::net::TcpStream::from_std(s) {
                        return (s, peer);
                    }
                }
                None => std::future::pending().await,
            }
        }
    }

    /// Nobody: a listener has no process on its other end.
    fn local_addr(&self) -> io::Result<Peer> {
        Ok(Peer::default())
    }
}

impl axum::extract::connect_info::Connected<axum::serve::IncomingStream<'_, Listener>> for Peer {
    fn connect_info(stream: axum::serve::IncomingStream<'_, Listener>) -> Self {
        stream.remote_addr().clone()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::apporigin::{SOCKET, Trust, is_app, is_there, post};
    use serde::{Deserialize, Serialize};
    use serde_json::{Value, json};
    use std::collections::HashMap;
    use std::process::{Command, Stdio};
    use std::time::Instant;

    // The programs of a line of parents are copies of this test program under other names, each
    // running [`stand_in`], which starts the next one. The last posts to the board as the app would.

    const PLAY: &str = "TASKBOARD_TEST_STAND_IN";

    #[derive(Clone, Serialize, Deserialize)]
    struct Step {
        exe: PathBuf,
        /// Goes on its command line.
        says: Option<String>,
        /// The one that starts it exits, and it goes on only once that has happened.
        orphan: bool,
    }

    #[derive(Clone, Serialize, Deserialize)]
    struct Play {
        steps: Vec<Step>,
        /// The last one listens here and waits, and posts nothing.
        listen: bool,
        sock: PathBuf,
        posts: Vec<String>,
        token: String,
        /// The last one posts once for each of these, when the file is there.
        rounds: Vec<PathBuf>,
        /// Where the answers go: `<out>0`, `<out>1`. `<out>ready` says the last one runs.
        out: PathBuf,
    }

    fn until(what: &str, mut done: impl FnMut() -> bool) {
        let end = Instant::now() + Duration::from_secs(60);
        while !done() {
            assert!(Instant::now() < end, "timed out waiting for {what}");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    fn start(play: &Play) -> std::process::Child {
        let mut cmd = Command::new(&play.steps[0].exe);
        cmd.args(["--exact", "apporigin::windows::tests::stand_in", "--ignored"]).args(&play.steps[0].says);
        cmd.env(PLAY, serde_json::to_string(play).unwrap());
        cmd.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap()
    }

    #[test]
    #[ignore = "a program the other tests here start"]
    fn stand_in() {
        let Ok(play) = std::env::var(PLAY) else { return };
        let mut play: Play = serde_json::from_str(&play).unwrap();
        if play.steps.remove(0).orphan {
            let me = Process::open(std::process::id()).unwrap();
            until("its launcher to go", || me.parent().is_none());
        }
        if let Some(next) = play.steps.first() {
            let leave = next.orphan;
            let mut child = start(&play);
            if !leave {
                child.wait().unwrap();
            }
            return;
        }
        let write = |name: &str, text: &str| {
            let part = PathBuf::from(format!("{}{name}.part", play.out.display()));
            std::fs::write(&part, text).unwrap();
            std::fs::rename(&part, format!("{}{name}", play.out.display())).unwrap();
        };
        if play.listen {
            let _l = UnixListener::bind(&play.sock).unwrap();
            write("ready", "");
            std::thread::sleep(Duration::from_secs(60));
            return;
        }
        let round = || {
            let headers = [("X-Task-Board", "1"), ("X-Task-Board-From", "app"), (crate::apptoken::HEADER, play.token.as_str())];
            let body = br#"{"mode": "queue", "allow": ["tool:mcp__slack__chat_postMessage"]}"#;
            let all: Vec<Value> = play
                .posts
                .iter()
                .map(|p| match post(&play.sock, p, &headers, body, Duration::from_secs(20)) {
                    Ok((status, answer)) => json!([status, String::from_utf8_lossy(&answer)]),
                    Err(e) => json!([0, e.to_string()]),
                })
                .collect();
            serde_json::to_string(&all).unwrap()
        };
        write("ready", "");
        for (n, go) in play.rounds.iter().enumerate() {
            until("the next round", || go.exists());
            write(&n.to_string(), &round());
        }
    }

    /// A board as a release's daemon runs it, with an install and a desktop of its own.
    struct Board {
        dir: tempfile::TempDir,
        app: Arc<App>,
        installed: Installed,
        sock: PathBuf,
        posts: Vec<String>,
        plays: std::cell::Cell<u32>,
        task: i64,
    }

    impl Board {
        async fn new() -> Board {
            let dir = tempfile::tempdir().unwrap();
            let app = App::for_tests(crate::config::Config::for_tests(dir.path()));
            let repo = dir.path().join("webapp");
            std::fs::create_dir_all(&repo).unwrap();
            app.db.set_setting("midna_projects", Some(&json!([{"name": "webapp", "path": repo.to_string_lossy()}]).to_string())).unwrap();
            let make = |path: &str, body: Value| crate::api::dispatch(&app, "POST", path, &HashMap::new(), &body).unwrap()["id"].as_i64().unwrap();
            let task = make("/tasks", json!({"title": "Add login", "project": "webapp"}));
            let goal = make("/goals", json!({"name": "Login", "project": "webapp"}));
            let me = std::env::current_exe().unwrap();
            let at = |rel: &str| {
                let p = dir.path().join(rel);
                std::fs::create_dir_all(p.parent().unwrap()).unwrap();
                std::fs::copy(&me, &p).unwrap();
                p
            };
            let installed = Installed { app: at(r"install\taskboard-app.exe"), shell: at(r"desktop\explorer.exe") };
            at("any.exe");
            app.app_origin.set(Trust::of_install(Some(installed.clone()))).unwrap();
            let sock = dir.path().join(SOCKET);
            let svc = crate::server::router(app.clone()).into_make_service_with_connect_info::<Peer>();
            let listener = bind(&sock).unwrap();
            tokio::spawn(async move { axum::serve(listener, svc).await });
            let posts = vec![format!("tasks/T{task}/start"), format!("goals/G{goal}/waves/1/continue"), format!("tasks/T{task}/grants"), "start-grants".into()];
            Board { dir, app, installed, sock, posts, plays: Default::default(), task }
        }

        /// A program called `name` that's neither the app nor the desktop.
        fn other(&self, name: &str) -> Step {
            let exe = self.dir.path().join("bin").join(format!("{name}.exe"));
            std::fs::create_dir_all(exe.parent().unwrap()).unwrap();
            if !exe.exists() {
                std::fs::hard_link(self.dir.path().join("any.exe"), &exe).unwrap();
            }
            step(&exe)
        }

        /// Plays `steps` under a desktop whose own launcher has gone, as Explorer's has. (What runs
        /// these tests isn't in the line then.)
        fn play(&self, steps: Vec<Step>, rounds: &[&Path]) -> PathBuf {
            let n = self.plays.replace(self.plays.get() + 1);
            let out = self.dir.path().join(format!("answers{n}-"));
            let mut all = vec![self.other("userinit"), orphan(step(&self.installed.shell))];
            all.extend(steps);
            let play = Play {
                steps: all,
                listen: false,
                sock: self.sock.clone(),
                posts: self.posts.clone(),
                token: self.app.app_token.clone(),
                out: out.clone(),
                rounds: rounds.iter().map(|p| p.to_path_buf()).collect(),
            };
            start(&play).wait().unwrap();
            out
        }

        fn answers(&self, out: &Path, round: u32) -> Vec<(u64, String)> {
            let file = PathBuf::from(format!("{}{round}", out.display()));
            until("the answers", || file.exists());
            let v: Vec<(u64, String)> = serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap();
            assert_eq!(v.len(), self.posts.len());
            v
        }

        fn started(&self) -> bool {
            let t = crate::api::dispatch(&self.app, "GET", &format!("/tasks/T{}", self.task), &HashMap::new(), &Value::Null).unwrap();
            t.to_string().contains("Started in the UI")
        }

        fn assert_refused(&self, who: &str, answers: Vec<(u64, String)>) {
            for (path, (status, answer)) in self.posts.iter().zip(answers) {
                assert!(status == 403 && answer.contains("isn't from Taskboard"), "{who}, {path}: {status} {answer}");
            }
            assert!(!self.started(), "{who}");
        }

        fn assert_accepted(&self, who: &str, answers: Vec<(u64, String)>) {
            for (path, (status, answer)) in self.posts.iter().zip(answers) {
                assert!(status != 0 && status != 403, "{who}, {path}: {status} {answer}");
            }
            assert!(self.started(), "{who}");
        }
    }

    fn step(exe: &Path) -> Step {
        Step { exe: exe.to_path_buf(), says: None, orphan: false }
    }

    fn orphan(s: Step) -> Step {
        Step { orphan: true, ..s }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_the_installed_app_opened_from_the_desktop_is_the_owners() {
        let b = Board::new().await;
        let app = step(&b.installed.app);
        let copy = b.dir.path().join(r"elsewhere\taskboard-app.exe");
        std::fs::create_dir_all(copy.parent().unwrap()).unwrap();
        std::fs::copy(&b.installed.app, &copy).unwrap();
        let claude_code = Step { says: Some(r"C:\npm\@anthropic-ai\claude-code\cli.js".into()), ..b.other("node") };
        let refused = [
            ("a terminal's shell", vec![b.other("midnad"), b.other("midna-pty"), b.other("pwsh")]),
            ("the app, from a terminal", vec![b.other("midnad"), b.other("midna-pty"), b.other("pwsh"), app.clone()]),
            ("an agent's child", vec![b.other("claude"), b.other("bash")]),
            ("the app, from an agent", vec![b.other("claude"), b.other("bash"), app.clone()]),
            ("the app, from Claude Code on Node", vec![claude_code, app.clone()]),
            ("the app, from an agent that was updated", vec![b.other("claude.exe.old.1766600000000"), app.clone()]),
            ("the app, from the daemon", vec![b.other("taskboardd"), app.clone()]),
            ("tb", vec![b.other("tb")]),
            ("a copy of the app", vec![step(&copy)]),
            ("the app, detached by an agent", vec![b.other("claude"), orphan(app.clone())]),
            ("the app, detached by a script", vec![b.other("pwsh"), orphan(app.clone())]),
            ("a detached script", vec![b.other("pwsh"), orphan(b.other("python"))]),
        ];
        for (who, steps) in refused {
            let out = b.play(steps, &[b.dir.path()]);
            b.assert_refused(who, b.answers(&out, 0));
        }
        let out = b.play(vec![b.other("windowsterminal"), app.clone()], &[b.dir.path()]);
        b.assert_accepted("the app, from the owner's own terminal", b.answers(&out, 0));
        let out = b.play(vec![app], &[b.dir.path()]);
        b.assert_accepted("the app", b.answers(&out, 0));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn an_update_keeps_the_app_the_owners() {
        let b = Board::new().await;
        let again = b.dir.path().join("again");
        let out = b.play(vec![step(&b.installed.app)], &[b.dir.path(), &again]);
        b.assert_accepted("the app", b.answers(&out, 0));
        // As the updater does it: the running program moves aside and the new one takes its place.
        let old = b.dir.path().join(r"install\taskboard-app.exe.old");
        std::fs::rename(&b.installed.app, &old).unwrap();
        let mut new = std::fs::read(&old).unwrap();
        new.extend_from_slice(b"the next version");
        std::fs::write(&b.installed.app, new).unwrap();
        let fresh = b.play(vec![step(&b.installed.app)], &[b.dir.path()]);
        b.assert_accepted("the new app", b.answers(&fresh, 0));
        std::fs::write(&again, "").unwrap();
        b.assert_accepted("the app that was open", b.answers(&out, 1));
    }

    /// It ran from the app's path, and the app is back there when it asks.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_program_that_took_the_apps_place_is_refused() {
        let b = Board::new().await;
        let (real, go) = (b.dir.path().join("real.exe"), b.dir.path().join("go"));
        std::fs::rename(&b.installed.app, &real).unwrap();
        std::fs::copy(&real, &b.installed.app).unwrap();
        let out = b.play(vec![step(&b.installed.app)], &[&go]);
        let ready = PathBuf::from(format!("{}ready", out.display()));
        until("it to run", || ready.exists());
        std::fs::rename(&b.installed.app, b.dir.path().join("fake.exe")).unwrap();
        std::fs::rename(&real, &b.installed.app).unwrap();
        std::fs::write(&go, "").unwrap();
        b.assert_refused("a program that took the app's place", b.answers(&out, 0));
    }

    #[test]
    fn a_process_is_known_by_its_file_and_its_user() {
        let me = Process::open(std::process::id()).unwrap();
        let exe = std::env::current_exe().unwrap();
        assert!(me.same_user() && me.alive() && me.runs(&exe));
        assert!(!me.runs(&explorer().unwrap()), "another program");
        assert!(!me.runs(&exe.with_file_name("no-such.exe")));
        let dir = tempfile::tempdir().unwrap();
        let copy = dir.path().join(exe.file_name().unwrap());
        std::fs::copy(&exe, &copy).unwrap();
        assert!(!me.runs(&copy), "the same bytes in another file");
        assert_eq!(me.name().unwrap(), exe.file_stem().unwrap().to_string_lossy().to_lowercase());
        assert!(me.command_line().is_some());
        assert!(explorer().unwrap().is_file());
        // The system's own processes can't be read, so they're nobody's app.
        assert!(Process::open(4).is_none_or(|p| !p.same_user() && !p.runs(&exe)));
        assert!(Process::open(0).is_none());
    }

    /// A daemon that was ended leaves its socket's file; the next one listens there again.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_dead_daemons_socket_is_replaced() {
        let dir = tempfile::tempdir().unwrap();
        let sock = dir.path().join(SOCKET);
        assert_eq!(post(&sock, "x", &[], b"", Duration::from_secs(5)).unwrap_err().kind(), io::ErrorKind::NotFound);
        let me = step(&std::env::current_exe().unwrap());
        let out = dir.path().join("out");
        let play = Play { steps: vec![me], listen: true, sock: sock.clone(), posts: vec![], token: String::new(), rounds: vec![], out: out.clone() };
        let mut other = start(&play);
        until("it to listen", || dir.path().join("outready").exists());
        other.kill().unwrap();
        other.wait().unwrap();
        assert!(is_there(&sock));
        assert_eq!(post(&sock, "x", &[], b"", Duration::from_secs(5)).unwrap_err().kind(), io::ErrorKind::ConnectionRefused);
        let mut l = bind(&sock).unwrap();
        let c = UnixStream::connect(&sock).unwrap();
        let (_s, peer) = tokio::time::timeout(Duration::from_secs(10), axum::serve::Listener::accept(&mut l)).await.unwrap();
        assert_eq!(peer.process.as_ref().map(|p| p.pid), Some(std::process::id()));
        assert!(!is_app(&Trust::unsigned(false), Some(&peer), None, ""));
        drop(c);
        let file = dir.path().join("plain");
        std::fs::write(&file, "x").unwrap();
        assert!(bind(&file).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "x");
    }
}

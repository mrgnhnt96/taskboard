//! Who a Linux release takes for its owner's app (`apporigin::linux`): these start the real daemon with a
//! key to know the app by, then make the owner-only calls from other processes. The app here is a copy of
//! this test binary signed with that key, running [`caller`].
//!
//! A debug daemon is told the key by TASKBOARD_APP_PUBKEY. The Linux workflow also runs these on a daemon
//! built as a release is, with the key built in.

use std::fs::Permissions;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use ring::signature::Ed25519KeyPair;
use serde_json::{Value, json};
use taskboardd::apporigin::{SOCKET, linux, post, signature};

/// The public half of `key(7)`.
const PUBLIC: &str = "6kpsY+KcUgq+9VB7Ey7F+ZVHdq6+vnuSQh7qaRRG0iw=";
const TOKEN: &str = "the-token-an-agent-read";

fn key(seed: u8) -> Ed25519KeyPair {
    Ed25519KeyPair::from_seed_unchecked(&[seed; 32]).unwrap()
}

struct Killed(Child);

impl Drop for Killed {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn wait_for<T>(what: &str, mut f: impl FnMut() -> Option<T>) -> T {
    let until = Instant::now() + Duration::from_secs(90);
    loop {
        if let Some(v) = f() {
            return v;
        }
        assert!(Instant::now() < until, "waited too long for {what}");
        std::thread::sleep(Duration::from_millis(50));
    }
}

struct Board {
    tmp: tempfile::TempDir,
    port: u16,
    _daemon: Killed,
}

impl Board {
    fn start() -> Board {
        let tmp = tempfile::tempdir().unwrap();
        let (data, repo) = (tmp.path().join("data"), tmp.path().join("webapp"));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&repo).unwrap();
        // The config can't bring the token back.
        std::fs::write(data.join("config.toml"), "runner = false\n[app_origin]\ntoken = true\n").unwrap();
        let projects = json!([{"name": "webapp", "path": repo}]).to_string();
        taskboardd::db::Db::open(&data.join("tasks.db")).unwrap().set_setting("midna_projects", Some(&projects)).unwrap();
        let port = std::net::TcpListener::bind("127.0.0.1:0").unwrap().local_addr().unwrap().port();
        let mut c = Command::new(env!("CARGO_BIN_EXE_taskboardd"));
        c.arg("serve").arg("--data").arg(&data).arg("--port").arg(port.to_string());
        for (k, _) in std::env::vars_os() {
            if k.to_string_lossy().starts_with("TASKBOARD_") {
                c.env_remove(&k);
            }
        }
        c.env("HOME", tmp.path()).env("TASKBOARD_APP_PUBKEY", PUBLIC);
        let daemon = Killed(c.stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn().unwrap());
        let b = Board { tmp, port, _daemon: daemon };
        wait_for("the board", || std::net::TcpStream::connect(("127.0.0.1", port)).ok());
        wait_for("its app socket", || b.socket().exists().then_some(()));
        b
    }

    fn socket(&self) -> PathBuf {
        self.tmp.path().join("data").join(SOCKET)
    }

    /// A call that claims nothing, as `tb`'s are.
    fn post(&self, path: &str, body: Value) -> Value {
        let (status, answer) = post(&self.socket(), path, &[("X-Task-Board", "1")], body.to_string().as_bytes(), Duration::from_secs(30)).unwrap();
        assert_eq!(status, 200, "{path}: {}", String::from_utf8_lossy(&answer));
        serde_json::from_slice(&answer).unwrap()
    }

    fn get(&self, path: &str) -> Value {
        let url = format!("http://127.0.0.1:{}/tasks/api/{path}", self.port);
        ureq::get(&url).call().unwrap().into_json().unwrap()
    }

    fn path(&self, name: &str) -> PathBuf {
        self.tmp.path().join(name)
    }

    /// This test binary as `name`, signed by `seed`'s key, or not at all.
    fn program(&self, name: &str, seed: Option<u8>) -> PathBuf {
        let mut bytes = std::fs::read(std::env::current_exe().unwrap()).unwrap();
        if let Some(seed) = seed {
            let trailer = signature::trailer(&bytes, &key(seed));
            bytes.extend(trailer);
        }
        self.write(name, &bytes)
    }

    /// Puts a program at `name`. `cp` makes the file, since one this process had open for writing can't be
    /// run while another test's child still holds it.
    fn write(&self, name: &str, bytes: &[u8]) -> PathBuf {
        let (to, part) = (self.path(name), self.path(&format!("{name}.part")));
        std::fs::create_dir_all(to.parent().unwrap()).unwrap();
        std::fs::write(&part, bytes).unwrap();
        std::fs::set_permissions(&part, Permissions::from_mode(0o755)).unwrap();
        assert!(Command::new("cp").arg("--remove-destination").arg(&part).arg(&to).status().unwrap().success());
        std::fs::remove_file(&part).unwrap();
        to
    }

    /// `/bin/sh` under another name: what runs in it has a process of that name above it.
    fn shell_called(&self, name: &str) -> PathBuf {
        self.write(name, &std::fs::read("/bin/sh").unwrap())
    }

    /// `c`, set to run [`caller`] on a fresh task and goal, and where its answers go.
    fn calling(&self, mut c: Command) -> (Command, Calls) {
        let goal = self.post("goals", json!({"name": "Login", "project": "webapp"}))["id"].as_i64().unwrap();
        let task = self.post("tasks", json!({"title": "Form", "project": "webapp", "goal_id": goal, "wave": 1}))["id"].as_i64().unwrap();
        let answers = self.path(&format!("answers-{task}"));
        let play = json!({"socket": self.socket(), "port": self.port, "task": task, "goal": goal, "answers": answers});
        for mark in ["MIDNA_SESSION", "CLAUDECODE"] {
            c.env_remove(mark);
        }
        c.env("PLAY", play.to_string()).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null());
        (c, Calls { task, answers })
    }

    /// The answers of a caller that `sh` starts with `script`; `$APP` is `app`, with its arguments after it.
    fn answers(&self, sh: &Path, script: &str, app: &Path) -> (Calls, Value) {
        let mut c = Command::new(sh);
        // The last command keeps the shell from becoming what it runs.
        c.arg("-c").arg(format!("{}\n:", script.replace("$APP", &format!("\"$APP\" {CALLER}")))).env("APP", app);
        let (mut c, calls) = self.calling(c);
        let _sh = Killed(c.spawn().unwrap());
        let v = calls.wait();
        (calls, v)
    }

    #[track_caller]
    fn assert_refused(&self, calls: &Calls, v: &Value) {
        for (what, answer) in v.as_object().unwrap() {
            assert_eq!(answer[0], 403, "{what}: {answer}");
            assert!(answer[1].as_str().unwrap().contains("it isn't from Taskboard as you opened it"), "{what}: {answer}");
        }
        assert_eq!(v.as_object().unwrap().len(), 6, "each call on the socket and the port: {v}");
        let t = self.get(&format!("tasks/T{}", calls.task));
        assert!(!t.to_string().contains("Started in the UI"), "{t}");
        assert_eq!(self.get(&format!("tasks/T{}/grants", calls.task))["grants"], json!([]));
    }

    #[track_caller]
    fn assert_the_app(&self, calls: &Calls, v: &Value) {
        for (what, answer) in v.as_object().unwrap() {
            // The port is nobody's: only the socket says who connected.
            let want = if what.ends_with("on the port") { 403 } else { 200 };
            assert_eq!(answer[0], want, "{what}: {answer}\n{}", self.log());
        }
        assert_eq!(v.as_object().unwrap().len(), 6);
        assert!(self.get(&format!("tasks/T{}", calls.task)).to_string().contains("Started in the UI"));
        assert_eq!(self.get(&format!("tasks/T{}/grants", calls.task))["grants"][0]["state"], "granted");
    }

    fn log(&self) -> String {
        std::fs::read_to_string(self.path("data/server.log")).unwrap_or_default()
    }
}

struct Calls {
    task: i64,
    answers: PathBuf,
}

impl Calls {
    fn wait(&self) -> Value {
        wait_for("the caller's answers", || serde_json::from_str(&std::fs::read_to_string(&self.answers).ok()?).ok())
    }
}

/// How this test binary runs [`caller`].
const CALLER: &str = "--exact app_origin_linux::caller --ignored --nocapture";

/// Not a test: what the programs these tests start do. As $ROLE `midnad` it takes in orphans, as midnad does,
/// and runs $SCRIPT until the caller has its answers; else it makes the owner-only calls as the app would.
#[test]
#[ignore = "run by the other tests here"]
fn caller() {
    let Ok(play) = std::env::var("PLAY") else { return };
    let play: Value = serde_json::from_str(&play).unwrap();
    let answers = PathBuf::from(play["answers"].as_str().unwrap());
    if std::env::var("ROLE").is_ok_and(|r| r == "midnad") {
        assert_eq!(unsafe { libc::prctl(libc::PR_SET_CHILD_SUBREAPER, 1, 0, 0, 0) }, 0);
        let sh = Command::new("sh").arg("-c").arg(std::env::var("SCRIPT").unwrap()).env_remove("ROLE").status().unwrap();
        assert!(sh.success());
        wait_for("the caller's answers", || answers.exists().then_some(()));
        return;
    }
    if let Ok(go) = std::env::var("GO") {
        std::fs::write(format!("{go}.ready"), "").unwrap();
        wait_for("the word to go", || Path::new(&go).exists().then_some(()));
    }
    if let Ok(parent) = std::env::var("ORPHANED_FROM") {
        wait_for("its shell to exit", || (std::os::unix::process::parent_id().to_string() != parent).then_some(()));
    }
    let socket = PathBuf::from(play["socket"].as_str().unwrap());
    let body = json!({"mode": "queue", "allow": ["tool:mcp__slack__chat_postMessage"]}).to_string();
    let headers = [("X-Task-Board", "1"), ("X-Task-Board-From", "app"), ("X-Task-Board-Token", TOKEN)];
    let mut out = json!({});
    for (what, path) in [
        ("grant", format!("tasks/T{}/grants", play["task"])),
        ("start", format!("tasks/T{}/start", play["task"])),
        ("continue", format!("goals/G{}/waves/1/continue", play["goal"])),
    ] {
        let (status, answer) = post(&socket, &path, &headers, body.as_bytes(), Duration::from_secs(60)).unwrap();
        out[what] = json!([status, String::from_utf8_lossy(&answer)]);
        let mut r = ureq::post(&format!("http://127.0.0.1:{}/tasks/api/{path}", play["port"]));
        for (k, v) in headers {
            r = r.set(k, v);
        }
        let r = match r.set("Content-Type", "application/json").send_string(&body) {
            Ok(r) | Err(ureq::Error::Status(_, r)) => r,
            Err(e) => panic!("{e}"),
        };
        out[format!("{what} on the port")] = json!([r.status(), r.into_string().unwrap()]);
    }
    let part = answers.with_extension("part");
    std::fs::write(&part, out.to_string()).unwrap();
    std::fs::rename(&part, &answers).unwrap();
}

/// Whether what this test starts can pass for the owner's: not when an agent runs the test. The Linux
/// workflow has to run them all.
fn run_by_an_agent() -> bool {
    let Err(why) = linux::outside(std::process::id() as i32) else { return false };
    assert!(std::env::var_os("TASKBOARD_TEST_LINUX_APP").is_none(), "{why}");
    eprintln!("skipped: an agent runs this test, so nothing it starts is the owner's app ({why})");
    true
}

/// Whether every one of `tools` is here. The Linux workflow has to have them all.
fn have(tools: &[&str]) -> bool {
    let missing: Vec<_> = tools.iter().filter(|t| !std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()).any(|d| d.join(t).exists())).collect();
    assert!(missing.is_empty() || std::env::var_os("TASKBOARD_TEST_LINUX_APP").is_none(), "missing {missing:?}");
    if !missing.is_empty() {
        eprintln!("skipped: missing {missing:?}");
    }
    missing.is_empty()
}

fn run(c: &mut Command) {
    let out = c.output().unwrap();
    assert!(out.status.success(), "{c:?}: {}", String::from_utf8_lossy(&out.stderr));
}

const SH: &str = "/bin/sh";

#[test]
fn programs_that_arent_the_app_are_refused() {
    let b = Board::start();
    let ours = std::fs::read(b.program("app", Some(7))).unwrap();
    let trailer = &ours[ours.len() - signature::TRAILER..];
    // The app's own signature, on a program that isn't what it signed.
    let mut other = std::fs::read(b.program("other", None)).unwrap();
    other.extend(b"changed");
    other.extend(trailer);
    for app in [
        b.program("tb", None),
        b.program("copy/taskboard-app", None),
        b.program("other-key/taskboard-app", Some(8)),
        b.write("moved-signature/taskboard-app", &other),
    ] {
        let (calls, v) = b.answers(Path::new(SH), "$APP", &app);
        b.assert_refused(&calls, &v);
    }
    assert!(!b.log().contains("can't do what only its owner may"), "none of them is the app: {}", b.log());
    // Nothing for an agent to read, and the calls above carried a token all the same.
    let token = taskboardd::apptoken::path(&taskboardd::config::Config::for_tests(&b.path("data")));
    assert!(!token.exists());
}

/// The real app, which passes when its owner opens it, started by agents.
#[test]
fn the_app_an_agent_started_is_refused() {
    let b = Board::start();
    let app = b.program("taskboard-app", Some(7));
    for (sh, script, why) in [
        ("midnad", "sh -c '$APP; :'", "midnad (pid "),
        ("claude", "sh -c '$APP; :'", "claude (pid "),
        ("taskboardd", "$APP", "taskboardd (pid "),
        // Detached, with nobody of Midna's or Claude's left above it: what it was started with still tells.
        ("sh", "export MIDNA_SESSION=s1 ORPHANED_FROM=$$; setsid $APP &", "started from a Midna terminal or by Claude"),
        ("sh", "export CLAUDECODE=1 ORPHANED_FROM=$$; setsid $APP &", "started from a Midna terminal or by Claude"),
    ] {
        let (calls, v) = b.answers(&b.shell_called(sh), script, &app);
        b.assert_refused(&calls, &v);
        let log = b.log();
        if !run_by_an_agent() {
            assert!(log.lines().filter(|l| l.contains("can't do what only its owner may")).next_back().is_some_and(|l| l.contains(why)), "{sh}: {log}");
        }
    }
}

/// A process that leaves its terminal is midnad's child from then on, even with its environment wiped.
#[test]
fn a_process_that_left_its_terminal_is_refused() {
    let b = Board::start();
    let (midnad, app) = (b.program("midnad", None), b.program("taskboard-app", Some(7)));
    let mut c = Command::new(&midnad);
    c.args(CALLER.split(' ')).env("ROLE", "midnad").env("APP", &app);
    c.env("SCRIPT", format!("ORPHANED_FROM=$$ setsid env -u MIDNA_SESSION \"$APP\" {CALLER} >/dev/null 2>&1 &"));
    let (mut c, calls) = b.calling(c);
    let _midnad = Killed(c.spawn().unwrap());
    b.assert_refused(&calls, &calls.wait());
    assert!(b.log().contains("midnad (pid ") || run_by_an_agent(), "{}", b.log());
}

#[test]
fn the_app_its_owner_opened_is_accepted() {
    if run_by_an_agent() {
        return;
    }
    let b = Board::start();
    let app = b.program("taskboard-app", Some(7));
    let (calls, v) = b.answers(Path::new(SH), "$APP", &app);
    b.assert_the_app(&calls, &v);
    // Its launcher gone, as a desktop's is.
    let (calls, v) = b.answers(Path::new(SH), "export ORPHANED_FROM=$$; setsid $APP &", &app);
    b.assert_the_app(&calls, &v);
    // An update replaced its file while it ran.
    let go = b.path("go");
    let mut c = Command::new(&app);
    c.args(CALLER.split(' ')).env("GO", &go);
    let (mut c, calls) = b.calling(c);
    let _app = Killed(c.spawn().unwrap());
    wait_for("the app", || b.path("go.ready").exists().then_some(()));
    b.write("taskboard-app", b"the next version");
    std::fs::write(&go, "").unwrap();
    b.assert_the_app(&calls, &calls.wait());
}

#[test]
fn the_app_from_a_deb_is_accepted() {
    if run_by_an_agent() || !have(&["dpkg-deb"]) {
        return;
    }
    let b = Board::start();
    b.program("deb/usr/bin/taskboard-app", Some(7));
    std::fs::create_dir_all(b.path("deb/DEBIAN")).unwrap();
    let control = "Package: taskboard\nVersion: 1.0.0\nArchitecture: all\nMaintainer: Taskboard\nDescription: Taskboard\n";
    std::fs::write(b.path("deb/DEBIAN/control"), control).unwrap();
    run(Command::new("dpkg-deb").args(["--root-owner-group", "-Znone", "--build"]).args([b.path("deb"), b.path("taskboard.deb")]));
    run(Command::new("dpkg-deb").arg("-x").args([b.path("taskboard.deb"), b.path("installed")]));
    let (calls, v) = b.answers(Path::new(SH), "$APP", &b.path("installed/usr/bin/taskboard-app"));
    b.assert_the_app(&calls, &v);
}

/// An AppImage's app runs from a read-only mount in a new folder at each launch, or unpacked where there's no
/// FUSE.
#[test]
fn the_app_from_an_appimage_is_accepted() {
    if run_by_an_agent() || !have(&["mksquashfs", "unsquashfs", "squashfuse", "fusermount"]) {
        return;
    }
    let b = Board::start();
    b.program("AppDir/usr/bin/taskboard-app", Some(7));
    let (image, mount) = (b.path("image"), b.path("mount"));
    run(Command::new("mksquashfs").arg(b.path("AppDir")).arg(&image).args(["-quiet", "-no-progress"]));
    run(Command::new("unsquashfs").arg("-quiet").arg("-no-progress").arg("-d").arg(b.path("unpacked")).arg(&image));
    let (calls, v) = b.answers(Path::new(SH), "$APP", &b.path("unpacked/usr/bin/taskboard-app"));
    b.assert_the_app(&calls, &v);

    std::fs::create_dir(&mount).unwrap();
    run(Command::new("squashfuse").arg(&image).arg(&mount));
    struct Mounted(PathBuf);
    impl Drop for Mounted {
        fn drop(&mut self) {
            let _ = Command::new("fusermount").arg("-uz").arg(&self.0).status();
        }
    }
    let _mounted = Mounted(mount.clone());
    let (calls, v) = b.answers(Path::new(SH), "$APP", &mount.join("usr/bin/taskboard-app"));
    b.assert_the_app(&calls, &v);
}

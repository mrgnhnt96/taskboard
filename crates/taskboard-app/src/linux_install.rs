//! Linux: the installed app, in one folder with everything it runs: `taskboard-app`, `taskboardd`,
//! `tb`, `plugin/` and [`MANIFEST`], which says it's a release and which kind.
//!
//! - **The .deb** puts that folder in `/usr/lib/taskboard`, with `tb` and `taskboard` in `/usr/bin`, the
//!   desktop entry and the icon. dpkg owns those files, so the app never changes them: it says when a
//!   newer version is out.
//! - **The AppImage** holds the same folder. An AppImage is mounted somewhere new each time and goes
//!   when its app closes, so nothing outside can point into it: not the daemon's service, `tb` or
//!   Claude Code's hooks. Run, it copies the folder to [`install_dir`] and starts that copy ([`place`]).
//!   Run again it starts the installed copy, updating it first when the AppImage is newer. The
//!   installed app updates itself (`updater.rs`), and then the AppImage isn't needed.
//!
//! Each launch from an install writes the daemon's systemd user service and starts it
//! ([`register`]), for either kind. The AppImage's also adds a desktop entry and icon
//! ([`add_to_menu`]). `--uninstall` (`install.rs`) takes out all of that and leaves the board's data.
use std::io::ErrorKind;
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;
use taskboardd::config::xdg;
use taskboardd::systemd::UNIT;

use crate::install::LoginItem;

pub const ID: &str = "com.mrgnhnt.taskboard";
pub const APP: &str = "taskboard-app";
pub const DAEMON: &str = "taskboardd";
pub const MANIFEST: &str = "install.json";

/// Everything the folder holds (`packaging/linux/build.sh`). Only these are copied out of an
/// AppImage and deleted by an uninstall, so a file a release gains must be added here.
const ENTRIES: [&str; 8] = [APP, DAEMON, "tb", "plugin", MANIFEST, "lib", "icon.png", "licenses"];
/// What an install can't do without.
const NEEDED: [&str; 5] = [APP, DAEMON, "tb", "plugin", MANIFEST];

const DESKTOP_ENTRY: &str = include_str!("../../../packaging/linux/com.mrgnhnt.taskboard.desktop");

/// What a release's [`MANIFEST`] says: `{"id", "version", "kind": "deb"|"appimage"}`.
#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub version: String,
    /// dpkg owns the files.
    pub packaged: bool,
}

impl Manifest {
    /// None when `dir` isn't a Taskboard release.
    pub fn read(dir: &Path) -> Option<Manifest> {
        let v: Value = serde_json::from_str(&std::fs::read_to_string(dir.join(MANIFEST)).ok()?).ok()?;
        if v["id"] != ID {
            return None;
        }
        Some(Manifest { version: v["version"].as_str()?.to_string(), packaged: v["kind"] == "deb" })
    }
}

/// `dir`, when it holds a whole release.
pub fn whole(dir: &Path) -> Option<Manifest> {
    if NEEDED.iter().all(|e| dir.join(e).exists()) { Manifest::read(dir) } else { None }
}

/// Where the AppImage installs itself: `~/.local/share/com.mrgnhnt.taskboard`.
pub fn install_dir() -> PathBuf {
    xdg("XDG_DATA_HOME", "~/.local/share").join(ID)
}

/// Whether this app came from the .deb.
pub fn packaged() -> bool {
    crate::install::installed_app().and_then(|d| Manifest::read(&d)).is_some_and(|m| m.packaged)
}

// ------------------------------------------------------------------ installing

/// What a launch from the AppImage does ([`place`]).
#[derive(Debug, PartialEq)]
enum Placement {
    /// This is an install: run as usual.
    Here,
    /// Nothing whole, or something older, is installed: copy this in, then start that copy.
    Install,
    /// This version or a newer one is installed: start that.
    StartInstalled,
}

fn placement(here: &Path, ours: &Manifest, dest: &Path) -> Placement {
    let full = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    if ours.packaged || full(here) == full(dest) {
        return Placement::Here;
    }
    match whole(dest) {
        Some(have) if have.version == ours.version || crate::updater::is_newer(&have.version, &ours.version) => Placement::StartInstalled,
        _ => Placement::Install,
    }
}

/// Launched from the AppImage: install or update the copy in [`install_dir`] and become it.
/// Returns the exit code when that failed; None when this launch should run as usual.
pub fn place(args: &[String]) -> Option<i32> {
    let here = crate::install::installed_app()?;
    let ours = Manifest::read(&here)?;
    let dest = install_dir();
    let step = placement(&here, &ours, &dest);
    if step == Placement::Here {
        return None;
    }
    crate::log::info(format!("launched {} from {}: {step:?} in {}", ours.version, here.display(), dest.display()));
    let done = match step {
        Placement::Install => install_from(&here, &dest),
        _ => Ok(()),
    };
    let e = match done {
        Ok(()) => format!("Couldn't start {}: {}", dest.join(APP).display(), become_installed(&dest, args)),
        Err(e) => format!("Couldn't install Taskboard in {}: {e}", dest.display()),
    };
    crate::log::info(&e);
    eprintln!("{e}");
    tell(&e);
    Some(1)
}

fn install_from(here: &Path, dest: &Path) -> Result<(), String> {
    let updating = dest.join(APP).is_file();
    if updating && !crate::linux::quit_running() {
        return Err("Taskboard is still running. Quit it, then open this again.".into());
    }
    let staged = staging_dir(dest, &std::process::id().to_string());
    let _ = std::fs::remove_dir_all(&staged);
    copy_in(here, &staged)
        .map_err(|e| e.to_string())
        .and_then(|()| swap_in(&staged, dest))
        .inspect_err(|_| {
            let _ = std::fs::remove_dir_all(&staged);
        })?;
    if updating {
        // A daemon that's running still runs the old file.
        if let Err(e) = systemctl(&["try-restart", UNIT]) {
            crate::log::info(format!("restarting the daemon after the update: {e}"));
        }
    }
    Ok(())
}

/// Replaces this process with the installed app, holding nothing of the AppImage's open, so its mount
/// goes. Only returns when that failed.
fn become_installed(dest: &Path, args: &[String]) -> std::io::Error {
    let mut app = Command::new(dest.join(APP));
    app.args(args.iter().skip(1));
    for k in ["APPIMAGE", "APPDIR", "ARGV0", "OWD"] {
        app.env_remove(k);
    }
    // SAFETY: close_range is async-signal-safe, and what's open past stderr isn't used again.
    unsafe {
        app.pre_exec(|| {
            libc::syscall(libc::SYS_close_range, 3u32, u32::MAX, libc::CLOSE_RANGE_CLOEXEC);
            Ok(())
        });
    }
    app.exec()
}

/// A folder beside the install, so what's in it moves into place in one rename.
pub fn staging_dir(dest: &Path, name: &str) -> PathBuf {
    dest.with_file_name(format!("{STAGING}{name}"))
}

const STAGING: &str = ".com.mrgnhnt.taskboard.update-";

/// Deletes what an update that never finished left beside the install.
pub fn clean_up() {
    let Some(dir) = crate::install::installed_app().filter(|_| !packaged()) else { return };
    for e in dir.parent().and_then(|p| std::fs::read_dir(p).ok()).into_iter().flatten().flatten() {
        if e.file_name().to_string_lossy().starts_with(STAGING) {
            let _ = std::fs::remove_dir_all(e.path());
        }
    }
}

/// Copies a release's own files from `from` into the new folder `to`.
fn copy_in(from: &Path, to: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for name in ENTRIES {
        let src = from.join(name);
        if src.exists() {
            copy(&src, &to.join(name))?;
        }
    }
    Ok(())
}

fn copy(from: &Path, to: &Path) -> std::io::Result<()> {
    if !from.is_dir() {
        return std::fs::copy(from, to).map(|_| ());
    }
    std::fs::create_dir_all(to)?;
    for e in std::fs::read_dir(from)? {
        let e = e?;
        copy(&e.path(), &to.join(e.file_name()))?;
    }
    Ok(())
}

/// Puts the folder `staged` in `dest`'s place in one step, so there's always the whole old install or
/// the whole new one, then deletes the old. Programs running from it keep their files until they end.
pub fn swap_in(staged: &Path, dest: &Path) -> Result<(), String> {
    let cant = |e: std::io::Error| format!("{} can’t be replaced: {e}", dest.display());
    if !dest.exists() {
        return std::fs::rename(staged, dest).map_err(cant);
    }
    if let Err(e) = exchange(staged, dest) {
        // A filesystem that can't exchange two folders (NFS, some FUSE ones): two renames.
        if !matches!(e.raw_os_error(), Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP)) {
            return Err(cant(e));
        }
        let old = staging_dir(dest, "old");
        let _ = std::fs::remove_dir_all(&old);
        std::fs::rename(dest, &old).map_err(cant)?;
        if let Err(e) = std::fs::rename(staged, dest) {
            let _ = std::fs::rename(&old, dest);
            return Err(cant(e));
        }
        let _ = std::fs::remove_dir_all(&old);
        return Ok(());
    }
    // `staged` is now the old install.
    let _ = std::fs::remove_dir_all(staged);
    Ok(())
}

fn exchange(a: &Path, b: &Path) -> std::io::Result<()> {
    use std::os::unix::ffi::OsStrExt;
    let c = |p: &Path| std::ffi::CString::new(p.as_os_str().as_bytes()).map_err(|_| std::io::Error::from(ErrorKind::InvalidInput));
    let (a, b) = (c(a)?, c(b)?);
    // SAFETY: both are NUL-terminated paths that outlive the call.
    let r = unsafe { libc::syscall(libc::SYS_renameat2, libc::AT_FDCWD, a.as_ptr(), libc::AT_FDCWD, b.as_ptr(), libc::RENAME_EXCHANGE) };
    if r == 0 { Ok(()) } else { Err(std::io::Error::last_os_error()) }
}

/// Says why Taskboard didn't open: launched from a file manager, there's no terminal to say it in.
fn tell(msg: &str) {
    let sent = zbus::blocking::Connection::session().and_then(|bus| {
        let hints: std::collections::HashMap<&str, zbus::zvariant::Value> = Default::default();
        let (actions, wait): (&[&str], i32) = (&[], -1);
        bus.call_method(
            Some("org.freedesktop.Notifications"),
            "/org/freedesktop/Notifications",
            Some("org.freedesktop.Notifications"),
            "Notify",
            &("Taskboard", 0u32, ID, "Taskboard didn’t open", msg, actions, hints, wait),
        )
    });
    if let Err(e) = sent {
        crate::log::info(format!("couldn't show that as a notification: {e}"));
    }
}

// ------------------------------------------------------------------ the daemon's service

fn unit_path() -> PathBuf {
    xdg("XDG_CONFIG_HOME", "~/.config").join("systemd/user").join(UNIT)
}

/// `systemctl --user <args>`: what it printed, or why it failed.
fn systemctl(args: &[&str]) -> Result<String, String> {
    let o = Command::new("systemctl").arg("--user").args(args).output().map_err(|e| format!("Couldn't run systemctl: {e}"))?;
    if o.status.success() {
        return Ok(String::from_utf8_lossy(&o.stdout).trim().to_string());
    }
    Err(format!("systemctl --user {}: {}", args[0], String::from_utf8_lossy(&o.stderr).trim()))
}

/// What `systemctl is-enabled` calls the service ("enabled", "disabled", "masked"), which it says
/// whatever it exits with.
fn enabled() -> Result<String, String> {
    let o = Command::new("systemctl").args(["--user", "is-enabled", UNIT]).output().map_err(|e| format!("Couldn't run systemctl: {e}"))?;
    Ok(String::from_utf8_lossy(&o.stdout).trim().to_string())
}

/// The service's text, as the install's own daemon writes it.
fn unit_text(dir: &Path) -> Result<String, String> {
    let o = Command::new(dir.join(DAEMON)).arg("systemd").output().map_err(|e| format!("Couldn't run {}: {e}", dir.join(DAEMON).display()))?;
    if !o.status.success() {
        return Err(format!("taskboardd systemd failed: {}", String::from_utf8_lossy(&o.stderr).trim()));
    }
    // Its first lines say how to install it by hand.
    Ok(String::from_utf8_lossy(&o.stdout).lines().filter(|l| !l.starts_with('#')).map(|l| format!("{l}\n")).collect())
}

/// Writes the daemon's service for this install and starts it now and at each sign-in. One the owner
/// switched off (`systemctl --user disable` or `mask`) stays off.
pub fn register(dir: &Path) -> LoginItem {
    match try_register(dir) {
        Ok(s) => s,
        Err(e) => {
            crate::log::info(format!("setting up the daemon's service failed: {e}"));
            LoginItem::Failed(e)
        }
    }
}

fn try_register(dir: &Path) -> Result<LoginItem, String> {
    let path = unit_path();
    let was = std::fs::read_to_string(&path).ok();
    let state = enabled()?;
    if was.is_some() && matches!(state.as_str(), "disabled" | "masked" | "masked-runtime") {
        return Ok(LoginItem::RequiresApproval);
    }
    let text = unit_text(dir)?;
    let changed = was.as_deref() != Some(text.as_str());
    if changed {
        write_unit(&path, &text)?;
        systemctl(&["daemon-reload"])?;
    }
    start_service(changed && was.is_some())
}

/// `restart`: what's running is from before the service's text changed.
fn start_service(restart: bool) -> Result<LoginItem, String> {
    systemctl(&["enable", UNIT])?;
    systemctl(&[if restart { "restart" } else { "start" }, UNIT])?;
    Ok(LoginItem::Enabled)
}

fn write_unit(path: &Path, text: &str) -> Result<(), String> {
    let say = |e: std::io::Error| format!("Couldn't write {}: {e}", path.display());
    // systemd won't start a service whose log's folder isn't there.
    if let Some(d) = taskboardd::config::Config::load().ok().and_then(|c| c.log_path().parent().map(Path::to_path_buf)) {
        let _ = std::fs::create_dir_all(d);
    }
    std::fs::create_dir_all(path.parent().unwrap_or(path)).map_err(say)?;
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path)).map_err(say)
}

/// The service as systemd has it now, changing nothing.
pub fn login_status() -> LoginItem {
    if !unit_path().exists() {
        return LoginItem::NotRegistered;
    }
    match enabled() {
        Ok(s) if s.starts_with("enabled") => LoginItem::Enabled,
        Ok(s) if s == "disabled" || s.starts_with("masked") => LoginItem::RequiresApproval,
        Ok(s) => LoginItem::Failed(format!("systemd has the board's service as “{s}”.")),
        Err(e) => LoginItem::Failed(e),
    }
}

/// Switches the service back on, on the owner's click.
pub fn switch_on(dir: &Path) -> LoginItem {
    if enabled().is_ok_and(|s| s.starts_with("masked")) {
        // A masked service's file is a link to /dev/null; unmasking deletes it.
        let _ = systemctl(&["unmask", UNIT]);
    }
    let on = (|| {
        write_unit(&unit_path(), &unit_text(dir)?)?;
        systemctl(&["daemon-reload"])?;
        start_service(false)
    })();
    on.unwrap_or_else(LoginItem::Failed)
}

pub fn restart_daemon() -> Result<(), String> {
    systemctl(&["restart", UNIT]).map(|_| ())
}

/// Stops the daemon and takes its service out, unless the service runs another install's daemon.
pub fn unregister(dir: &Path) -> Result<(), String> {
    let path = unit_path();
    match std::fs::read_to_string(&path) {
        Ok(text) if !runs_from(&text, dir) => return Ok(()),
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(()),
        _ => {}
    }
    let stopped = systemctl(&["disable", "--now", UNIT]);
    std::fs::remove_file(&path).map_err(|e| format!("Couldn't delete {}: {e}", path.display()))?;
    let _ = systemctl(&["daemon-reload"]);
    stopped.map(|_| ())
}

/// Whether a service's text (or a masked one's, which is empty) starts the daemon in `dir`.
fn runs_from(unit: &str, dir: &Path) -> bool {
    match unit.lines().find(|l| l.starts_with("ExecStart=")) {
        Some(l) => l.contains(&*dir.join(DAEMON).to_string_lossy()),
        None => true,
    }
}

// ------------------------------------------------------------------ the applications menu

fn menu_files() -> (PathBuf, PathBuf) {
    let share = xdg("XDG_DATA_HOME", "~/.local/share");
    (share.join(format!("applications/{ID}.desktop")), share.join(format!("icons/hicolor/512x512/apps/{ID}.png")))
}

/// [`DESKTOP_ENTRY`] for the app in `dir`.
fn desktop_entry(dir: &Path) -> String {
    let mut exec = String::from("\"");
    for c in dir.join(APP).to_string_lossy().chars() {
        // A quoted word escapes these, and the entry's own strings a backslash once more; `%` is a field.
        match c {
            '"' | '`' | '$' => exec.extend(["\\\\", c.encode_utf8(&mut [0; 4])]),
            '\\' => exec.push_str("\\\\\\\\"),
            '%' => exec.push_str("%%"),
            c => exec.push(c),
        }
    }
    exec.push('"');
    DESKTOP_ENTRY.replace("@EXEC@", &exec)
}

/// The AppImage's install: put it in the applications menu, opening `taskboard://` links.
pub fn add_to_menu(dir: &Path) {
    let (entry, icon) = menu_files();
    let text = desktop_entry(dir);
    if std::fs::read_to_string(&entry).is_ok_and(|t| t == text) && icon.is_file() {
        return;
    }
    let put = || -> std::io::Result<()> {
        for f in [&entry, &icon] {
            std::fs::create_dir_all(f.parent().unwrap_or(f))?;
        }
        std::fs::copy(dir.join("icon.png"), &icon)?;
        std::fs::write(&entry, &text)
    };
    match put() {
        Ok(()) => refresh_menu(&entry),
        Err(e) => crate::log::info(format!("couldn't add Taskboard to the applications menu: {e}")),
    }
}

fn remove_from_menu(dir: &Path) {
    let (entry, icon) = menu_files();
    if std::fs::read_to_string(&entry).is_ok_and(|t| t == desktop_entry(dir)) {
        let _ = std::fs::remove_file(&entry);
        let _ = std::fs::remove_file(&icon);
        refresh_menu(&entry);
    }
}

/// The desktop finds link schemes through this index.
fn refresh_menu(entry: &Path) {
    if let Err(e) = Command::new("update-desktop-database").arg("-q").arg(entry.parent().unwrap_or(entry)).status() {
        crate::log::info(format!("couldn't run update-desktop-database, so taskboard:// links may not open the app: {e}"));
    }
}

// ------------------------------------------------------------------ uninstalling

/// The install `--uninstall` is about: this one, or, run from the AppImage, the copy it installed.
pub fn to_uninstall(here: PathBuf) -> Option<PathBuf> {
    match Manifest::read(&here) {
        Some(m) if !m.packaged => Manifest::read(&install_dir()).map(|_| install_dir()),
        Some(_) => Some(here),
        None => None,
    }
}

/// The last of `--uninstall`: the menu entry, downloads and the install's files. The .deb's own files
/// are left to apt. False when some are left.
pub fn remove_files(dir: &Path) -> bool {
    if Manifest::read(dir).is_none_or(|m| m.packaged) {
        return true;
    }
    remove_from_menu(dir);
    let _ = std::fs::remove_dir_all(xdg("XDG_CACHE_HOME", "~/.cache").join(ID));
    let mut ok = true;
    // The manifest last: with it there, a failed uninstall can be run again.
    for name in ENTRIES.iter().filter(|n| **n != MANIFEST).chain([&MANIFEST]) {
        let p = dir.join(name);
        let gone = if p.is_dir() { std::fs::remove_dir_all(&p) } else { std::fs::remove_file(&p) };
        if let Err(e) = gone
            && e.kind() != ErrorKind::NotFound
        {
            crate::log::info(format!("couldn't delete {}: {e}", p.display()));
            ok = false;
        }
    }
    // Stays if someone else's files are in it.
    let _ = std::fs::remove_dir(dir);
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty folder for one test.
    fn tmp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("taskboard-linux-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn release(dir: &Path, version: &str, kind: &str) -> Manifest {
        std::fs::create_dir_all(dir.join("plugin/task-board")).unwrap();
        for f in [APP, DAEMON, "tb", "plugin/task-board/hook"] {
            std::fs::write(dir.join(f), version).unwrap();
        }
        std::fs::write(dir.join(MANIFEST), format!(r#"{{"id": "{ID}", "version": "{version}", "kind": "{kind}"}}"#)).unwrap();
        whole(dir).unwrap()
    }

    #[test]
    fn an_appimage_installs_itself_unless_the_same_or_newer_is_there() {
        let t = tmp("placement");
        let (here, dest) = (t.join("mount"), t.join("installed"));
        let ours = release(&here, "1.1.0", "appimage");
        assert_eq!(placement(&here, &ours, &dest), Placement::Install, "nothing there");
        for (version, step) in [("1.0.0", Placement::Install), ("1.1.0-beta.2", Placement::Install), ("1.1.0", Placement::StartInstalled), ("1.2.0", Placement::StartInstalled)] {
            release(&dest, version, "appimage");
            assert_eq!(placement(&here, &ours, &dest), step, "{version}");
        }
        std::fs::remove_file(dest.join("tb")).unwrap();
        assert_eq!(placement(&here, &ours, &dest), Placement::Install, "a broken install is replaced");
        assert_eq!(placement(&dest, &ours, &dest), Placement::Here, "the install itself");
        assert_eq!(placement(&here, &release(&here, "1.1.0", "deb"), &dest), Placement::Here, "the .deb runs where it is");
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn only_a_whole_release_of_taskboard_counts() {
        let t = tmp("whole");
        assert_eq!(whole(&t), None);
        assert_eq!(release(&t, "1.0.0", "deb"), Manifest { version: "1.0.0".into(), packaged: true });
        assert!(!release(&t, "1.0.0", "appimage").packaged);
        std::fs::write(t.join(MANIFEST), r#"{"id": "com.example.other", "version": "1.0.0"}"#).unwrap();
        assert_eq!(whole(&t), None, "another app's");
        std::fs::write(t.join(MANIFEST), "{").unwrap();
        assert_eq!(whole(&t), None);
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn an_update_replaces_the_whole_folder_and_leaves_nothing_beside_it() {
        let t = tmp("swap");
        let dest = t.join(ID);
        for version in ["1.0.0", "1.1.0"] {
            let from = t.join("from");
            release(&from, version, "appimage");
            std::fs::write(from.join("something-else"), "").unwrap();
            let staged = staging_dir(&dest, "test");
            copy_in(&from, &staged).unwrap();
            swap_in(&staged, &dest).unwrap();
            std::fs::remove_dir_all(&from).unwrap();
            assert_eq!(whole(&dest).unwrap().version, version);
            assert!(!dest.join("something-else").exists(), "only a release's own files");
            assert_eq!(std::fs::read_dir(&t).unwrap().count(), 1, "{version}");
        }
        // A new version that isn't there leaves the old one.
        assert!(swap_in(&staging_dir(&dest, "gone"), &dest).is_err());
        assert_eq!(whole(&dest).unwrap().version, "1.1.0");
        let _ = std::fs::remove_dir_all(&t);
    }

    #[test]
    fn the_menu_entry_quotes_where_the_app_is() {
        let e = desktop_entry(Path::new("/home/a b/.local/share/com.mrgnhnt.taskboard"));
        assert!(e.contains("Exec=\"/home/a b/.local/share/com.mrgnhnt.taskboard/taskboard-app\" %u\n"), "{e}");
        assert!(e.contains("MimeType=x-scheme-handler/taskboard;\n") && e.contains(&format!("Icon={ID}\n")));
        assert!(desktop_entry(Path::new("/x/$h/100%")).contains(r#"Exec="/x/\\$h/100%%/taskboard-app" %u"#));
    }

    #[test]
    fn an_uninstall_leaves_another_install_s_service() {
        let ours = Path::new("/usr/lib/taskboard");
        let unit = |exe: &str| taskboardd::systemd::unit(Path::new(exe), Path::new("/l"), &[]);
        assert!(runs_from(&unit("/usr/lib/taskboard/taskboardd"), ours));
        assert!(!runs_from(&unit("/home/x/.local/share/com.mrgnhnt.taskboard/taskboardd"), ours));
        assert!(runs_from("", ours), "masked");
    }
}

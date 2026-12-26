//! The daemon as a systemd user service, which is how Linux keeps it running from sign-in on, as
//! launchd does on a Mac: the unit's name and text, and whether systemd started this process.

use std::path::Path;

/// The unit the installed board runs as, in `~/.config/systemd/user`.
pub const UNIT: &str = "com.mrgnhnt.taskboard.daemon.service";

/// systemd started this very process as a unit. It sets `SYSTEMD_EXEC_PID` to the pid it starts (from
/// v248 on); children inherit the variable but have a pid of their own, so a daemon run from a
/// terminal of Midna's own service doesn't pass for one.
pub fn started(exec_pid: Option<&str>, pid: u32) -> bool {
    exec_pid.and_then(|p| p.trim().parse::<u32>().ok()) == Some(pid)
}

/// The unit this process is the main process of, when systemd started it.
#[cfg(target_os = "linux")]
pub fn own_unit() -> Option<String> {
    if !started(std::env::var("SYSTEMD_EXEC_PID").ok().as_deref(), std::process::id()) {
        return None;
    }
    unit_in(&std::fs::read_to_string("/proc/self/cgroup").ok()?)
}

#[cfg(not(target_os = "linux"))]
pub fn own_unit() -> Option<String> {
    None
}

/// The innermost service in a `/proc/<pid>/cgroup`, whose lines are `<n>:<controllers>:<path>`.
pub fn unit_in(cgroup: &str) -> Option<String> {
    let path = cgroup.lines().find_map(|l| l.strip_prefix("0::"))?;
    path.rsplit('/').find(|p| p.ends_with(".service")).map(str::to_string)
}

/// The text of [`UNIT`]: `exe serve` from sign-in on, started again when it fails, logging to `log`.
/// `env` is what the daemon has to be told, since a user service doesn't get what a shell's startup
/// files set (`XDG_CONFIG_HOME`, which decides where the board's folder is).
///
/// Once `exe` is gone (the .deb removed by another user, say) it's passed over, not retried for ever.
///
/// Stopping it ends the daemon alone (`KillMode=process`): a Midna it had to start itself is in the
/// same control group, with every terminal in it.
pub fn unit(exe: &Path, log: &Path, env: &[(String, String)]) -> String {
    let env: String = env.iter().map(|(k, v)| format!("Environment={}\n", quoted(&format!("{k}={v}")))).collect();
    format!(
        "[Unit]\n\
         Description=Taskboard's board\n\
         ConditionFileIsExecutable={path}\n\
         \n\
         [Service]\n\
         Type=exec\n\
         ExecStart={exe} serve\n\
         {env}\
         Restart=on-failure\n\
         RestartSec=10\n\
         KillMode=process\n\
         StandardOutput=append:{log}\n\
         StandardError=append:{log}\n\
         \n\
         [Install]\n\
         WantedBy=default.target\n",
        exe = quoted(&exe.to_string_lossy()).replace('$', "$$"),
        path = exe.to_string_lossy().replace('%', "%%"),
        log = log.to_string_lossy().replace('%', "%%"),
    )
}

/// One word of a unit file, in quotes: `%` starts a specifier there.
fn quoted(s: &str) -> String {
    format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\"").replace('%', "%%"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_process_systemd_started_counts() {
        assert!(started(Some("4242"), 4242));
        assert!(!started(Some("4242"), 4243), "a child has the variable and another pid");
        assert!(!started(None, 4242));
        assert!(!started(Some(""), 4242));
    }

    #[test]
    fn the_unit_is_the_innermost_service() {
        let own = "0::/user.slice/user-1000.slice/user@1000.service/app.slice/com.mrgnhnt.taskboard.daemon.service\n";
        assert_eq!(unit_in(own).as_deref(), Some(UNIT));
        assert_eq!(unit_in("0::/user.slice/user-1000.slice/session-2.scope\n"), None);
        assert_eq!(unit_in(""), None);
    }

    #[test]
    fn a_unit_quotes_what_systemd_would_read_as_its_own() {
        let env = [("XDG_CONFIG_HOME".to_string(), "/home/a b/100%".to_string())];
        let u = unit(Path::new("/opt/Task board/$x/taskboardd"), Path::new("/home/a b/100%/server.log"), &env);
        assert!(u.contains("ExecStart=\"/opt/Task board/$$x/taskboardd\" serve\n"), "{u}");
        assert!(u.contains("ConditionFileIsExecutable=/opt/Task board/$x/taskboardd\n"), "{u}");
        assert!(u.contains("Environment=\"XDG_CONFIG_HOME=/home/a b/100%%\"\n"), "{u}");
        assert!(u.contains("StandardOutput=append:/home/a b/100%%/server.log\n"), "{u}");
        assert!(!unit(Path::new("/x"), Path::new("/l"), &[]).contains("Environment="));
    }
}

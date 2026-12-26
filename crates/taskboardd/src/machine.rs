//! This computer's facts, shared by "Report an issue" (`report.rs`) and the debug export (`export.rs`):
//! macOS, hardware, architecture, how the binary was installed, and how long something has run.
use std::process::Command;

/// What [`gather`] reads. Each string is empty when it couldn't be read.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Machine {
    /// "15.1".
    pub macos: String,
    /// "24B83".
    pub macos_build: String,
    /// "Mac15,6".
    pub model: String,
    /// "Apple M3 Pro".
    pub cpu: String,
    pub memory_gb: Option<u64>,
    /// Running translated by Rosetta.
    pub rosetta: bool,
    /// "/Applications", "dev build (cargo)", ...
    pub install: String,
}

/// Windows' own names for these, from the registry: `macos` is its version ("24H2") and `macos_build`
/// its build ("26100.2314").
#[cfg(windows)]
pub fn gather(home: &str) -> Machine {
    use windows_sys::Win32::System::{Registry::RRF_RT_REG_DWORD, SystemInformation::GetPhysicallyInstalledSystemMemory};
    const VERSION: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let mut patch = 0u32;
    registry(VERSION, "UBR", RRF_RT_REG_DWORD, (&raw mut patch).cast(), 4);
    let mut kb = 0u64;
    // SAFETY: it only writes `kb`.
    let known = unsafe { GetPhysicallyInstalledSystemMemory(&mut kb) } != 0;
    let build = registry_text(VERSION, "CurrentBuildNumber");
    Machine {
        macos: registry_text(VERSION, "DisplayVersion"),
        macos_build: if build.is_empty() { build } else { format!("{build}.{patch}") },
        model: registry_text(r"HARDWARE\DESCRIPTION\System\BIOS", "SystemProductName"),
        cpu: registry_text(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0", "ProcessorNameString"),
        memory_gb: known.then_some(kb >> 20),
        rosetta: false,
        install: install_kind(&exe, home),
    }
}

/// Reads a value of `HKEY_LOCAL_MACHINE\key` into `size` bytes at `to`; how many it took, 0 when it
/// isn't there.
#[cfg(windows)]
fn registry(key: &str, value: &str, kind: u32, to: *mut std::ffi::c_void, size: u32) -> usize {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_LOCAL_MACHINE};
    let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let mut size = size;
    // SAFETY: both names are null-terminated, and every caller has `size` bytes at `to`.
    let e = unsafe { RegGetValueW(HKEY_LOCAL_MACHINE, wide(key).as_ptr(), wide(value).as_ptr(), kind, std::ptr::null_mut(), to, &mut size) };
    if e == 0 { size as usize } else { 0 }
}

#[cfg(windows)]
fn registry_text(key: &str, value: &str) -> String {
    let mut buf = [0u16; 256];
    let n = registry(key, value, windows_sys::Win32::System::Registry::RRF_RT_REG_SZ, buf.as_mut_ptr().cast(), 512) / 2;
    String::from_utf16_lossy(&buf[..n]).trim_end_matches('\0').trim().to_string()
}

/// Runs `sysctl` and `sw_vers`, so it belongs off the UI thread.
#[cfg(not(windows))]
pub fn gather(home: &str) -> Machine {
    let sysctl = |k: &str| output("/usr/sbin/sysctl", &["-n", k]);
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    Machine {
        macos: output("/usr/bin/sw_vers", &["-productVersion"]),
        macos_build: output("/usr/bin/sw_vers", &["-buildVersion"]),
        model: sysctl("hw.model"),
        cpu: sysctl("machdep.cpu.brand_string"),
        memory_gb: sysctl("hw.memsize").parse::<u64>().ok().map(|b| b >> 30),
        rosetta: sysctl("sysctl.proc_translated") == "1",
        install: install_kind(&exe, home),
    }
}

/// A command's trimmed stdout, empty when it fails or can't run.
pub fn output(cmd: &str, args: &[&str]) -> String {
    Command::new(cmd)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// Where the binary runs from, without the home folder's name.
pub fn install_kind(exe: &str, home: &str) -> String {
    if cfg!(windows) {
        let exe = exe.replace('\\', "/");
        let kind = match () {
            _ if exe.contains("/AppData/Local/Programs/") => "AppData/Local/Programs",
            _ if exe.contains("/target/debug/") || exe.contains("/target/release/") => "dev build (cargo)",
            _ => "other",
        };
        return kind.into();
    }
    if exe.starts_with("/Applications/") {
        "/Applications".into()
    } else if !home.is_empty() && exe.starts_with(&format!("{home}/Applications/")) {
        "~/Applications".into()
    } else if exe.contains("/target/debug/") || exe.contains("/target/release/") {
        "dev build (cargo)".into()
    } else if exe.contains(".app/") {
        "app bundle elsewhere".into()
    } else {
        "other".into()
    }
}

/// "42m", "3h 2m", "2d 5h".
pub fn uptime(secs: u64) -> String {
    let (d, h, m) = (secs / 86_400, secs % 86_400 / 3600, secs % 3600 / 60);
    match (d, h) {
        (0, 0) => format!("{m}m"),
        (0, _) => format!("{h}h {m}m"),
        _ => format!("{d}d {h}h"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(windows)]
    #[test]
    fn install_kind_hides_the_home_folder() {
        assert_eq!(install_kind(r"C:\Users\x\AppData\Local\Programs\Taskboard\tb.exe", r"C:\Users\x"), "AppData/Local/Programs");
        assert_eq!(install_kind(r"C:\Users\x\dev\taskboard\target\debug\tb.exe", r"C:\Users\x"), "dev build (cargo)");
        assert_eq!(install_kind(r"D:\tools\tb.exe", ""), "other");
    }

    #[cfg(not(windows))]
    #[test]
    fn install_kind_hides_the_home_folder() {
        assert_eq!(install_kind("/Applications/Taskboard.app/Contents/MacOS/tb", "/Users/x"), "/Applications");
        assert_eq!(install_kind("/Users/x/Applications/Taskboard.app/Contents/MacOS/tb", "/Users/x"), "~/Applications");
        assert_eq!(install_kind("/Users/x/dev/taskboard/target/debug/tb", "/Users/x"), "dev build (cargo)");
        assert_eq!(install_kind("/Volumes/T/Taskboard.app/Contents/MacOS/tb", "/Users/x"), "app bundle elsewhere");
        assert_eq!(install_kind("/usr/local/bin/tb", ""), "other");
    }

    #[test]
    fn uptime_reads_in_its_largest_units() {
        assert_eq!(uptime(59), "0m");
        assert_eq!(uptime(4000), "1h 6m");
        assert_eq!(uptime(2 * 86_400 + 5 * 3600 + 60), "2d 5h");
    }
}

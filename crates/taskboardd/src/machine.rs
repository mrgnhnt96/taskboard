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

/// Linux's own names for these: `macos` is the distribution's ("Ubuntu 24.04.1 LTS") and `macos_build`
/// the kernel's version.
#[cfg(target_os = "linux")]
pub fn gather(home: &str) -> Machine {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    let exe = std::env::current_exe().map(|p| p.to_string_lossy().to_string()).unwrap_or_default();
    let kb = field(&read("/proc/meminfo"), "MemTotal", ':').and_then(|m| m.trim_end_matches("kB").trim().parse::<u64>().ok());
    Machine {
        macos: field(&read("/etc/os-release"), "PRETTY_NAME", '=').unwrap_or_default(),
        macos_build: read("/proc/sys/kernel/osrelease").trim().into(),
        model: read("/sys/class/dmi/id/product_name").trim().into(),
        cpu: field(&read("/proc/cpuinfo"), "model name", ':').unwrap_or_default(),
        memory_gb: kb.map(gb),
        rosetta: false,
        install: install_kind(&exe, home),
    }
}

/// The kernel keeps some of the memory for itself, so what it counts is rounded up to whole GB.
#[cfg(target_os = "linux")]
fn gb(kb: u64) -> u64 {
    kb.div_ceil(1 << 20)
}

/// The value of `name` in a file of `name<sep>value` lines, without the quotes around it.
#[cfg(target_os = "linux")]
fn field(text: &str, name: &str, sep: char) -> Option<String> {
    text.lines().find_map(|l| l.split_once(sep).filter(|(k, _)| k.trim() == name)).map(|(_, v)| v.trim().trim_matches('"').to_string())
}

/// What the owner calls this computer (`hostnamectl --pretty`), else its host name.
#[cfg(target_os = "linux")]
pub fn linux_name() -> String {
    let read = |p: &str| std::fs::read_to_string(p).unwrap_or_default();
    field(&read("/etc/machine-info"), "PRETTY_HOSTNAME", '=').filter(|n| !n.is_empty()).unwrap_or_else(|| read("/proc/sys/kernel/hostname").trim().into())
}

/// Runs `sysctl` and `sw_vers`, so it belongs off the UI thread.
#[cfg(not(any(windows, target_os = "linux")))]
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

/// The system's name, as the reports print it.
pub const SYSTEM: &str = if cfg!(windows) {
    "Windows"
} else if cfg!(target_os = "linux") {
    "Linux"
} else {
    "macOS"
};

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
    if cfg!(target_os = "linux") {
        let kind = match () {
            _ if exe.starts_with("/usr/") || exe.starts_with("/opt/") => "system package",
            _ if exe.contains("/.mount_") || exe.contains("/com.mrgnhnt.taskboard/") => "AppImage",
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

    #[cfg(target_os = "linux")]
    #[test]
    fn linux_facts_are_read_from_their_files() {
        let os = "NAME=\"Ubuntu\"\nPRETTY_NAME=\"Ubuntu 24.04.1 LTS\"\n";
        assert_eq!(field(os, "PRETTY_NAME", '=').as_deref(), Some("Ubuntu 24.04.1 LTS"));
        assert_eq!(field("model\t\t: 1\nmodel name\t: AMD Ryzen 7\n", "model name", ':').as_deref(), Some("AMD Ryzen 7"));
        assert_eq!(gb(32_765_000), 32);
        assert!(!linux_name().is_empty());
        assert!(!gather("/home/x").macos_build.is_empty());
        assert_eq!(install_kind("/usr/lib/taskboard/tb", "/home/x"), "system package");
        assert_eq!(install_kind("/tmp/.mount_TaskboAbc/usr/bin/tb", "/home/x"), "AppImage");
        assert_eq!(install_kind("/home/x/.local/share/com.mrgnhnt.taskboard/tb", "/home/x"), "AppImage");
        assert_eq!(install_kind("/home/x/dev/taskboard/target/debug/tb", "/home/x"), "dev build (cargo)");
    }

    #[cfg(not(any(windows, target_os = "linux")))]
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

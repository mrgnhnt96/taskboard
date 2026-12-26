//! The hook's device guard: a task terminal never makes, boots or shuts down a simulator or emulator
//! itself. The board does that through its adapters (`tb device start/stop`, `tb device request`), so
//! devices don't pile up on the Mac or stay booted after the task. App work on a booted device
//! (install, launch, screenshots, logs, listing) passes.

use crate::hook::{unquoted, words_of};

/// What a refused command would do to a device, which says what to run instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Boots one: `simctl boot`, `emulator -avd`, `simslim`, `avdslim`, opening Simulator.app.
    Boot,
    /// Shuts one down: `simctl shutdown`, `adb emu kill`.
    Stop,
    /// Makes one: `simctl create` or `clone`, `avdmanager create avd`, `flutter emulators --create`.
    Make,
    /// Deletes one: `simctl delete`, `avdmanager delete avd`.
    Delete,
}

/// A command the guard refuses: what it runs (`xcrun simctl boot`) and what that does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Bypass {
    pub what: String,
    pub act: Act,
}

/// Where one command ends and the next starts: `;`, `&`, `|`, a new line, a subshell's parentheses,
/// a backtick or `$(`.
fn parts(masked: &str) -> Vec<(usize, &str)> {
    let mut out = vec![];
    let mut start = 0;
    for (i, c) in masked.char_indices() {
        if matches!(c, ';' | '&' | '|' | '\n' | '(' | ')' | '`') {
            out.push((start, &masked[start..i]));
            start = i + c.len_utf8();
        }
    }
    out.push((start, &masked[start..]));
    out
}

/// A program's name without its folder, and on Windows without its `.exe` or `.bat`.
fn base(word: &str) -> &str {
    let name = word.rsplit(taskboardd::util::SEPARATORS).next().unwrap_or(word);
    match cfg!(windows) {
        true => name.strip_suffix(".exe").or_else(|| name.strip_suffix(".bat")).unwrap_or(name),
        false => name,
    }
}

fn is_assignment(word: &str) -> bool {
    word.split_once('=').is_some_and(|(k, _)| !k.is_empty() && k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') && !k.starts_with(|c: char| c.is_ascii_digit()))
}

/// The words after any wrapper that runs the rest as a command: `VAR=x`, `env`, `sudo`, `command`,
/// `exec`, `nohup`, `time`, `nice`, `timeout <n>`, `caffeinate`, `xargs`, and `sh -c` (whose string
/// `unquoted` keeps, so its words follow).
fn unwrapped<'a>(mut w: &'a [&'a str]) -> &'a [&'a str] {
    loop {
        let Some(first) = w.first() else { return w };
        if is_assignment(first) {
            w = &w[1..];
            continue;
        }
        let takes_arg: &[&str] = match base(first) {
            "env" => &["-u", "-C", "-P", "--unset", "--chdir"],
            "sudo" => &["-u", "-g", "-C", "-D", "-h", "-p", "-U", "--user", "--group"],
            "nice" => &["-n", "--adjustment"],
            "timeout" => &["-s", "-k", "--signal", "--kill-after"],
            "xargs" => &["-n", "-I", "-L", "-P", "-s", "-E", "-J", "-R"],
            "command" | "exec" | "nohup" | "time" | "caffeinate" | "builtin" => &[],
            "sh" | "bash" | "zsh" | "dash" | "ksh" => {
                // Only `sh -c '…'` runs a command line; `sh script.sh` runs a file the guard can't see.
                let mut i = 1;
                let mut runs = false;
                while let Some(f) = w.get(i).filter(|f| f.starts_with('-')) {
                    runs |= !f.starts_with("--") && f.contains('c');
                    i += 1;
                }
                if !runs {
                    return w;
                }
                w = &w[i..];
                continue;
            }
            _ => return w,
        };
        let timeout = base(first) == "timeout";
        let mut i = 1;
        while let Some(f) = w.get(i) {
            if takes_arg.contains(f) {
                i += 2;
            } else if f.starts_with('-') || (base(first) == "env" && is_assignment(f)) {
                i += 1;
            } else {
                break;
            }
        }
        if timeout {
            i += 1;
        }
        w = w.get(i..).unwrap_or(&[]);
    }
}

/// The first word after `w`'s options, where `with_arg` lists the options that take a value.
fn verb_at<'a>(w: &'a [&'a str], with_arg: &[&str]) -> (usize, Option<&'a str>) {
    let mut i = 0;
    while let Some(f) = w.get(i) {
        if with_arg.contains(f) {
            i += 2;
        } else if f.starts_with('-') {
            i += 1;
        } else {
            return (i, Some(f));
        }
    }
    (i, None)
}

fn simctl(rest: &[&str], shown: &str) -> Option<Bypass> {
    let (i, verb) = verb_at(rest, &["--set", "--profiles"]);
    let act = match verb? {
        "boot" => Act::Boot,
        "bootstatus" if rest[i + 1..].iter().any(|a| *a == "-b") => Act::Boot,
        "shutdown" => Act::Stop,
        "create" | "clone" => Act::Make,
        "delete" => Act::Delete,
        _ => return None,
    };
    Some(Bypass { what: format!("{shown} {}", verb?), act })
}

/// What one command (its words, wrappers already taken off) does to a device. None: nothing the
/// guard refuses.
fn command(w: &[&str]) -> Option<Bypass> {
    let first = base(w.first()?);
    let rest = &w[1..];
    let hit = |what: &str, act| Some(Bypass { what: what.to_string(), act });
    match first {
        "xcrun" => {
            let (i, tool) = verb_at(rest, &["--sdk", "-sdk", "--toolchain", "-toolchain"]);
            (tool? == "simctl").then(|| simctl(&rest[i + 1..], "xcrun simctl")).flatten()
        }
        "simctl" => simctl(rest, "simctl"),
        "avdmanager" => {
            let (i, verb) = verb_at(rest, &[]);
            let what = rest.get(i + 1).copied();
            match (verb?, what) {
                ("create", Some("avd")) => hit("avdmanager create avd", Act::Make),
                ("delete", Some("avd")) => hit("avdmanager delete avd", Act::Delete),
                _ => None,
            }
        }
        "emulator" | "emulator64-arm64" | "emulator64-x86_64" => {
            rest.iter().any(|a| *a == "-avd" || *a == "--avd" || a.starts_with('@')).then(|| Bypass { what: "emulator -avd".into(), act: Act::Boot })
        }
        "simslim" | "avdslim" => {
            let only_asks = !rest.is_empty() && rest.iter().all(|a| matches!(*a, "--help" | "-h" | "--version" | "-V" | "help"));
            (!only_asks).then(|| Bypass { what: format!("{first} run directly"), act: Act::Boot })
        }
        "adb" => {
            let (i, verb) = verb_at(rest, &["-s", "-t", "-H", "-P", "-L"]);
            (verb? == "emu" && rest.get(i + 1) == Some(&"kill")).then(|| Bypass { what: "adb emu kill".into(), act: Act::Stop })
        }
        "flutter" => {
            let (i, verb) = verb_at(rest, &["--device-id", "-d"]);
            if verb? != "emulators" {
                return None;
            }
            let args = &rest[i + 1..];
            if args.iter().any(|a| *a == "--create") {
                hit("flutter emulators --create", Act::Make)
            } else if args.iter().any(|a| *a == "--launch" || a.starts_with("--launch=")) {
                hit("flutter emulators --launch", Act::Boot)
            } else {
                None
            }
        }
        "open" => {
            let opens_sim = rest.iter().enumerate().any(|(i, a)| {
                let app = a.trim_end_matches('/');
                base(app) == "Simulator.app" || (i > 0 && matches!(rest[i - 1], "-a" | "-b") && matches!(app, "Simulator" | "Simulator.app" | "com.apple.iphonesimulator"))
            });
            opens_sim.then(|| Bypass { what: "open Simulator.app".into(), act: Act::Boot })
        }
        _ => None,
    }
}

/// What `cmd`, a shell command line, would do to a simulator or emulator that only the board does:
/// the first such command in it, seen through `sh -c`, `env` and the like. None: nothing to refuse
/// (app work and listing pass, and so does text inside quotes that no shell runs).
pub fn bypass(cmd: &str) -> Option<Bypass> {
    let masked = unquoted(cmd);
    parts(&masked).into_iter().find_map(|(at, part)| {
        let words = words_of(cmd, part, at);
        let words: Vec<&str> = words.into_iter().filter(|w| !w.is_empty()).collect();
        command(unwrapped(&words))
    })
}

/// Whether one command (its words, wrappers already taken off) works a simulator, emulator or phone:
/// adb, simctl, idb, a UI test runner, `flutter run`/`drive`/`install`/`attach`/`screenshot`/`logs`, an
/// integration test, `xcodebuild` on a destination, or the board's own `tb device`.
fn works_device(w: &[&str]) -> bool {
    let Some(first) = w.first().map(|f| base(f)) else { return false };
    let rest = &w[1..];
    match first {
        "adb" | "simctl" | "idb" | "maestro" | "patrol" | "detox" | "appium" | "simslim" | "avdslim" => true,
        "xcrun" => {
            let (_, tool) = verb_at(rest, &["--sdk", "-sdk", "--toolchain", "-toolchain"]);
            matches!(tool, Some("simctl" | "devicectl" | "xctrace"))
        }
        "flutter" | "fvm" => {
            let rest = if first == "fvm" { rest.strip_prefix(&["flutter"]).unwrap_or(rest) } else { rest };
            let (i, verb) = verb_at(rest, &["--device-id", "-d"]);
            match verb {
                Some("run" | "drive" | "install" | "attach" | "screenshot" | "logs") => true,
                Some("test") => rest[i + 1..].iter().any(|a| a.contains("integration_test") || matches!(*a, "-d" | "--device-id") || a.starts_with("--device-id=")),
                _ => false,
            }
        }
        "xcodebuild" => rest.iter().any(|a| *a == "-destination" || a.starts_with("-destination=")),
        "tb" => matches!(verb_at(rest, &["--task"]).1, Some("device")),
        _ => {
            let gradle = first == "gradlew" || first == "gradle";
            gradle && rest.iter().any(|a| a.contains("connected") && a.contains("AndroidTest"))
        }
    }
}

/// Whether `cmd`, a shell command line, works a device: the hook marks such a call, and while a task's
/// calls keep working its lent devices the board doesn't take them back (`taskboardd::devreturn`).
pub fn uses_device(cmd: &str) -> bool {
    let masked = unquoted(cmd);
    parts(&masked).into_iter().any(|(at, part)| {
        let words = words_of(cmd, part, at);
        let words: Vec<&str> = words.into_iter().filter(|w| !w.is_empty()).collect();
        works_device(unwrapped(&words))
    })
}

/// The hook's refusal for `task` running `b`, saying what to run instead.
pub fn refusal(task: &str, b: &Bypass, tb: &str) -> String {
    let kinds = if cfg!(target_os = "linux") { "android [--model \"Pixel 9\"]" } else { "ios|android [--model \"iPhone 16\"]" };
    let instead = match b.act {
        Act::Boot => format!(
            "To boot a device lent to {task}, run {tb} device start <name> ({tb} device status lists {task}'s devices; {tb} device stop and \
             restart work the same way). None lent? {tb} task set {task} --device tag:<tag> borrows a free one from the pool ({tb} devices \
             lists the tags); none fits? {tb} device request --kind {kinds} --why \"<what for>\" asks the owner \
             for a new one. Need a feature slim mode turns off (android-auto, camera…)? {tb} device enable <feature> turns it on for \
             {task}'s loan."
        ),
        Act::Stop => format!("To shut down a device lent to {task}, run {tb} device stop <name>, which also gives it back to the pool; the board stops it when {task} hands it back."),
        Act::Make => format!(
            "To get a new one, run {tb} device request --kind {kinds} [--runtime <version>] --why \"<what for>\": \
             the owner approves it, then the board creates it, checks it and lends it to {task}. Or borrow one from the pool: {tb} task \
             set {task} --device tag:<tag> ({tb} devices lists the tags)."
        ),
        Act::Delete => format!(
            "Devices leave the board's pool only on the owner's word. If one is broken, report it: {tb} found \"<device> is broken\" \
             --detail \"<what you saw>\"."
        ),
    };
    format!(
        "{task} can't use {} itself: the board makes, boots and shuts down every simulator and emulator, so they don't pile up on the \
         {} or keep its memory after the task. {instead} App work on a lent, booted device passes: simctl install, launch, terminate, \
         io screenshot, spawn log, openurl and list; adb install, shell, logcat and devices.",
        b.what,
        taskboardd::pressure::MACHINE
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn act(cmd: &str) -> Option<Act> {
        bypass(cmd).map(|b| b.act)
    }

    #[test]
    fn refuses_device_lifecycle_commands() {
        assert_eq!(act("xcrun simctl boot 1A2B"), Some(Act::Boot));
        assert_eq!(act("xcrun simctl shutdown all"), Some(Act::Stop));
        assert_eq!(act("xcrun simctl create test com.apple.CoreSimulator.SimDeviceType.iPhone-16"), Some(Act::Make));
        assert_eq!(act("xcrun simctl clone 1A2B copy"), Some(Act::Make));
        assert_eq!(act("xcrun simctl delete unavailable"), Some(Act::Delete));
        assert_eq!(act("xcrun --sdk iphonesimulator simctl boot X"), Some(Act::Boot));
        assert_eq!(act("xcrun simctl --set /tmp/devs boot X"), Some(Act::Boot));
        assert_eq!(act("xcrun simctl bootstatus X -b"), Some(Act::Boot));
        assert_eq!(act("/Applications/Xcode.app/Contents/Developer/usr/bin/simctl boot X"), Some(Act::Boot));
        assert_eq!(act("avdmanager create avd -n p9 -k 'system-images;android-35;google_apis;arm64-v8a'"), Some(Act::Make));
        assert_eq!(act("avdmanager --verbose delete avd -n p9"), Some(Act::Delete));
        assert_eq!(act("emulator -avd Pixel_9 -no-snapshot"), Some(Act::Boot));
        assert_eq!(act("$ANDROID_HOME/emulator/emulator @Pixel_9"), Some(Act::Boot));
        assert_eq!(act("\"$ANDROID_HOME/emulator/emulator\" -avd Pixel_9 &"), Some(Act::Boot));
        assert_eq!(act("simslim boot 1A2B"), Some(Act::Boot));
        assert_eq!(act("~/bin/avdslim run Pixel_9"), Some(Act::Boot));
        assert_eq!(act("adb -s emulator-5554 emu kill"), Some(Act::Stop));
        assert_eq!(act("flutter emulators --launch apple_ios_simulator"), Some(Act::Boot));
        assert_eq!(act("flutter emulators --create --name p"), Some(Act::Make));
        assert_eq!(act("open -a Simulator"), Some(Act::Boot));
        assert_eq!(act("open /Applications/Xcode.app/Contents/Developer/Applications/Simulator.app/"), Some(Act::Boot));
    }

    #[test]
    fn sees_through_wrappers_and_chains() {
        assert_eq!(act("sh -c 'xcrun simctl boot X'"), Some(Act::Boot));
        assert_eq!(act("bash -lc \"cd ios && xcrun simctl boot X\""), Some(Act::Boot));
        assert_eq!(act("env DEVELOPER_DIR=/x xcrun simctl boot X"), Some(Act::Boot));
        assert_eq!(act("env -u FOO -i PATH=/bin emulator -avd P"), Some(Act::Boot));
        assert_eq!(act("ANDROID_SDK_ROOT=/sdk avdmanager create avd -n x -k y"), Some(Act::Make));
        assert_eq!(act("sudo -u me nohup emulator @P"), Some(Act::Boot));
        assert_eq!(act("timeout 30 xcrun simctl shutdown X"), Some(Act::Stop));
        assert_eq!(act("cd app && flutter pub get; xcrun simctl boot X"), Some(Act::Boot));
        assert_eq!(act("echo $(xcrun simctl create a b)"), Some(Act::Make));
        assert_eq!(act("(nice -n 5 emulator -avd P)"), Some(Act::Boot));
        assert_eq!(act("xcrun simctl list devices | grep Booted || xcrun simctl boot X"), Some(Act::Boot));
    }

    #[test]
    fn passes_app_work_and_listing() {
        for cmd in [
            "xcrun simctl list devices",
            "xcrun simctl list -j runtimes",
            "xcrun simctl install 1A2B build/App.app",
            "xcrun simctl launch --console 1A2B com.example.app",
            "xcrun simctl terminate booted com.example.app",
            "xcrun simctl io 1A2B screenshot /tmp/s.png",
            "xcrun simctl spawn 1A2B log stream --level debug",
            "xcrun simctl openurl booted https://example.com",
            "xcrun simctl bootstatus 1A2B",
            "xcrun simctl get_app_container booted com.example.app",
            "xcrun xcodebuild -version",
            "adb devices",
            "adb -s emulator-5554 install app.apk",
            "adb -s emulator-5554 shell am start -n com.example/.Main",
            "adb logcat -d",
            "emulator -list-avds",
            "avdmanager list avd",
            "simslim --version",
            "flutter emulators",
            "flutter run -d emulator-5554",
            "open build/report.html",
            "tb device start ios-1",
            "tb device stop ios-1 && tb device status",
            "tb device request --kind ios --model 'iPhone 16' --why 'needs a clean xcrun simctl boot'",
            "git commit -m \"guard emulator -avd and xcrun simctl boot\"",
            "grep -rn 'simctl boot' crates",
            "sh scripts/build.sh",
        ] {
            assert_eq!(bypass(cmd), None, "{cmd}");
        }
    }

    #[test]
    fn refusal_says_what_to_run_instead() {
        let boot = refusal("T7", &bypass("xcrun simctl boot X").unwrap(), "tb");
        assert!(boot.contains("xcrun simctl boot") && boot.contains("tb device start <name>") && boot.contains("tb device request --kind"), "{boot}");
        let stop = refusal("T7", &bypass("adb emu kill").unwrap(), "tb");
        assert!(stop.contains("tb device stop <name>"), "{stop}");
        let make = refusal("T7", &bypass("xcrun simctl create a b").unwrap(), "tb");
        assert!(make.contains("tb device request --kind ") && make.contains("lends it to T7"), "{make}");
        let slim = refusal("T7", &bypass("avdslim run P").unwrap(), "tb");
        assert!(slim.contains("avdslim run directly") && slim.contains("tb device start") && slim.contains("tb device enable <feature>"), "{slim}");
    }

    #[test]
    fn sees_commands_that_work_a_device() {
        for cmd in [
            "adb -s emulator-5554 shell input tap 10 10",
            "xcrun simctl io booted screenshot /tmp/a.png",
            "cd app && flutter run -d 1A2B",
            "fvm flutter drive --target=test_driver/app.dart",
            "flutter test integration_test/results_test.dart",
            "flutter test -d emulator-5554",
            "maestro test flows/login.yaml",
            "xcodebuild test -scheme App -destination 'id=1A2B'",
            "./gradlew connectedDebugAndroidTest",
            "tb device status",
            "timeout 600 adb logcat",
        ] {
            assert!(uses_device(cmd), "{cmd}");
        }
        for cmd in ["cargo test -p app", "flutter test test/results_test.dart", "flutter analyze", "xcodebuild -scheme App build", "echo 'adb shell'", "tb status", "git commit -m 'flutter run'"] {
            assert!(!uses_device(cmd), "{cmd}");
        }
    }
}

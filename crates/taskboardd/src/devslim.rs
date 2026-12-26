//! Slim mode (#1302): the board boots simulators and emulators through simslim (iOS) and avdslim
//! (Android), which turn off the background services a test run doesn't need. Slim mode is opt-in;
//! what a device keeps is named in the board's own feature words, set globally, per project and per
//! device. Agents' commands don't change: `tb device start` boots it slim or not.
//!
//! # Feature names
//!
//! Each board feature maps to what keeps it working in each tool. A name that means nothing on a
//! kind (bluetooth on an iOS simulator) does nothing there; one that's always on there (push on
//! Android, where Firebase messaging is never disabled) needs nothing.
//!
//! | Board name        | iOS: simslim                                  | Android: avdslim                                  |
//! |-------------------|-----------------------------------------------|---------------------------------------------------|
//! | `push`            | keeps `com.apple.apsd`                        | always on (FCM is never disabled)                 |
//! | `icloud`          | keeps the `icloud` category                   | —                                                 |
//! | `photos`          | keeps the `photos` category                   | `--keep=com.google.android.apps.photos`           |
//! | `store`           | keeps the `store` category                    | `--keep=com.android.vending`                      |
//! | `storekit`        | keeps simslim's storekit daemons (in-app purchase) | `--keep=com.android.vending` (Play Billing)  |
//! | `universal-links` | keeps `com.apple.swcd`                        | always on                                         |
//! | `siri`            | keeps the `siri` category                     | —                                                 |
//! | `search`          | keeps the `search` category (Spotlight)       | —                                                 |
//! | `health`          | keeps the `health` category                   | —                                                 |
//! | `widgets`         | keeps the `widgets` category                  | —                                                 |
//! | `maps`            | keeps `com.apple.Maps.mapssyncd`              | `--keep=com.google.android.apps.maps`             |
//! | `wallet`          | keeps `com.apple.passd`                       | —                                                 |
//! | `bluetooth`       | —                                             | `--skip=bluetooth`                                |
//! | `location`        | always on                                     | `--skip=location`                                 |
//! | `sync`            | —                                             | `--skip=sync` (auto-sync stays on)                |
//! | `background`      | —                                             | `--skip=bglimit` (no cap of 4 background apps)    |
//! | `setup`           | —                                             | `--skip=setup` (setup isn't marked done)          |
//! | `animations`      | always on                                     | `--skip=animations` (your own scales stay)        |
//! | `audio`           | always on                                     | host feature `audio` (`avdslim enable audio`)     |
//! | `camera`          | —                                             | host feature `camera`, and the camera apps kept   |
//! | `dpad`            | —                                             | host feature `dpad`                               |
//! | `boot-animation`  | —                                             | host feature `bootanim`                           |
//! | `android-auto`    | —                                             | `--keep=com.google.android.projection.gearhead`   |
//!
//! Raw names reach a tool as given: `ios:<category>` keeps one of simslim's categories (apps,
//! connectivity, family, health, icloud, mdm, messaging, other, photos, pim, search, siri, store,
//! telemetry, web, widgets), `ios:<launchd label>` keeps one daemon (`ios:com.apple.apsd`), and
//! `android:<package>` keeps one package (`android:com.google.android.tts`). Any other name is
//! refused, with the list, when it's set; one read from config.toml or a repo's file refuses the
//! slim boot that would use it.
//!
//! # Settings: global, project, device
//!
//! - Global: `[devices.slim]` in config.toml (`ios = true`, `android = true`, `keep = [...]` for
//!   both kinds or `keep = { ios = [...], android = [...] }`). `tb devices slim ios on|off` and
//!   `tb devices keep android android-auto` set it on the board over config.toml; `config` goes back.
//! - Project: `[devices]` in the repo's `.taskboard.toml` (`slim = true` or `{ ios = true }`,
//!   `keep = ["android-auto"]` or per kind), read for the task's project. `tb devices slim|keep …
//!   --project <name>` sets it on the board over the file.
//! - Device: `tb device set <name> --slim on|off|default --keep <features>`.
//!
//! Slim on or off: the narrowest level that says wins (device, then project, then global). Kept
//! features add up: the global list, then the project's, then the device's. Within a level the
//! board's own setting replaces the file's.
//!
//! # Boot
//!
//! - iOS: the kept features become a simslim profile (`except` categories, `keep` labels) in
//!   `<data>/devices/<name>.simslim.json`. A shut-down simulator is slimmed before it boots
//!   (`simslim on <udid> --preserve-boot-state --profile …`), a booted one with `simslim on`, which
//!   reboots it. A runtime whose overrides don't persist (before iOS 18.5) refuses that, so it's
//!   slimmed live after every boot (`on --no-reboot`); a feature newly kept on one that's still
//!   live-slim is turned back on with `simslim enable`. Slim mode turned off: `simslim off` once.
//! - Android: `avdslim start <avd> --keep=… --skip=…` boots it (on its own free port, from the
//!   golden snapshot when it has one) and slims it; a running one is slimmed with `avdslim on`. Host
//!   features are set with `avdslim enable|disable <feature> <avd>`, which needs a cold boot, so a
//!   running emulator is stopped first; the golden snapshot is re-baked (`avdslim bake`) when the
//!   kept set changed. A package newly kept on an emulator slimmed before is restored with
//!   `avdslim off` and the slim applied again. Slim mode turned off: audio and cameras back on, a
//!   plain boot, then `avdslim off` once.
//!
//! The last set a device was slimmed with is kept on its row (`slim_applied`), so the board knows
//! when it changed and when to undo it.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::Deserialize;
use serde_json::{json, Value};

use crate::app::App;
use crate::devadapter::{self, BootOpts, Tools};
use crate::device_doctor::{self, Kind};
use crate::util::*;
use crate::p;

// ---- The rules ----

/// What a board feature keeps on iOS.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Ios {
    /// A simslim category, kept whole (`except`).
    Category(&'static str),
    /// launchd labels kept (`keep`).
    Labels(&'static [&'static str]),
    /// simslim never turns it off.
    Always,
    /// Means nothing on a simulator.
    No,
}

/// What a board feature keeps on Android.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Android {
    /// Packages kept (`--keep=`).
    Packages(&'static [&'static str]),
    /// A settings group avdslim leaves alone (`--skip=`).
    Skip(&'static str),
    /// A host feature in the AVD's config.ini (`avdslim enable <f> <avd>`), and guest packages kept.
    Host(&'static str, &'static [&'static str]),
    Always,
    No,
}

struct Feature {
    name: &'static str,
    ios: Ios,
    android: Android,
}

const STOREKIT: &[&str] = &[
    "com.apple.storekitd",
    "com.apple.itunesstored",
    "com.apple.amsaccountsd",
    "com.apple.amsengagementd",
    "com.apple.amsondevicestoraged",
    "com.apple.passd",
    "com.apple.financed",
];

const FEATURES: &[Feature] = &[
    Feature { name: "push", ios: Ios::Labels(&["com.apple.apsd"]), android: Android::Always },
    Feature { name: "icloud", ios: Ios::Category("icloud"), android: Android::No },
    Feature { name: "photos", ios: Ios::Category("photos"), android: Android::Packages(&["com.google.android.apps.photos"]) },
    Feature { name: "store", ios: Ios::Category("store"), android: Android::Packages(&["com.android.vending"]) },
    Feature { name: "storekit", ios: Ios::Labels(STOREKIT), android: Android::Packages(&["com.android.vending"]) },
    Feature { name: "universal-links", ios: Ios::Labels(&["com.apple.swcd"]), android: Android::Always },
    Feature { name: "siri", ios: Ios::Category("siri"), android: Android::No },
    Feature { name: "search", ios: Ios::Category("search"), android: Android::No },
    Feature { name: "health", ios: Ios::Category("health"), android: Android::No },
    Feature { name: "widgets", ios: Ios::Category("widgets"), android: Android::No },
    Feature { name: "maps", ios: Ios::Labels(&["com.apple.Maps.mapssyncd"]), android: Android::Packages(&["com.google.android.apps.maps"]) },
    Feature { name: "wallet", ios: Ios::Labels(&["com.apple.passd"]), android: Android::No },
    Feature { name: "bluetooth", ios: Ios::No, android: Android::Skip("bluetooth") },
    Feature { name: "location", ios: Ios::Always, android: Android::Skip("location") },
    Feature { name: "sync", ios: Ios::No, android: Android::Skip("sync") },
    Feature { name: "background", ios: Ios::No, android: Android::Skip("bglimit") },
    Feature { name: "setup", ios: Ios::No, android: Android::Skip("setup") },
    Feature { name: "animations", ios: Ios::Always, android: Android::Skip("animations") },
    Feature { name: "audio", ios: Ios::Always, android: Android::Host("audio", &[]) },
    Feature {
        name: "camera",
        ios: Ios::No,
        android: Android::Host("camera", &["com.android.camera2", "com.android.cameraextensions", "com.android.DeviceAsWebcam"]),
    },
    Feature { name: "dpad", ios: Ios::No, android: Android::Host("dpad", &[]) },
    Feature { name: "boot-animation", ios: Ios::No, android: Android::Host("bootanim", &[]) },
    Feature { name: "android-auto", ios: Ios::No, android: Android::Packages(&["com.google.android.projection.gearhead"]) },
];

/// simslim's categories (`simslim profiles`), for `ios:<category>`.
pub const IOS_CATEGORIES: &[&str] =
    &["apps", "connectivity", "family", "health", "icloud", "mdm", "messaging", "other", "photos", "pim", "search", "siri", "store", "telemetry", "web", "widgets"];

/// avdslim's host features, each set on every slim boot of an emulator.
const HOST_FEATURES: &[&str] = &["audio", "camera", "dpad", "bootanim"];

fn feature(name: &str) -> Option<&'static Feature> {
    FEATURES.iter().find(|f| f.name == name)
}

fn kind_word(k: Kind) -> &'static str {
    match k {
        Kind::Ios => "ios",
        Kind::Android => "android",
    }
}

fn kind_title(k: Kind) -> &'static str {
    match k {
        Kind::Ios => "an iOS simulator",
        Kind::Android => "an Android emulator",
    }
}

fn is_label(s: &str) -> bool {
    s.contains('.') && !s.starts_with('.') && !s.ends_with('.') && s.chars().all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
}

/// "push, icloud, … or ios:<category or launchd label>, android:<package>": every name, for a refusal.
fn names_text(kind: Option<Kind>) -> String {
    let names: Vec<&str> = FEATURES.iter().filter(|f| kind.is_none_or(|k| applies(f, k))).map(|f| f.name).collect();
    let raw = match kind {
        Some(Kind::Ios) => "ios:<simslim category or launchd label>",
        Some(Kind::Android) => "android:<package>",
        None => "ios:<simslim category or launchd label>, android:<package>",
    };
    format!("{}, or {raw}", names.join(", "))
}

fn applies(f: &Feature, k: Kind) -> bool {
    match k {
        Kind::Ios => f.ios != Ios::No,
        Kind::Android => f.android != Android::No,
    }
}

/// A feature name as the board keeps it: a board name in lowercase, a raw one with its tool's part
/// as given (labels and packages have capitals). Err: why it isn't one, with the list.
pub fn clean_name(name: &str, kind: Option<Kind>) -> std::result::Result<String, String> {
    let n = name.trim();
    let lower = n.to_lowercase();
    let unknown = || format!("“{n}” isn't a feature slim mode knows. Features: {}.", names_text(kind));
    let (raw_kind, rest) = if let Some(r) = lower.strip_prefix("ios:") {
        (Some(Kind::Ios), &n[n.len() - r.len()..])
    } else if let Some(r) = lower.strip_prefix("android:") {
        (Some(Kind::Android), &n[n.len() - r.len()..])
    } else {
        (None, "")
    };
    match raw_kind {
        Some(Kind::Ios) => {
            let rest = rest.trim();
            if IOS_CATEGORIES.contains(&rest.to_lowercase().as_str()) {
                Ok(format!("ios:{}", rest.to_lowercase()))
            } else if is_label(rest) {
                Ok(format!("ios:{rest}"))
            } else {
                Err(format!("“{n}” isn't a simslim category or launchd label. Categories: {}; a label looks like ios:com.apple.apsd.", IOS_CATEGORIES.join(", ")))
            }
        }
        Some(Kind::Android) => {
            let rest = rest.trim();
            if is_label(rest) {
                Ok(format!("android:{rest}"))
            } else {
                Err(format!("“{n}” isn't an Android package. Give one like android:com.google.android.tts."))
            }
        }
        None => match feature(&lower) {
            Some(_) => Ok(lower),
            None => Err(unknown()),
        },
    }
}

/// Whether a clean name does anything on (or is always on for) `kind`.
fn names_kind(name: &str, kind: Kind) -> bool {
    match (name.strip_prefix("ios:"), name.strip_prefix("android:")) {
        (Some(_), _) => kind == Kind::Ios,
        (_, Some(_)) => kind == Kind::Android,
        _ => feature(name).is_some_and(|f| applies(f, kind)),
    }
}

/// Names given for one kind (a device, or `tb devices keep ios …`): each must be one slim mode
/// knows and mean something on that kind; refused with the list otherwise.
pub fn check_for(names: &[String], kind: Kind) -> Result<Vec<String>> {
    let mut out: Vec<String> = vec![];
    for n in names.iter().map(|n| n.trim()).filter(|n| !n.is_empty()) {
        let c = clean_name(n, Some(kind)).or_else(|e| err(400, e))?;
        if !names_kind(&c, kind) {
            return err(400, format!("“{c}” means nothing on {}. Its features: {}.", kind_title(kind), names_text(Some(kind))));
        }
        if !out.contains(&c) {
            out.push(c);
        }
    }
    Ok(out)
}

/// What simslim keeps: the profile's `except` categories and `keep` labels.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct IosPlan {
    pub except: Vec<String>,
    pub keep: Vec<String>,
}

/// What avdslim keeps: packages (`--keep=`), settings groups (`--skip=`), host features enabled.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct AndroidPlan {
    pub keep: Vec<String>,
    pub skip: Vec<String>,
    pub host: Vec<String>,
}

fn push_new(v: &mut Vec<String>, s: &str) {
    if !v.iter().any(|x| x == s) {
        v.push(s.to_string());
    }
}

pub fn ios_plan(features: &[String]) -> IosPlan {
    let mut p = IosPlan::default();
    for n in features {
        if let Some(raw) = n.strip_prefix("ios:") {
            if IOS_CATEGORIES.contains(&raw) {
                push_new(&mut p.except, raw);
            } else {
                push_new(&mut p.keep, raw);
            }
            continue;
        }
        match feature(n).map(|f| f.ios) {
            Some(Ios::Category(c)) => push_new(&mut p.except, c),
            Some(Ios::Labels(ls)) => ls.iter().for_each(|l| push_new(&mut p.keep, l)),
            _ => {}
        }
    }
    p
}

pub fn android_plan(features: &[String]) -> AndroidPlan {
    let mut p = AndroidPlan::default();
    for n in features {
        if let Some(raw) = n.strip_prefix("android:") {
            push_new(&mut p.keep, raw);
            continue;
        }
        match feature(n).map(|f| f.android) {
            Some(Android::Packages(ps)) => ps.iter().for_each(|x| push_new(&mut p.keep, x)),
            Some(Android::Skip(g)) => push_new(&mut p.skip, g),
            Some(Android::Host(h, ps)) => {
                push_new(&mut p.host, h);
                ps.iter().for_each(|x| push_new(&mut p.keep, x));
            }
            _ => {}
        }
    }
    p
}

impl AndroidPlan {
    /// `--keep=<pkg>` for each package, `--skip=<groups>`.
    fn args(&self) -> Vec<String> {
        let mut a: Vec<String> = self.keep.iter().map(|k| format!("--keep={k}")).collect();
        if !self.skip.is_empty() {
            a.push(format!("--skip={}", self.skip.join(",")));
        }
        a
    }
}

// ---- Settings ----

/// A feature list for both kinds (`keep = [...]`) or per kind (`keep = { ios = [...], android = [...] }`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum KindLists {
    Both(Vec<String>),
    PerKind {
        #[serde(default)]
        ios: Vec<String>,
        #[serde(default)]
        android: Vec<String>,
    },
}

impl Default for KindLists {
    fn default() -> Self {
        KindLists::Both(vec![])
    }
}

impl KindLists {
    fn of(&self, k: Kind) -> Vec<String> {
        match (self, k) {
            (KindLists::Both(v), _) => v.clone(),
            (KindLists::PerKind { ios, .. }, Kind::Ios) => ios.clone(),
            (KindLists::PerKind { android, .. }, Kind::Android) => android.clone(),
        }
    }
}

/// `[devices.slim]` in config.toml: slim mode for each kind (off by default) and what it keeps.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct SlimConfig {
    pub ios: bool,
    pub android: bool,
    pub keep: KindLists,
}

/// One level's word for one kind: slim on or off (None: it doesn't say), and what it keeps (None:
/// it doesn't say).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Say {
    pub slim: Option<bool>,
    pub keep: Option<Vec<String>>,
}

impl Say {
    /// `self` over `under`: each part this one says replaces that one's.
    fn over(self, under: Say) -> Say {
        Say { slim: self.slim.or(under.slim), keep: self.keep.or(under.keep) }
    }

    fn is_empty(&self) -> bool {
        self.slim.is_none() && self.keep.is_none()
    }

    fn json(&self) -> Value {
        json!({"slim": self.slim, "keep": self.keep})
    }
}

/// The board's own setting, over config.toml and the repos' files: `{"ios": {"slim", "keep"},
/// "android": {…}, "projects": {"<name>": {"ios": {…}, "android": {…}}}}`.
const KEY: &str = "device_slim";

fn board_setting(app: &App) -> Value {
    let s = crate::reqcache::setting(app, KEY).ok().flatten();
    Value::Object(jloads_obj(s.as_deref()))
}

fn say_of(v: &Value) -> Say {
    Say {
        slim: v["slim"].as_bool(),
        keep: v["keep"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()),
    }
}

/// The global level for `kind`: the board's setting over config.toml's.
fn global(app: &App, kind: Kind) -> (Say, &'static str) {
    let c = &app.cfg.devices.slim;
    let cfg = Say { slim: Some(if kind == Kind::Ios { c.ios } else { c.android }), keep: Some(c.keep.of(kind)) };
    let board = say_of(&board_setting(app)[kind_word(kind)]);
    let from = if board.slim.is_some() { "board" } else { "config" };
    (board.over(cfg), from)
}

/// `[devices]` in a repo's `.taskboard.toml`, for each kind, and what's wrong with it.
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RepoSlim {
    pub ios: Say,
    pub android: Say,
    pub problem: Option<String>,
}

impl RepoSlim {
    fn of(&self, k: Kind) -> Say {
        if k == Kind::Ios {
            self.ios.clone()
        } else {
            self.android.clone()
        }
    }
}

fn strings(v: &toml::Value) -> Option<Vec<String>> {
    v.as_array()?.iter().map(|x| x.as_str().map(str::to_string)).collect()
}

pub fn parse_repo(text: &str) -> RepoSlim {
    let file = crate::areas::FILE;
    let mut out = RepoSlim::default();
    let doc: toml::Table = match toml::from_str(text) {
        Ok(d) => d,
        Err(e) => {
            out.problem = Some(format!("{file} isn't valid TOML: {}", one_line(&e.to_string(), 200)));
            return out;
        }
    };
    let Some(dev) = doc.get("devices") else { return out };
    let Some(dev) = dev.as_table() else {
        out.problem = Some(format!("{file}: devices should be a table ([devices])."));
        return out;
    };
    match dev.get("slim") {
        None => {}
        Some(toml::Value::Boolean(b)) => {
            out.ios.slim = Some(*b);
            out.android.slim = Some(*b);
        }
        Some(toml::Value::Table(t)) => {
            out.ios.slim = t.get("ios").and_then(|v| v.as_bool());
            out.android.slim = t.get("android").and_then(|v| v.as_bool());
        }
        Some(_) => out.problem = Some(format!("{file}: [devices] slim should be true, false or {{ ios = true, android = false }}.")),
    }
    match dev.get("keep") {
        None => {}
        Some(v @ toml::Value::Array(_)) => match strings(v) {
            Some(l) => {
                out.ios.keep = Some(l.clone());
                out.android.keep = Some(l);
            }
            None => out.problem = Some(format!("{file}: [devices] keep should be a list of feature names.")),
        },
        Some(toml::Value::Table(t)) => {
            out.ios.keep = t.get("ios").and_then(strings);
            out.android.keep = t.get("android").and_then(strings);
        }
        Some(_) => out.problem = Some(format!("{file}: [devices] keep should be a list of feature names, or {{ ios = [...], android = [...] }}.")),
    }
    out
}

type Stamp = Option<(SystemTime, u64)>;
static CACHE: Lazy<Mutex<HashMap<PathBuf, (Stamp, RepoSlim)>>> = Lazy::new(|| Mutex::new(HashMap::new()));

/// `[devices]` in the repo at `repo`, read again when the file changes.
pub fn of_repo(repo: &Path) -> RepoSlim {
    let file = repo.join(crate::areas::FILE);
    let stamp = std::fs::metadata(&file).ok().map(|m| (m.modified().unwrap_or(SystemTime::UNIX_EPOCH), m.len()));
    let mut cache = CACHE.lock();
    if let Some((s, r)) = cache.get(&file) {
        if *s == stamp {
            return r.clone();
        }
    }
    let r = match stamp {
        None => RepoSlim::default(),
        Some(_) => std::fs::read_to_string(&file).map(|t| parse_repo(&t)).unwrap_or_default(),
    };
    cache.insert(file, (stamp, r.clone()));
    r
}

/// The project level for `kind`: the board's per-project setting over the repo's file.
fn project_say(app: &App, project: &str, kind: Kind) -> (Say, Option<String>) {
    let repo = crate::projects::project_path(app, Some(project)).ok().flatten().map(|p| of_repo(Path::new(&p))).unwrap_or_default();
    let board = say_of(&board_setting(app)["projects"][project][kind_word(kind)]);
    (board.over(repo.of(kind)), repo.problem)
}

/// The device's own word: its `slim` column (null: default) and `slim_keep`.
fn device_say(d: &Row) -> Say {
    let keep: Option<Vec<String>> = d.s("slim_keep").and_then(|s| serde_json::from_str(s).ok());
    Say { slim: d.i("slim").map(|v| v != 0), keep }
}

/// Slim mode for one boot: on or off, which level said so, the features kept, and what's wrong
/// with a setting it read (which refuses a slim boot). `needed` and `loan`: those of the kept
/// features the task (with its goal) needs, and those turned on for its loan alone (`devfeatures`).
#[derive(Debug, Default, Clone, PartialEq)]
pub struct Resolved {
    pub slim: bool,
    pub from: &'static str,
    pub features: Vec<String>,
    pub problem: Option<String>,
    pub needed: Vec<String>,
    pub loan: Vec<String>,
}

/// Slim mode for `d` (a simulator or emulator) lent to a task of `project`: the narrowest level's
/// slim, and the kept features of every level, in order.
pub fn resolve(app: &App, d: &Row, project: Option<&str>) -> Option<Resolved> {
    resolve_for(app, d, project, &[], &[])
}

/// `resolve`, then the features the task needs and those its loan turned on, kept on top.
pub fn resolve_for(app: &App, d: &Row, project: Option<&str>, needed: &[String], loan: &[String]) -> Option<Resolved> {
    let kind = device_doctor::kind_of(d)?;
    let (g, gfrom) = global(app, kind);
    let (p, problem) = match project.filter(|p| !p.trim().is_empty()) {
        Some(p) => project_say(app, p, kind),
        None => (Say::default(), None),
    };
    let dv = device_say(d);
    let (slim, from) = match (dv.slim, p.slim) {
        (Some(s), _) => (s, "device"),
        (None, Some(s)) => (s, "project"),
        (None, None) => (g.slim.unwrap_or(false), gfrom),
    };
    let mut out = Resolved { slim, from, features: vec![], problem, needed: vec![], loan: vec![] };
    let levels = [
        ("config.toml or tb devices keep", g.keep.unwrap_or_default()),
        ("the project", p.keep.unwrap_or_default()),
        ("the device", dv.keep.unwrap_or_default()),
        ("the task or its goal", needed.to_vec()),
        ("this loan", loan.to_vec()),
    ];
    for (i, (level, list)) in levels.into_iter().enumerate() {
        for n in list {
            match clean_name(&n, Some(kind)) {
                Ok(c) if names_kind(&c, kind) => {
                    push_new(&mut out.features, &c);
                    match i {
                        3 => push_new(&mut out.needed, &c),
                        4 => push_new(&mut out.loan, &c),
                        _ => {}
                    }
                }
                Ok(_) => {}
                Err(e) => {
                    out.problem.get_or_insert(format!("{e} (kept by {level})"));
                }
            }
        }
    }
    Some(out)
}

/// Slim mode for `d` lent to `task`: its project's settings, the features it and its goal need, and
/// those turned on for its loan of `d`.
pub fn resolve_task(app: &App, d: &Row, task: Option<&Row>) -> Option<Resolved> {
    let project = task.and_then(|t| t.s("project")).map(str::to_string);
    let (needed, loan) = match task {
        Some(t) => (
            crate::devfeatures::needed(app, t).unwrap_or_default(),
            crate::devfeatures::on_loan(app, &d.st("name"), t.id()).unwrap_or_default(),
        ),
        None => (vec![], vec![]),
    };
    resolve_for(app, d, project.as_deref(), &needed, &loan)
}

/// The boot options for `d` lent to `task` (its project's settings and its features count), or for
/// the device alone.
pub fn boot_opts(app: &App, d: &Row, task: Option<&Row>) -> BootOpts {
    match resolve_task(app, d, task) {
        Some(r) => BootOpts { slim: r.slim, features: r.features, problem: r.problem },
        None => BootOpts::default(),
    }
}

/// `slim` for a device in `tb devices`: on or off for its loan, what it keeps (and which of those
/// its task needs, or its loan turned on), and its own setting.
pub fn device_json(app: &App, d: &Row, task: Option<&Row>) -> Value {
    let Some(r) = resolve_task(app, d, task) else { return Value::Null };
    let own = device_say(d);
    json!({"on": r.slim, "from": r.from, "features": r.features, "problem": r.problem, "needed": r.needed, "loan": r.loan,
           "own": {"slim": own.slim.map(|s| if s { "on" } else { "off" }), "keep": own.keep}})
}

/// Every feature name for `kind`, for a handoff or a refusal.
pub fn feature_names(kind: Option<Kind>) -> String {
    names_text(kind)
}

/// `slim` in `GET /devices`: the global level for each kind, and each project that says something.
pub fn overview_json(app: &App) -> Result<Value> {
    let mut kinds = serde_json::Map::new();
    let here: &[Kind] = if app.cfg.devices.apple { &[Kind::Ios, Kind::Android] } else { &[Kind::Android] };
    for &k in here {
        let (g, from) = global(app, k);
        kinds.insert(kind_word(k).into(), json!({"on": g.slim.unwrap_or(false), "from": from, "keep": g.keep.unwrap_or_default()}));
    }
    let mut projects = vec![];
    for pr in crate::projects::list_projects(app)? {
        let Some(name) = pr["name"].as_str().filter(|n| !n.is_empty()) else { continue };
        let mut entry = serde_json::Map::new();
        for &k in here {
            let (s, _) = project_say(app, name, k);
            if !s.is_empty() {
                entry.insert(kind_word(k).into(), s.json());
            }
        }
        if !entry.is_empty() {
            entry.insert("name".into(), json!(name));
            projects.push(Value::Object(entry));
        }
    }
    Ok(json!({"kinds": kinds, "projects": projects}))
}

/// The kinds a request names: ios, android, or all.
fn kinds_of(body: &Value) -> Result<Vec<Kind>> {
    match body_str(body, "kind").trim().to_lowercase().as_str() {
        "ios" | "ios simulator" | "simulator" => Ok(vec![Kind::Ios]),
        "android" | "android emulator" | "emulator" => Ok(vec![Kind::Android]),
        "all" | "both" => Ok(vec![Kind::Ios, Kind::Android]),
        k => err(400, format!("“{k}” isn't a kind slim mode boots. Say ios, android or all.")),
    }
}

/// `kinds_of`, without the ones only a Mac runs where the board has none.
fn kinds_here(app: &App, body: &Value) -> Result<Vec<Kind>> {
    let mut kinds = kinds_of(body)?;
    if kinds == [Kind::Ios] {
        crate::devices::check_kind(app, kind_word(Kind::Ios))?;
    }
    kinds.retain(|k| *k != Kind::Ios || app.cfg.devices.apple);
    Ok(kinds)
}

/// Where a board setting goes: the global level, or a project's (which must be on the board).
fn setting_path(app: &App, body: &Value) -> Result<Option<String>> {
    match body_str(body, "project").trim() {
        "" => Ok(None),
        p if crate::projects::project_path(app, Some(p))?.is_some() => Ok(Some(p.to_string())),
        p => err(404, format!("There's no project called {p}. tb projects lists them.")),
    }
}

fn save(app: &App, project: Option<&str>, kinds: &[Kind], change: impl Fn(&mut serde_json::Map<String, Value>) -> Result<()>) -> Result<()> {
    let mut all = board_setting(app);
    for k in kinds {
        let slot = match project {
            Some(p) => &mut all["projects"][p][kind_word(*k)],
            None => &mut all[kind_word(*k)],
        };
        if !slot.is_object() {
            *slot = json!({});
        }
        change(slot.as_object_mut().expect("an object"))?;
    }
    // Drop what says nothing, so `config` really goes back.
    if let Some(ps) = all["projects"].as_object_mut() {
        for v in ps.values_mut() {
            if let Some(o) = v.as_object_mut() {
                o.retain(|_, s| s.as_object().is_some_and(|m| !m.is_empty()));
            }
        }
        ps.retain(|_, v| v.as_object().is_some_and(|m| !m.is_empty()));
    }
    if let Some(o) = all.as_object_mut() {
        o.retain(|_, s| s.as_object().is_some_and(|m| !m.is_empty()));
    }
    crate::reqcache::forget_setting(KEY);
    let empty = all.as_object().is_none_or(|o| o.is_empty());
    app.db.set_setting(KEY, (!empty).then(|| jdumps(&all)).as_deref())?;
    Ok(())
}

/// `POST /devices/slim` (`tb devices slim ios on [--project <name>]`): `{"kind", "slim": on | off |
/// config, "project"?}`. `config` goes back to config.toml's (or the repo file's, for a project).
pub fn set_slim(app: &App, body: &Value) -> Result<Value> {
    let kinds = kinds_here(app, body)?;
    let project = setting_path(app, body)?;
    let word = match &body["slim"] {
        Value::Bool(b) => if *b { "on" } else { "off" }.to_string(),
        v => v.as_str().unwrap_or("").trim().to_lowercase(),
    };
    let val = match word.as_str() {
        "on" | "true" | "yes" => Some(true),
        "off" | "false" | "no" => Some(false),
        "config" | "default" => None,
        w => return err(400, format!("“{w}” isn't on, off or config.")),
    };
    save(app, project.as_deref(), &kinds, |o| {
        match val {
            Some(b) => o.insert("slim".into(), json!(b)),
            None => o.remove("slim"),
        };
        Ok(())
    })?;
    crate::devices::overview(app)
}

/// `POST /devices/keep` (`tb devices keep android android-auto [--project <name>]`): `{"kind",
/// "keep": [names] | "none" | "config", "project"?}`. Replaces that level's list.
pub fn set_keep(app: &App, body: &Value) -> Result<Value> {
    let kinds = kinds_here(app, body)?;
    let project = setting_path(app, body)?;
    let list = keep_arg(&body["keep"]);
    let val: Option<Vec<String>> = match list.as_slice() {
        [w] if w.eq_ignore_ascii_case("config") || w.eq_ignore_ascii_case("default") => None,
        [w] if w.eq_ignore_ascii_case("none") => Some(vec![]),
        [] => return err(400, format!("Name the features to keep, none, or config. Features: {}.", names_text(None))),
        names => {
            // Checked against each kind named; for `all`, a name need only mean something on one.
            let mut clean = vec![];
            for n in names {
                let c = clean_name(n, kinds.first().copied().filter(|_| kinds.len() == 1)).or_else(|e| err(400, e))?;
                if !kinds.iter().any(|k| names_kind(&c, *k)) {
                    return err(400, format!("“{c}” means nothing on {}. Its features: {}.", kind_title(kinds[0]), names_text(Some(kinds[0]))));
                }
                push_new(&mut clean, &c);
            }
            Some(clean)
        }
    };
    save(app, project.as_deref(), &kinds, |o| {
        match &val {
            Some(l) => o.insert("keep".into(), json!(l)),
            None => o.remove("keep"),
        };
        Ok(())
    })?;
    crate::devices::overview(app)
}

/// A feature list from a request: a JSON list, or a comma list.
pub fn keep_arg(v: &Value) -> Vec<String> {
    let items: Vec<String> = match v {
        Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect(),
        Value::String(s) => vec![s.clone()],
        _ => vec![],
    };
    items.iter().flat_map(|s| s.split(',')).map(|s| s.trim().to_string()).filter(|s| !s.is_empty()).collect()
}

/// The device's `slim` and `slim_keep` columns from `tb device set --slim on|off|default --keep …`.
pub fn device_fields(d: &Row, body: &Value) -> Result<Vec<(&'static str, Value)>> {
    let mut f = vec![];
    if body.get("slim").is_none() && body.get("slim_keep").is_none() {
        return Ok(f);
    }
    let Some(kind) = device_doctor::kind_of(d) else {
        return err(400, format!("{} isn't a simulator or emulator the board boots, so it has no slim mode.", d.st("name")));
    };
    if body.get("slim").is_some() {
        let word = match &body["slim"] {
            Value::Bool(b) => if *b { "on" } else { "off" }.to_string(),
            v => v.as_str().unwrap_or("").trim().to_lowercase(),
        };
        f.push((
            "slim",
            match word.as_str() {
                "on" | "true" | "yes" => json!(1),
                "off" | "false" | "no" => json!(0),
                "default" | "config" | "none" | "" => Value::Null,
                w => return err(400, format!("“{w}” isn't on, off or default.")),
            },
        ));
    }
    if body.get("slim_keep").is_some() {
        let list = keep_arg(&body["slim_keep"]);
        f.push((
            "slim_keep",
            match list.as_slice() {
                [w] if w.eq_ignore_ascii_case("none") || w.eq_ignore_ascii_case("default") => Value::Null,
                [] => Value::Null,
                names => json!(jdumps(&json!(check_for(names, kind)?))),
            },
        ));
    }
    Ok(f)
}

// ---- Booting slim ----

/// What the board last slimmed a device with: its kept features, and whether it was slimmed live
/// (an iOS runtime that doesn't keep overrides). None: not slimmed by the board.
#[derive(Debug, Clone, PartialEq)]
struct Applied {
    features: Vec<String>,
    live: bool,
}

fn applied(d: &Row) -> Option<Applied> {
    let v: Value = serde_json::from_str(d.s("slim_applied")?).ok()?;
    Some(Applied {
        features: v["features"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(str::to_string)).collect()).unwrap_or_default(),
        live: v["live"] == true,
    })
}

fn save_applied(app: &App, d: &Row, a: Option<&Applied>) -> Result<()> {
    let v = a.map(|a| jdumps(&json!({"features": a.features, "live": a.live, "at": now_iso()})));
    app.db.x("UPDATE devices SET slim_applied = ? WHERE id = ?", p![v, d.id()])?;
    Ok(())
}

/// The features the board last slimmed `d` with, and whether that slim was live. None: not slimmed.
pub(crate) fn applied_set(d: &Row) -> Option<(Vec<String>, bool)> {
    applied(d).map(|a| (a.features, a.live))
}

/// A booted iOS simulator, slimmed, that only gains features: turns them on live with `simslim
/// enable` (no reboot). False when the change also turns something off, which takes the boot path.
pub(crate) fn ios_gain(app: &App, tools: &Tools, d: &Row, udid: &str, opts: &BootOpts) -> Result<bool> {
    let Some(a) = applied(d) else { return Ok(false) };
    if a.features.iter().any(|f| !opts.features.contains(f)) {
        return Ok(false);
    }
    check_problem(d, opts)?;
    let (was, now) = (ios_plan(&a.features), ios_plan(&opts.features));
    let mut items: Vec<String> = now.except.iter().filter(|c| !was.except.contains(c)).cloned().collect();
    items.extend(now.keep.iter().filter(|l| !was.keep.contains(l)).cloned());
    if !items.is_empty() {
        crate::progress::stage(&format!("turning {} on on {}", items.join(", "), d.st("name")));
        run(tools, &tool(tools, "simslim")?, &args(&["enable", udid, &items.join(",")]), tools.boot_timeout)
            .or_else(|e| err(409, format!("Couldn't turn {} on on {}: {e}", items.join(", "), d.st("name"))))?;
    }
    save_applied(app, d, Some(&Applied { features: opts.features.clone(), live: a.live }))?;
    Ok(true)
}

/// Whether changing a running emulator to `opts.features` takes a cold boot: its host features
/// change, or it boots from a golden snapshot that must be baked again.
pub(crate) fn android_cold(tools: &Tools, d: &Row, opts: &BootOpts, avd: &str) -> bool {
    let before = applied(d);
    let changed = before.as_ref().is_none_or(|b| b.features != opts.features);
    let host_changed = before.as_ref().is_none_or(|b| android_plan(&b.features).host != android_plan(&opts.features).host);
    host_changed || (changed && golden(tools, avd))
}

fn tool(tools: &Tools, name: &str) -> Result<PathBuf> {
    match device_doctor::slim_tool(&tools.env, name) {
        Some(t) => Ok(t.path),
        None => err(409, format!("{name} isn't installed, so slim mode can't boot this. tb devices doctor says how to get it.")),
    }
}

/// Runs a slim tool with the doctor's Android variables set (avdslim finds the SDK by them).
fn run(tools: &Tools, prog: &Path, args: &[String], timeout: f64) -> std::result::Result<String, String> {
    let envs: Vec<(String, String)> = tools.env.vars.iter().map(|(k, v)| (k.clone(), v.clone())).collect();
    match crate::proc::run_with(prog, args, None, timeout, &envs, None) {
        Ok(o) if o.code == Some(0) => Ok(o.stdout),
        Ok(o) => {
            let said = one_line(if o.stderr.trim().is_empty() { &o.stdout } else { &o.stderr }, 300);
            Err(if said.is_empty() { format!("{} {} exited {}", prog.display(), args.join(" "), o.code.unwrap_or(-1)) } else { said })
        }
        Err(crate::proc::RunError::TimedOut) => Err(format!("{} {} took over {} seconds", prog.display(), args.join(" "), timeout.round())),
        Err(crate::proc::RunError::Spawn(e)) => Err(format!("{} couldn't start: {e}", prog.display())),
    }
}

fn args(a: &[&str]) -> Vec<String> {
    a.iter().map(|s| s.to_string()).collect()
}

fn refuse_slim<T>(d: &Row, e: &str) -> Result<T> {
    let name = d.st("name");
    err(409, format!("Couldn't boot {name} slim: {e}. tb device set {name} --slim off boots it without slim mode."))
}

/// A refusal for a setting slim mode can't read.
fn check_problem(d: &Row, opts: &BootOpts) -> Result<()> {
    match &opts.problem {
        Some(p) => err(409, format!("Can't boot {} slim: {p}", d.st("name"))),
        None => Ok(()),
    }
}

/// The simslim profile for a boot, written where the device's log goes.
fn write_profile(tools: &Tools, d: &Row, plan: &IosPlan) -> Result<PathBuf> {
    let path = tools.logs.join(format!("{}.simslim.json", d.st("name")));
    let body = json!({"name": format!("taskboard-{}", d.st("name")), "description": "Slim mode: the features this device keeps", "except": plan.except, "keep": plan.keep});
    std::fs::create_dir_all(&tools.logs).and_then(|_| std::fs::write(&path, serde_json::to_string_pretty(&body).unwrap_or_default())).or_else(|e| err(500, format!("Couldn't write {}: {e}", path.display())))?;
    Ok(path)
}

/// What an iOS boot still owes after `simctl boot`: a live slim with this profile.
pub(crate) struct IosAfter {
    profile: PathBuf,
    features: Vec<String>,
    /// Was booted before and live-slim then: the features to turn back on first.
    enable: Vec<String>,
}

/// Before an iOS simulator boots: slims it with simslim (`on --preserve-boot-state` when shut
/// down, `on` when booted), or turns slim mode back off with `simslim off`. Some when the runtime
/// keeps no overrides, so the slim happens live after the boot (`after_ios_boot`).
pub(crate) fn before_ios_boot(app: &App, tools: &Tools, d: &Row, udid: &str, booted: bool, opts: &BootOpts) -> Result<Option<IosAfter>> {
    let before = applied(d);
    if !opts.slim {
        if let Some(a) = before {
            // Overrides that persist come off with `off` (it reboots); a live slim ends with its boot.
            if !a.live || booted {
                crate::progress::stage(&format!("turning slim mode off on {}", d.st("name")));
                run(tools, &tool(tools, "simslim")?, &args(&["off", udid]), tools.boot_timeout).or_else(|e| err(409, format!("Couldn't turn slim mode off on {}: {e}", d.st("name"))))?;
            }
            save_applied(app, d, None)?;
        }
        return Ok(None);
    }
    check_problem(d, opts)?;
    let simslim = tool(tools, "simslim")?;
    let plan = ios_plan(&opts.features);
    let profile = write_profile(tools, d, &plan)?;
    let p = profile.display().to_string();
    let a = if booted { args(&["on", udid, "--profile", &p]) } else { args(&["on", udid, "--preserve-boot-state", "--profile", &p]) };
    crate::progress::stage(&format!("slimming {}", d.st("name")));
    match run(tools, &simslim, &a, tools.boot_timeout) {
        Ok(_) => {
            save_applied(app, d, Some(&Applied { features: opts.features.clone(), live: false }))?;
            Ok(None)
        }
        // A runtime before iOS 18.5 keeps no overrides: simslim points at --no-reboot.
        Err(e) if e.contains("--no-reboot") => {
            let enable = match before {
                Some(b) if b.live && booted => {
                    let was = ios_plan(&b.features);
                    let mut back: Vec<String> = plan.except.iter().filter(|c| !was.except.contains(c)).cloned().collect();
                    back.extend(plan.keep.iter().filter(|l| !was.keep.contains(l)).cloned());
                    back
                }
                _ => vec![],
            };
            Ok(Some(IosAfter { profile, features: opts.features.clone(), enable }))
        }
        Err(e) => refuse_slim(d, &e),
    }
}

/// After the boot, on a runtime that keeps no overrides: the live slim, every boot.
pub(crate) fn after_ios_boot(app: &App, tools: &Tools, d: &Row, udid: &str, after: IosAfter) -> Result<()> {
    let simslim = tool(tools, "simslim")?;
    if !after.enable.is_empty() {
        run(tools, &simslim, &args(&["enable", udid, &after.enable.join(",")]), tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
    }
    let p = after.profile.display().to_string();
    run(tools, &simslim, &args(&["on", udid, "--no-reboot", "--profile", &p]), tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
    save_applied(app, d, Some(&Applied { features: after.features, live: true }))
}

/// The golden snapshot avdslim boots from: `<avd home>/<avd>.avd/snapshots/avdslim_clean`.
fn golden(tools: &Tools, avd: &str) -> bool {
    device_doctor::avd_home(&tools.env).is_some_and(|h| h.join(format!("{avd}.avd/snapshots/avdslim_clean")).is_dir())
}

/// Boots an Android emulator slim (`avdslim start`, or `avdslim on` for a running one), with its
/// host features set and its golden snapshot re-baked when the kept set changed.
pub(crate) fn boot_android_slim(app: &App, tools: &Tools, d: &Row, opts: &BootOpts, avd: &str, adb: &Path) -> Result<Value> {
    check_problem(d, opts)?;
    let avdslim = tool(tools, "avdslim")?;
    let name = d.st("name");
    let env = &tools.env;
    let plan = android_plan(&opts.features);
    let before = applied(d);
    let changed = before.as_ref().is_none_or(|b| b.features != opts.features);
    let host_changed = before.as_ref().is_none_or(|b| android_plan(&b.features).host != plan.host);
    // A package kept now that the last slim disabled stays disabled until it's restored.
    let newly_kept = before.as_ref().is_some_and(|b| opts.features.iter().any(|f| !b.features.contains(f)));
    let snapshot = golden(tools, avd);
    let mut serial = devadapter::serial_of(env, adb, avd);
    if serial.is_some() && (host_changed || (changed && snapshot)) {
        // Host features and the snapshot need a cold boot.
        crate::progress::stage(&format!("stopping {name} to change what it keeps"));
        devadapter::stop_android(tools, d)?;
        serial = None;
    }
    if host_changed {
        for h in HOST_FEATURES {
            let verb = if plan.host.iter().any(|x| x == h) { "enable" } else { "disable" };
            run(tools, &avdslim, &args(&[verb, h, avd]), env.timeout).or_else(|e| refuse_slim(d, &e))?;
        }
    }
    let slim_args = plan.args();
    if changed && snapshot {
        crate::progress::stage(&format!("re-baking {name}'s snapshot"));
        let mut a = args(&["bake", avd]);
        a.extend(slim_args.iter().cloned());
        run(tools, &avdslim, &a, tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
    }
    let serial = match serial {
        Some(s) => {
            if newly_kept {
                run(tools, &avdslim, &args(&["off", &s]), tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
            }
            let mut a = args(&["on", &s]);
            a.extend(slim_args.iter().cloned());
            run(tools, &avdslim, &a, tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
            s
        }
        None => {
            crate::progress::stage(&format!("booting {name} slim"));
            let mut a = args(&["start", avd]);
            a.extend(slim_args.iter().cloned());
            run(tools, &avdslim, &a, tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
            let Some(s) = devadapter::serial_of(env, adb, avd) else {
                return refuse_slim(d, &format!("avdslim started {avd}, but adb doesn't list it"));
            };
            devadapter::wait_boot_completed(tools, adb, &s, None)?;
            if newly_kept && !snapshot {
                run(tools, &avdslim, &args(&["off", &s]), tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
                let mut a = args(&["on", &s]);
                a.extend(slim_args.iter().cloned());
                run(tools, &avdslim, &a, tools.boot_timeout).or_else(|e| refuse_slim(d, &e))?;
            }
            s
        }
    };
    save_applied(app, d, Some(&Applied { features: opts.features.clone(), live: false }))?;
    Ok(json!({"serial": serial, "avd": avd, "slim": true}))
}

/// Before a plain boot of an emulator the board slimmed: its audio and cameras back on. True when
/// it was slimmed, so `after_android_unslim` restores the guest.
pub(crate) fn before_android_unslim(tools: &Tools, d: &Row, avd: &str) -> Result<bool> {
    let Some(a) = applied(d) else { return Ok(false) };
    let avdslim = tool(tools, "avdslim")?;
    let host = android_plan(&a.features).host;
    for h in ["audio", "camera"] {
        if !host.iter().any(|x| x == h) {
            run(tools, &avdslim, &args(&["enable", h, avd]), tools.env.timeout).or_else(|e| err(409, format!("Couldn't turn slim mode off on {}: {e}", d.st("name"))))?;
        }
    }
    Ok(true)
}

/// After that plain boot: `avdslim off` puts back what slim mode turned off.
pub(crate) fn after_android_unslim(app: &App, tools: &Tools, d: &Row, serial: &str) -> Result<()> {
    let avdslim = tool(tools, "avdslim")?;
    crate::progress::stage(&format!("turning slim mode off on {}", d.st("name")));
    run(tools, &avdslim, &args(&["off", serial]), tools.boot_timeout).or_else(|e| err(409, format!("Couldn't turn slim mode off on {}: {e}", d.st("name"))))?;
    save_applied(app, d, None)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(v: &[&str]) -> Vec<String> {
        v.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn board_names_map_to_each_tool() {
        let ios = ios_plan(&s(&["push", "icloud", "photos", "bluetooth", "ios:web", "ios:com.apple.healthd"]));
        assert_eq!(ios.except, s(&["icloud", "photos", "web"]));
        assert_eq!(ios.keep, s(&["com.apple.apsd", "com.apple.healthd"]), "bluetooth means nothing on iOS");
        let a = android_plan(&s(&["push", "android-auto", "bluetooth", "location", "camera", "audio", "boot-animation", "android:com.google.android.tts"]));
        assert_eq!(
            a.keep,
            s(&["com.google.android.projection.gearhead", "com.android.camera2", "com.android.cameraextensions", "com.android.DeviceAsWebcam", "com.google.android.tts"])
        );
        assert_eq!(a.skip, s(&["bluetooth", "location"]));
        assert_eq!(a.host, s(&["camera", "audio", "bootanim"]));
        assert_eq!(a.args()[0], "--keep=com.google.android.projection.gearhead");
        assert_eq!(a.args().last().unwrap(), "--skip=bluetooth,location");
    }

    #[test]
    fn unknown_names_are_refused_with_the_list() {
        let e = clean_name("telepathy", None).unwrap_err();
        assert!(e.contains("“telepathy” isn't a feature") && e.contains("android-auto") && e.contains("ios:<simslim category"), "{e}");
        assert_eq!(clean_name(" Android-Auto ", None).unwrap(), "android-auto");
        assert_eq!(clean_name("IOS:Photos", None).unwrap(), "ios:photos");
        assert_eq!(clean_name("ios:com.apple.Maps.mapssyncd", None).unwrap(), "ios:com.apple.Maps.mapssyncd", "labels keep their capitals");
        assert!(clean_name("ios:nope", None).unwrap_err().contains("Categories: apps"));
        assert!(clean_name("android:nodot", None).is_err());
        let e = check_for(&s(&["bluetooth"]), Kind::Ios).unwrap_err().message;
        assert!(e.contains("means nothing on an iOS simulator") && e.contains("icloud") && !e.contains("android-auto"), "{e}");
        assert_eq!(check_for(&s(&["push", "push", "location"]), Kind::Android).unwrap(), s(&["push", "location"]));
        assert!(check_for(&s(&["ios:photos"]), Kind::Android).is_err());
    }

    #[test]
    fn a_repo_says_slim_and_keep_for_both_kinds_or_each() {
        let r = parse_repo("[devices]\nslim = true\nkeep = [\"android-auto\"]\n");
        assert_eq!((r.ios.slim, r.android.slim), (Some(true), Some(true)));
        assert_eq!(r.android.keep, Some(s(&["android-auto"])));
        let r = parse_repo("[devices]\nslim = { android = false }\nkeep = { ios = [\"push\"] }\n");
        assert_eq!((r.ios.slim, r.android.slim), (None, Some(false)));
        assert_eq!((r.ios.keep, r.android.keep), (Some(s(&["push"])), None));
        assert_eq!(parse_repo("[[areas]]\nname = \"a\"\n"), RepoSlim::default(), "no [devices]: says nothing");
        assert!(parse_repo("[devices]\nslim = \"yes\"\n").problem.unwrap().contains("slim should be"));
    }

    #[test]
    fn config_keep_is_one_list_or_per_kind() {
        let c: SlimConfig = toml::from_str("ios = true\nkeep = [\"push\"]").unwrap();
        assert!(c.ios && !c.android);
        assert_eq!((c.keep.of(Kind::Ios), c.keep.of(Kind::Android)), (s(&["push"]), s(&["push"])));
        let c: SlimConfig = toml::from_str("[keep]\nandroid = [\"android-auto\"]").unwrap();
        assert_eq!((c.keep.of(Kind::Ios), c.keep.of(Kind::Android)), (vec![], s(&["android-auto"])));
    }
}

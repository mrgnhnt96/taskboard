//! Which pool devices are booted, and the opt-in cap on how many may be (#1302).
//!
//! Booted state: the runner asks `xcrun simctl list devices booted` and `adb devices` (no more often
//! than `[devices] probe_secs`) and keeps each simulator's and emulator's answer on its row
//! (`booted`: 1 booted, 0 shut down, NULL unknown, with `booted_at` when it last changed). A
//! simulator is found by its UDID (or its name), an emulator by its `emulator-<port>` serial (or its
//! AVD name). Phones and other devices stay unknown.
//!
//! The cap: `[devices] max_booted = { "ios simulator" = 2, "android emulator" = 1 }` in config.toml,
//! or `tb devices --max-booted ios=2` on the board (over config.toml; `off` clears it). Each key is a
//! device kind (any of its words: ios, simulator, "ios simulator") or a tag. Off by default: with no
//! cap nothing waits and nothing is lent differently. With one, a device that isn't booted is lent
//! only while booting it keeps every cap it falls under, so a task that would pass one waits in the
//! device queue ("Waits for a device …"). A device counts against a cap while it's booted, or while
//! it's lent to an active task and about to boot (lent in the last `BOOTING_SECS`, not seen booted or
//! stopped since). A lent device that's shut down (stopped while parked) is still lent, but doesn't
//! count; one whose state the board can't read counts while it's lent.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::Instant;

use serde_json::{json, Value};

use crate::app::App;
use crate::devices::{kind_label, ACTIVE_SQL};
use crate::util::*;
use crate::p;

/// The board setting `tb devices --max-booted` keeps (over config.toml's `[devices] max_booted`).
const KEY: &str = "device_max_booted";
/// How long a lent device that isn't booted yet counts as booting: its task was just lent it to boot it.
pub const BOOTING_SECS: f64 = 600.0;
const MAX: i64 = 50;

/// The caps in force: key (as given, lowercased) → most booted at once. Empty: no cap.
pub fn caps(app: &App) -> BTreeMap<String, i64> {
    let saved = crate::reqcache::setting(app, KEY).ok().flatten();
    let from: BTreeMap<String, i64> = match saved {
        Some(s) => jloads_obj(Some(&s)).into_iter().filter_map(|(k, v)| Some((k, v.as_i64()?))).collect(),
        None => app.cfg.devices.max_booted.clone(),
    };
    from.into_iter().map(|(k, v)| (k.trim().to_lowercase(), v)).filter(|(k, v)| !k.is_empty() && *v > 0).collect()
}

/// "ios=2, android=1" (or `{"ios": 2}`) → the keys and their caps; `off` (or 0) for a key drops it.
fn parse(v: &Value) -> Result<Vec<(String, Option<i64>)>> {
    let pairs: Vec<(String, Value)> = match v {
        Value::Object(o) => o.iter().map(|(k, v)| (k.clone(), v.clone())).collect(),
        Value::String(s) => s
            .split(',')
            .map(str::trim)
            .filter(|w| !w.is_empty())
            .map(|w| match w.rsplit_once('=') {
                Some((k, n)) => Ok((k.to_string(), json!(n.trim()))),
                None => err(400, format!("“{w}” isn't a cap. Give a kind or tag and a number, like ios=2 or \"android emulator\"=1, or off.")),
            })
            .collect::<Result<_>>()?,
        _ => return err(400, "Give caps like ios=2,android=1, or off."),
    };
    let mut out = vec![];
    for (k, n) in pairs {
        let key = k.trim().trim_matches('"').trim().to_lowercase();
        let ok = !key.is_empty() && key.len() <= 64 && key.chars().all(|c| c.is_ascii_alphanumeric() || " ._-".contains(c));
        if !ok {
            return err(400, format!("“{key}” can't be a cap key. Name a device kind (ios, android) or a tag."));
        }
        let off = n.as_str().is_some_and(|s| s.trim().eq_ignore_ascii_case("off"));
        let num = n.as_i64().or_else(|| n.as_str().and_then(|s| s.trim().parse().ok()));
        match (off, num) {
            (true, _) | (_, Some(0)) => out.push((key, None)),
            (_, Some(x)) if (1..=MAX).contains(&x) => out.push((key, Some(x))),
            _ => return err(400, format!("The cap for {key} must be 1 to {MAX}, or off.")),
        }
    }
    Ok(out)
}

/// `POST /devices/max-booted` (`tb devices --max-booted`): `{"max_booted": "ios=2"}` changes those
/// keys and keeps the rest; `"off"` clears every cap (config.toml's too); `"config"` goes back to
/// config.toml's.
pub fn set(app: &App, body: &Value) -> Result<Value> {
    let v = body.get("max_booted").cloned().unwrap_or(Value::Null);
    let word = v.as_str().map(|s| s.trim().to_lowercase());
    let saved: Option<BTreeMap<String, i64>> = match word.as_deref() {
        Some("off") | Some("none") => Some(BTreeMap::new()),
        Some("config") => None,
        _ => {
            let mut now = caps(app);
            for (k, n) in parse(&v)? {
                match n {
                    Some(n) => now.insert(k, n),
                    None => now.remove(&k),
                };
            }
            Some(now)
        }
    };
    crate::reqcache::forget_setting(KEY);
    app.db.set_setting(KEY, saved.map(|m| jdumps(&json!(m))).as_deref())?;
    crate::devices::overview(app)
}

/// Whether a cap key covers a device: the key is its kind (in any of the kind's words) or one of its tags.
pub fn covers(key: &str, d: &Row, tags: &[String]) -> bool {
    let kind = d.s("kind").map(str::trim).filter(|k| !k.is_empty());
    kind.is_some_and(|k| kind_label(k).to_lowercase() == kind_label(key).to_lowercase()) || tags.iter().any(|t| t == key)
}

/// Booted state for the cap: which devices count against it now, and how much room each cap has.
/// Empty (no cap): every device may be lent.
#[derive(Debug, Default, Clone)]
pub struct Room {
    /// key, cap, how many count against it now.
    caps: Vec<(String, i64, i64)>,
    /// Device name → the cap keys that cover it.
    keys: HashMap<String, Vec<usize>>,
    /// Devices that count against their caps now (booted, booting, or lent with no known state).
    counting: HashSet<String>,
    /// Devices exempt from the cap for this fill: the task has them already.
    exempt: HashSet<String>,
}

impl Room {
    pub fn is_empty(&self) -> bool {
        self.caps.is_empty()
    }

    /// Whether the device counts against its caps now (lending it boots nothing new).
    pub fn counts(&self, name: &str) -> bool {
        self.counting.contains(name)
    }

    /// The cap lending this device would pass, as (key, cap, counted), or None when it may be lent.
    pub fn blocks(&self, name: &str) -> Option<(String, i64, i64)> {
        if self.counting.contains(name) || self.exempt.contains(name) {
            return None;
        }
        self.keys.get(name)?.iter().map(|i| &self.caps[*i]).find(|(_, cap, n)| n >= cap).cloned()
    }

    /// Lends the device in this fill: it counts from now on.
    pub fn take(&mut self, name: &str) {
        if self.counting.contains(name) || self.exempt.contains(name) {
            return;
        }
        for i in self.keys.get(name).cloned().unwrap_or_default() {
            self.caps[i].2 += 1;
        }
        self.counting.insert(name.to_string());
    }

    /// Leaves the cap off these devices (a running task's own, which it holds already).
    pub fn exempting(mut self, names: &[String]) -> Room {
        self.exempt.extend(names.iter().cloned());
        self
    }
}

/// Device name → when its open loan to an active task began.
fn active_loans(app: &App) -> Result<HashMap<String, String>> {
    let mut out = HashMap::new();
    for r in app.db.q(
        &format!("SELECT l.device, l.at FROM device_loans l JOIN tasks t ON t.id = l.task_id WHERE l.released_at IS NULL AND {ACTIVE_SQL}"),
        p![],
    )? {
        out.insert(r.st("device"), r.st("at"));
    }
    Ok(out)
}

/// Whether a device counts against the caps: booted; or lent to an active task and either booting
/// (lent in the last `BOOTING_SECS`, shut down since before the loan) or of a state the board can't read.
fn counting(d: &Row, loan_at: Option<&str>) -> bool {
    match (d.i("booted"), loan_at) {
        (Some(1), _) => true,
        (_, None) => false,
        (None, Some(_)) => true,
        (Some(_), Some(at)) => {
            let changed_before = d.s("booted_at").is_none_or(|c| c <= at);
            changed_before && age_secs(Some(at)).is_some_and(|a| a < BOOTING_SECS)
        }
    }
}

/// The caps and what counts against them now. Empty when no cap is set.
pub fn room(app: &App) -> Result<Room> {
    let caps = caps(app);
    if caps.is_empty() {
        return Ok(Room::default());
    }
    let loans = active_loans(app)?;
    let mut r = Room { caps: caps.into_iter().map(|(k, n)| (k, n, 0)).collect(), ..Default::default() };
    for d in app.db.q("SELECT * FROM devices", p![])? {
        let name = d.st("name");
        let tags = crate::devices::tags_of(&d);
        let keys: Vec<usize> = r.caps.iter().enumerate().filter(|(_, (k, _, _))| covers(k, &d, &tags)).map(|(i, _)| i).collect();
        if keys.is_empty() {
            continue;
        }
        if counting(&d, loans.get(&name).map(String::as_str)) {
            for i in &keys {
                r.caps[*i].2 += 1;
            }
            r.counting.insert(name.clone());
        }
        r.keys.insert(name, keys);
    }
    Ok(r)
}

/// Why booting this device now would pass a cap ("2 iOS simulators are booted, and [devices]
/// max_booted allows 2"), or None when it may boot. For the board's own boots and a parked task's resume: a device
/// the task holds counts as booting only once it's booted.
pub fn boot_blocker(app: &App, name: &str) -> Result<Option<String>> {
    let r = room(app)?;
    let booted = app.db.val("SELECT booted FROM devices WHERE name = ?", p![name])?.as_i64() == Some(1);
    if booted {
        return Ok(None);
    }
    let mut r = r;
    // Its own loan counts it as booting; booting it is what's asked, so it doesn't count twice.
    if r.counting.remove(name) {
        for i in r.keys.get(name).cloned().unwrap_or_default() {
            r.caps[i].2 -= 1;
        }
    }
    Ok(r.blocks(name).map(|cap| cap_text(&cap)))
}

/// "2 iOS simulators are booted, and [devices] max_booted allows 2".
pub fn cap_text((key, cap, n): &(String, i64, i64)) -> String {
    // A kind the board names in words ("iOS simulator"), else a tag ("bench device").
    let what = match kind_label(key) {
        k if k != *key => k,
        _ => format!("{key} device"),
    };
    let what = if *n == 1 { what } else { format!("{what}s") };
    format!("{n} {what} {} booted, and [devices] max_booted allows {cap}", if *n == 1 { "is" } else { "are" })
}

/// `GET /devices`'s caps: each key, its cap and how many count against it now.
pub fn caps_json(app: &App) -> Result<Value> {
    Ok(json!(room(app)?.caps.iter().map(|(k, cap, n)| json!({"key": k, "max": cap, "booted": n})).collect::<Vec<_>>()))
}

/// "booted", "shut down", or null when the board can't tell.
pub fn state_word(d: &Row) -> Value {
    match d.i("booted") {
        Some(1) => json!("booted"),
        Some(0) => json!("shut down"),
        _ => Value::Null,
    }
}

// --- The probe ---

/// What the probe saw: booted simulators (UDIDs and names) and running emulators (serials and AVD
/// names), each None when its tool couldn't be asked.
#[derive(Debug, Default)]
pub struct Seen {
    pub ios: Option<HashSet<String>>,
    pub android: Option<HashSet<String>>,
}

/// A device's booted state in what the probe saw: None for a kind it doesn't read, or a tool it
/// couldn't ask.
fn state_in(seen: &Seen, d: &Row) -> Option<bool> {
    let target = d.s("target").map(str::trim).filter(|t| !t.is_empty())?.to_lowercase();
    let list = match crate::devfocus::builtin_kind(&d.st("kind"))? {
        crate::devfocus::Builtin::Ios => seen.ios.as_ref()?,
        crate::devfocus::Builtin::Android => seen.android.as_ref()?,
    };
    Some(list.contains(&target))
}

/// Writes what the probe saw on each simulator's and emulator's row. The devices whose state changed.
pub fn note(app: &App, seen: &Seen) -> Result<Vec<String>> {
    let mut changed = vec![];
    let now = now_iso();
    for d in app.db.q("SELECT * FROM devices", p![])? {
        let Some(up) = state_in(seen, &d) else { continue };
        let up = up as i64;
        if d.i("booted") != Some(up) {
            app.db.x("UPDATE devices SET booted = ?, booted_at = ? WHERE id = ?", p![up, now, d.id()])?;
            changed.push(d.st("name"));
        }
    }
    Ok(changed)
}

/// Booted simulators, lowercased UDIDs and names, from `xcrun simctl list devices booted --json`.
pub fn booted_sims(json: &str) -> HashSet<String> {
    let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
    let mut out = HashSet::new();
    for d in v["devices"].as_object().into_iter().flat_map(|o| o.values()).filter_map(|l| l.as_array()).flatten() {
        if d["state"].as_str().is_some_and(|s| s != "Booted") {
            continue;
        }
        out.extend(["udid", "name"].iter().filter_map(|k| d[*k].as_str()).map(|s| s.to_lowercase()));
    }
    out
}

/// Running emulators' serials from `adb devices` (offline ones too: still booting, still holding memory).
pub fn running_emulators(out: &str) -> Vec<String> {
    out.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let serial = w.next()?;
            let state = w.next()?;
            (serial.starts_with("emulator-") && matches!(state, "device" | "offline" | "unauthorized")).then(|| serial.to_string())
        })
        .collect()
}

fn adb() -> Option<PathBuf> {
    let mut homes: Vec<PathBuf> = ["ANDROID_HOME", "ANDROID_SDK_ROOT"].iter().filter_map(|k| std::env::var_os(k)).map(PathBuf::from).collect();
    homes.push(expand_home("~/").join(crate::device_doctor::SDK_IN_HOME));
    homes.into_iter().find_map(|h| crate::device_doctor::file(h.join("platform-tools/adb"))).or_else(|| crate::proc::which("adb"))
}

fn run(prog: &Path, args: &[&str]) -> Option<String> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    match crate::proc::run(prog, &args, None, 10.0) {
        Ok(o) if o.code == Some(0) => Some(o.stdout),
        _ => None,
    }
}

/// Asks simctl and adb what's running, for the kinds the pool has.
fn look(ios: bool, android: bool, avd_names: bool) -> Seen {
    let mut seen = Seen::default();
    if ios {
        seen.ios = run(Path::new("/usr/bin/xcrun"), &["simctl", "list", "devices", "booted", "--json"]).map(|j| booted_sims(&j));
    }
    if android {
        seen.android = adb().and_then(|adb| {
            let serials = running_emulators(&run(&adb, &["devices"])?);
            let mut out: HashSet<String> = serials.iter().map(|s| s.to_lowercase()).collect();
            // A target that's an AVD name: ask each running emulator its name.
            if avd_names {
                for s in &serials {
                    if let Some(name) = run(&adb, &["-s", s, "emu", "avd", "name"]).and_then(|o| o.lines().next().map(|l| l.trim().to_lowercase())) {
                        out.insert(name);
                    }
                }
            }
            Some(out)
        });
    }
    seen
}

/// Reads which simulators and emulators are booted, no more often than `[devices] probe_secs` (0: never).
/// Outside a transaction: it runs simctl and adb.
pub fn probe(app: &App) -> Result<()> {
    static LAST: Mutex<Option<Instant>> = Mutex::new(None);
    let every = app.cfg.devices.probe_secs;
    if every <= 0.0 {
        return Ok(());
    }
    {
        let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
        if last.is_some_and(|l| l.elapsed().as_secs_f64() < every) {
            return Ok(());
        }
        *last = Some(Instant::now());
    }
    let (mut ios, mut android, mut avd_names) = (false, false, false);
    for d in app.db.q("SELECT kind, target FROM devices WHERE COALESCE(TRIM(target), '') != ''", p![])? {
        match crate::devfocus::builtin_kind(&d.st("kind")) {
            Some(crate::devfocus::Builtin::Ios) => ios = app.cfg.devices.apple,
            Some(crate::devfocus::Builtin::Android) => {
                android = true;
                avd_names |= !d.st("target").trim().starts_with("emulator-");
            }
            None => {}
        }
    }
    if !ios && !android {
        return Ok(());
    }
    let seen = look(ios, android, avd_names);
    let changed = app.db.tx(|| note(app, &seen))?;
    if !changed.is_empty() {
        app.info(format!("devices: booted state changed for {}", changed.join(", ")));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simctl_and_adb_output_read() {
        let j = r#"{"devices": {"com.apple.CoreSimulator.SimRuntime.iOS-17-5": [
            {"udid": "A1B2", "name": "iPhone 15", "state": "Booted"}, {"udid": "C3", "name": "iPad", "state": "Shutdown"}]}}"#;
        let s = booted_sims(j);
        assert!(s.contains("a1b2") && s.contains("iphone 15") && !s.contains("c3"));
        let a = "List of devices attached\nemulator-5554\tdevice\nemulator-5556\toffline\nR58M\tdevice\n\n";
        assert_eq!(running_emulators(a), vec!["emulator-5554", "emulator-5556"]);
    }

    #[test]
    fn caps_parse_and_name_kinds() {
        assert_eq!(parse(&json!("ios=2, android emulator=1")).unwrap(), vec![("ios".into(), Some(2)), ("android emulator".into(), Some(1))]);
        assert_eq!(parse(&json!("ios=off")).unwrap(), vec![("ios".into(), None)]);
        assert_eq!(parse(&json!({"Phone": 3})).unwrap(), vec![("phone".into(), Some(3))]);
        assert!(parse(&json!("ios")).is_err());
        assert!(parse(&json!("ios=99")).is_err());
        assert_eq!(cap_text(&("ios".into(), 2, 2)), "2 iOS simulators are booted, and [devices] max_booted allows 2");
        assert_eq!(cap_text(&("bench".into(), 1, 1)), "1 bench device is booted, and [devices] max_booted allows 1");
    }

    #[test]
    fn a_key_covers_a_kind_in_any_of_its_words_or_a_tag() {
        let mut d = Row::new();
        d.insert("kind".into(), json!("ios_sim"));
        assert!(covers("ios simulator", &d, &[]));
        assert!(covers("ios", &d, &[]));
        assert!(!covers("android", &d, &[]));
        assert!(covers("fast", &d, &["fast".into()]));
        let none = Row::new();
        assert!(!covers("device", &none, &[]), "no kind isn't the kind Device");
    }
}

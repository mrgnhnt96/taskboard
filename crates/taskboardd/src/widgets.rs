//! The owner's own widgets for the Today page. Each is a shell command the board runs on its own
//! interval; the command prints a number, a series or a list, and the board keeps every result so the
//! page can draw the last 30 days.
//!
//! Widgets live in `widgets.toml` beside the board's data (`~/.config/taskboard/widgets.toml`), one
//! `[[widget]]` table each: `id`, `title`, `every` (`15m`, `1h`, `30s`…, at least a minute), `run`,
//! `show` (`count`, `line:30d`, `bars`, `list`), an optional `goal = { value, direction }` (direction
//! `under` or `over`) and `timeout`. `tb widget add` and `remove` rewrite the file; the owner may edit
//! it by hand too, and the next tick reads it again.
//!
//! What the command prints, as JSON: `{"value": n}`, a bare number, `{"series": [{label, value}]}`
//! (its value is the series' sum unless it gives `value` as well), or a list `[{title, url, sub}]`
//! whose length is the value. A command that exits non-zero, runs past its timeout or prints anything
//! else records an error. Every run is a row of `widget_samples`; a widget shows its last good result
//! next to its latest error. Lists and series are kept on the latest good run and on each day's last
//! good run, not on every run, so a widget that runs each minute doesn't fill the database.
//!
//! The runner thread runs due widgets while the board's runner is on; a scratch board with the
//! runner off leaves them until widgets.toml says `run_when_runner_off = true`. History goes with the
//! History settings' day summaries (`days::cleanup`), keeping each widget's last good run.

use std::collections::{BTreeMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::app::App;
use crate::days;
use crate::p;
use crate::util::*;

pub const SCHEMA: &str = r#"
CREATE TABLE IF NOT EXISTS widget_samples(
  id INTEGER PRIMARY KEY, widget TEXT NOT NULL, at TEXT NOT NULL, value REAL, payload TEXT, error TEXT);
CREATE INDEX IF NOT EXISTS widget_samples_widget_at ON widget_samples(widget, at);
"#;

pub const FILE_NAME: &str = "widgets.toml";
pub const SHOWS: &[&str] = &["count", "line", "bars", "list"];
pub const DIRECTIONS: &[&str] = &["under", "over"];
const MIN_EVERY_SECS: f64 = 60.0;
const MAX_EVERY_SECS: f64 = 7.0 * 86400.0;
const DEFAULT_TIMEOUT_SECS: f64 = 60.0;
const MAX_TIMEOUT_SECS: f64 = 600.0;
const DEFAULT_WINDOW_DAYS: i64 = 30;
const MAX_WINDOW_DAYS: i64 = 400;
/// How often the runner looks for a widget that's due.
const TICK_SECS: f64 = 15.0;
/// Output past this is an error, not a result.
const MAX_OUTPUT: usize = 256 * 1024;
/// A list keeps this many items; its value still counts them all.
const MAX_ITEMS: usize = 200;
const MAX_SERIES: usize = 400;
/// Runs listed per widget for a range, newest kept.
const SAMPLES_SHOWN: usize = 1000;
const MAX_ID: usize = 40;
const MAX_TITLE: usize = 80;
const MAX_ERROR: usize = 300;

/// widgets.toml.
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct File {
    /// Run widgets on a board whose runner is off (a scratch board).
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub run_when_runner_off: bool,
    #[serde(default, rename = "widget", skip_serializing_if = "Vec::is_empty")]
    pub widgets: Vec<Def>,
}

/// One `[[widget]]`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Def {
    pub id: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub title: String,
    pub every: String,
    pub run: String,
    #[serde(default = "default_show")]
    pub show: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub timeout: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub goal: Option<Goal>,
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq)]
#[serde(deny_unknown_fields)]
pub struct Goal {
    pub value: f64,
    pub direction: String,
}

fn default_show() -> String {
    "count".into()
}

/// A definition checked: what the runner and the page use.
#[derive(Debug, Clone, PartialEq)]
pub struct Widget {
    pub def: Def,
    pub every_secs: f64,
    pub timeout_secs: f64,
    /// `count`, `line`, `bars` or `list`.
    pub show: String,
    /// Days the page draws: `line:14d` is 14; 30 unless said.
    pub window_days: i64,
}

/// Seconds in `15m`, `1h`, `90s`, `1d`, `1h30m`; a bare number is minutes.
pub fn parse_every(text: &str) -> Option<f64> {
    let t = text.trim().to_lowercase();
    if t.is_empty() {
        return None;
    }
    if let Ok(n) = t.parse::<f64>() {
        return (n > 0.0).then_some(n * 60.0);
    }
    let mut total = 0.0;
    let mut num = String::new();
    for c in t.chars() {
        if c.is_ascii_digit() || c == '.' {
            num.push(c);
            continue;
        }
        if c.is_whitespace() {
            continue;
        }
        let n: f64 = num.parse().ok()?;
        num.clear();
        total += n * match c {
            's' => 1.0,
            'm' => 60.0,
            'h' => 3600.0,
            'd' => 86400.0,
            _ => return None,
        };
    }
    if !num.is_empty() {
        return None;
    }
    (total > 0.0).then_some(total)
}

/// `every` as the owner would say it: `15m`, `1h`, `1h 30m`.
pub fn say_every(secs: f64) -> String {
    let s = secs.round() as i64;
    let (d, h, m, r) = (s / 86400, s % 86400 / 3600, s % 3600 / 60, s % 60);
    let parts: Vec<String> = [(d, "d"), (h, "h"), (m, "m"), (r, "s")].iter().filter(|(n, _)| *n > 0).map(|(n, u)| format!("{n}{u}")).collect();
    parts.join(" ")
}

/// `(show, window_days)` from `count`, `list`, `line`, `line:30d`, `bars:14d`.
pub fn parse_show(text: &str) -> std::result::Result<(String, i64), String> {
    let t = text.trim().to_lowercase();
    let (kind, window) = match t.split_once(':') {
        Some((k, w)) => (k.trim().to_string(), Some(w.trim().to_string())),
        None => (t.clone(), None),
    };
    if !SHOWS.contains(&kind.as_str()) {
        return Err(format!("show is one of count, line:30d, bars or list, not \"{text}\"."));
    }
    let days = match window {
        None => DEFAULT_WINDOW_DAYS,
        Some(w) => {
            let n = w.strip_suffix('d').unwrap_or(&w).trim().parse::<i64>().ok().filter(|n| (1..=MAX_WINDOW_DAYS).contains(n));
            n.ok_or_else(|| format!("show's window is a number of days up to {MAX_WINDOW_DAYS}, like line:30d, not \"{text}\"."))?
        }
    };
    Ok((kind, days))
}

/// A goal from `under:5`, `over:10` (or `<5`, `>10`).
pub fn parse_goal(text: &str) -> std::result::Result<Goal, String> {
    let t = text.trim();
    let (direction, n) = if let Some(n) = t.strip_prefix('<') {
        ("under", n)
    } else if let Some(n) = t.strip_prefix('>') {
        ("over", n)
    } else {
        match t.split_once(':') {
            Some((d, n)) => (d.trim(), n),
            None => return Err(format!("A goal is a direction and a number, like under:5 or over:10, not \"{t}\".")),
        }
    };
    let value = n.trim().parse::<f64>().ok().filter(|v| v.is_finite()).ok_or_else(|| format!("A goal's number isn't \"{}\".", n.trim()))?;
    check_goal(&Goal { value, direction: direction.to_lowercase() })
}

fn check_goal(g: &Goal) -> std::result::Result<Goal, String> {
    if !DIRECTIONS.contains(&g.direction.as_str()) {
        return Err(format!("A goal's direction is under or over, not \"{}\".", g.direction));
    }
    if !g.value.is_finite() {
        return Err("A goal's value is a number.".into());
    }
    Ok(g.clone())
}

/// Whether `value` meets the goal: at or under it for `under`, at or over it for `over`.
pub fn meets(goal: &Goal, value: f64) -> bool {
    if goal.direction == "over" {
        value >= goal.value
    } else {
        value <= goal.value
    }
}

/// A definition checked, or why it can't run.
pub fn check(def: &Def) -> std::result::Result<Widget, String> {
    let id = def.id.trim();
    if id.is_empty() {
        return Err("A widget needs an id.".into());
    }
    if id.len() > MAX_ID || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_') {
        return Err(format!("A widget's id is up to {MAX_ID} letters, digits, - and _, not \"{id}\"."));
    }
    if def.run.trim().is_empty() {
        return Err(format!("Widget {id} has no command to run."));
    }
    if def.title.chars().count() > MAX_TITLE {
        return Err(format!("Widget {id}'s title is over {MAX_TITLE} characters."));
    }
    let every_secs = parse_every(&def.every).ok_or_else(|| format!("Widget {id}'s every is a length of time like 15m or 1h, not \"{}\".", def.every))?;
    if !(MIN_EVERY_SECS..=MAX_EVERY_SECS).contains(&every_secs) {
        return Err(format!("Widget {id} runs at most once a minute and at least once a week, not every {}.", def.every));
    }
    let timeout_secs = match &def.timeout {
        None => DEFAULT_TIMEOUT_SECS.min(every_secs),
        Some(t) => parse_every(t).filter(|s| *s <= MAX_TIMEOUT_SECS).ok_or_else(|| format!("Widget {id}'s timeout is up to 10m, like 30s, not \"{t}\"."))?,
    };
    let (show, window_days) = parse_show(&def.show).map_err(|e| format!("Widget {id}: {e}"))?;
    if let Some(g) = &def.goal {
        check_goal(g).map_err(|e| format!("Widget {id}: {e}"))?;
    }
    let mut def = def.clone();
    def.id = id.to_string();
    def.title = def.title.trim().to_string();
    Ok(Widget { def, every_secs, timeout_secs, show, window_days })
}

// ------------------------------------------------------------------ the file

pub fn path(app: &App) -> PathBuf {
    app.cfg.data.join(FILE_NAME)
}

/// Read-modify-write of widgets.toml, one at a time.
static FILE_LOCK: Lazy<Mutex<()>> = Lazy::new(Default::default);

/// widgets.toml, or an empty one when there's none yet.
pub fn load(app: &App) -> std::result::Result<File, String> {
    let p = path(app);
    let text = match std::fs::read_to_string(&p) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(File::default()),
        Err(e) => return Err(format!("{} can't be read: {e}", p.display())),
    };
    toml::from_str(&text).map_err(|e| format!("{} isn't valid: {}", p.display(), one_line(&e.to_string(), 300)))
}

fn save(app: &App, file: &File) -> Result<()> {
    let p = path(app);
    let text = toml::to_string(file).map_err(|e| ApiError::new(500, format!("The widgets couldn't be written: {e}")))?;
    let tmp = p.with_extension("toml.tmp");
    let write = || -> std::io::Result<()> {
        if let Some(dir) = p.parent() {
            std::fs::create_dir_all(dir)?;
        }
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, &p)
    };
    write().map_err(|e| ApiError::new(500, format!("{} couldn't be written: {e}", p.display())))
}

/// The file's widgets that check out, and why each other one doesn't.
fn widgets(file: &File) -> (Vec<Widget>, Vec<(String, String)>) {
    let mut ok = vec![];
    let mut bad = vec![];
    let mut seen = HashSet::new();
    for d in &file.widgets {
        match check(d) {
            Ok(w) if !seen.insert(w.def.id.clone()) => bad.push((w.def.id.clone(), format!("Widget {} is defined twice; the first one runs.", w.def.id))),
            Ok(w) => ok.push(w),
            Err(e) => bad.push((d.id.clone(), e)),
        }
    }
    (ok, bad)
}

fn find(app: &App, id: &str) -> Result<Widget> {
    let file = load(app).map_err(|e| ApiError::new(409, e))?;
    let (ok, bad) = widgets(&file);
    if let Some(w) = ok.into_iter().find(|w| w.def.id == id) {
        return Ok(w);
    }
    match bad.into_iter().find(|(b, _)| b == id) {
        Some((_, why)) => err(409, why),
        None => err(404, format!("There's no widget {id}. tb widget list shows them.")),
    }
}

/// Adds a widget to widgets.toml (or puts it in place of the one with its id, with `replace`).
pub fn add(app: &App, def: Def, replace: bool) -> Result<Widget> {
    let w = check(&def).map_err(|e| ApiError::new(400, e))?;
    let _g = FILE_LOCK.lock();
    let mut file = load(app).map_err(|e| ApiError::new(409, format!("{e}. Fix it by hand before adding widgets.")))?;
    match file.widgets.iter().position(|d| d.id.trim() == w.def.id) {
        Some(i) if replace => file.widgets[i] = w.def.clone(),
        Some(_) => return err(409, format!("There's already a widget {}. Add it with --replace to change it, or pick another id.", w.def.id)),
        None => file.widgets.push(w.def.clone()),
    }
    save(app, &file)?;
    app.info(format!("widgets: {} {}", if replace { "set" } else { "added" }, w.def.id));
    Ok(w)
}

/// Takes a widget out of widgets.toml and drops its history. How many runs went with it.
pub fn remove(app: &App, id: &str) -> Result<i64> {
    let _g = FILE_LOCK.lock();
    let mut file = load(app).map_err(|e| ApiError::new(409, format!("{e}. Fix it by hand before removing widgets.")))?;
    let before = file.widgets.len();
    file.widgets.retain(|d| d.id.trim() != id);
    if file.widgets.len() == before {
        return err(404, format!("There's no widget {id}. tb widget list shows them."));
    }
    save(app, &file)?;
    let n = app.db.changed("DELETE FROM widget_samples WHERE widget = ?", p![id])?;
    app.info(format!("widgets: removed {id} and its {n} runs"));
    Ok(n)
}

// ------------------------------------------------------------------ running one

/// What a run printed, read: its value and the series or list it came with.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    pub value: f64,
    /// `{"series": [...]}`, `{"items": [...]}`, or null for a plain value.
    pub payload: Value,
}

fn number(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

/// Reads a command's output: `{"value": n}`, a number, `{"series": [...]}` or a list.
pub fn read_output(stdout: &str) -> std::result::Result<Reading, String> {
    let text = stdout.trim();
    if text.is_empty() {
        return Err("it printed nothing; print JSON like {\"value\": 3}".into());
    }
    let v: Value = serde_json::from_str(text).map_err(|_| format!("it didn't print JSON: {}", one_line(text, 120)))?;
    match v {
        Value::Number(_) => number(&v).map(|value| Reading { value, payload: Value::Null }).ok_or_else(|| "its number isn't finite".into()),
        Value::Array(items) => {
            let value = items.len() as f64;
            let mut kept = vec![];
            for (i, it) in items.into_iter().take(MAX_ITEMS).enumerate() {
                kept.push(item(it).map_err(|e| format!("item {} of its list {e}", i + 1))?);
            }
            Ok(Reading { value, payload: json!({"items": kept}) })
        }
        Value::Object(o) => {
            if let Some(s) = o.get("series") {
                let Some(points) = s.as_array() else { return Err("its series isn't a list".into()) };
                let mut kept = vec![];
                let mut sum = 0.0;
                for (i, pt) in points.iter().take(MAX_SERIES).enumerate() {
                    let label = pt.get("label").map(|l| match l {
                        Value::String(s) => s.clone(),
                        other => other.to_string(),
                    });
                    let n = pt.get("value").and_then(number);
                    let (Some(label), Some(n)) = (label, n) else {
                        return Err(format!("point {} of its series needs a label and a numeric value", i + 1));
                    };
                    sum += n;
                    kept.push(json!({"label": clip(&label, 80), "value": n}));
                }
                let value = match o.get("value") {
                    None | Some(Value::Null) => sum,
                    Some(v) => number(v).ok_or("its value isn't a number")?,
                };
                return Ok(Reading { value, payload: json!({"series": kept}) });
            }
            match o.get("value") {
                Some(v) => number(v).map(|value| Reading { value, payload: Value::Null }).ok_or_else(|| "its value isn't a number".into()),
                None => Err("it printed an object without a value or series".into()),
            }
        }
        _ => Err(format!("it printed {}, not a value, series or list", one_line(text, 80))),
    }
}

fn item(it: Value) -> std::result::Result<Value, String> {
    let s = |o: &serde_json::Map<String, Value>, k: &str| o.get(k).and_then(|v| v.as_str()).map(|v| clip(v.trim(), 300)).filter(|v| !v.is_empty());
    match it {
        Value::String(t) => Ok(json!({"title": clip(t.trim(), 300)})),
        Value::Object(o) => {
            let title = s(&o, "title").ok_or("has no title")?;
            let mut out = json!({"title": title});
            for k in ["url", "sub"] {
                if let Some(v) = s(&o, k) {
                    out[k] = json!(v);
                }
            }
            Ok(out)
        }
        _ => Err("isn't an object with a title".into()),
    }
}

/// Runs the widget's command once, waiting for it.
pub fn execute(w: &Widget) -> std::result::Result<Reading, String> {
    let env = vec![("TASKBOARD_WIDGET".to_string(), w.def.id.clone())];
    let home = dirs::home_dir();
    let run = || crate::proc::run_with(std::path::Path::new("/bin/sh"), &["-c".to_string(), w.def.run.clone()], home.as_deref(), w.timeout_secs, &env, None);
    let out = match crate::progress::waiting(&format!("widget {}", w.def.id), crate::progress::WAITING_EVERY, run) {
        Ok(o) => o,
        Err(crate::proc::RunError::TimedOut) => return Err(format!("it ran past its {} timeout", say_every(w.timeout_secs))),
        Err(crate::proc::RunError::Spawn(e)) => return Err(format!("it couldn't start: {e}")),
    };
    if out.code != Some(0) {
        let said = one_line(if out.stderr.trim().is_empty() { &out.stdout } else { &out.stderr }, 200);
        let code = out.code.map(|c| format!("exited {c}")).unwrap_or_else(|| "was killed".into());
        return Err(if said.is_empty() { code } else { format!("{code}: {said}") });
    }
    if out.stdout.len() > MAX_OUTPUT {
        return Err(format!("it printed over {} KB", MAX_OUTPUT / 1024));
    }
    read_output(&out.stdout)
}

/// Keeps a run's result. A good one's list or series replaces the earlier ones of the same day, so
/// each day keeps its last.
pub fn record(app: &App, id: &str, result: &std::result::Result<Reading, String>) -> Result<i64> {
    let at = now_iso();
    app.db.tx(|| {
        let row = match result {
            Ok(r) => {
                let payload = if r.payload.is_null() { Value::Null } else { json!(jdumps(&r.payload)) };
                vec![("widget", json!(id)), ("at", json!(at)), ("value", json!(r.value)), ("payload", payload), ("error", Value::Null)]
            }
            Err(e) => vec![("widget", json!(id)), ("at", json!(at)), ("value", Value::Null), ("payload", Value::Null), ("error", json!(clip(e, MAX_ERROR)))],
        };
        let n = app.db.insert("widget_samples", row)?;
        if result.is_ok() {
            app.db.x(
                "UPDATE widget_samples SET payload = NULL WHERE widget = ? AND id < ? AND at >= ? AND payload IS NOT NULL",
                p![id, n, iso(days::start_of(days::today()))],
            )?;
        }
        Ok(n)
    })
}

/// Widgets running now, so the runner doesn't start one twice.
static RUNNING: Lazy<Mutex<HashSet<String>>> = Lazy::new(Default::default);

fn running(id: &str) -> bool {
    RUNNING.lock().contains(id)
}

/// Runs a widget now and keeps the result (`tb widget run`): its listing and how the run went.
pub fn run_now(app: &App, id: &str) -> Result<Value> {
    let w = find(app, id)?;
    RUNNING.lock().insert(w.def.id.clone());
    let result = execute(&w);
    RUNNING.lock().remove(&w.def.id);
    record(app, &w.def.id, &result)?;
    let today = days::today();
    let entry = listing(app, &w, today - Duration::days(w.window_days - 1), today)?;
    let run = match &result {
        Ok(r) => json!({"ok": true, "value": r.value}),
        Err(e) => json!({"ok": false, "error": e}),
    };
    Ok(json!({"run": run, "widget": entry}))
}

// ------------------------------------------------------------------ the runner

/// Whether due widgets run on their own: with the runner, or when widgets.toml asks.
pub fn scheduled(app: &App, file: &File) -> bool {
    app.cfg.runner || file.run_when_runner_off
}

fn last_run(app: &App, id: &str) -> Result<Option<f64>> {
    Ok(app.db.val("SELECT MAX(at) FROM widget_samples WHERE widget = ?", p![id])?.as_str().and_then(parse_iso))
}

/// The widgets due to run now: never run, or `every` since their last run, and not running.
pub fn due(app: &App) -> Result<Vec<Widget>> {
    let Ok(file) = load(app) else { return Ok(vec![]) };
    let now = now_ts();
    let mut out = vec![];
    for w in widgets(&file).0 {
        if running(&w.def.id) {
            continue;
        }
        if last_run(app, &w.def.id)?.is_none_or(|at| now - at >= w.every_secs) {
            out.push(w);
        }
    }
    Ok(out)
}

/// Starts each due widget on a thread of its own, so a slow command holds up no other.
fn tick(app: &Arc<App>, said: &mut Option<String>) {
    let file = match load(app) {
        Ok(f) => {
            *said = None;
            f
        }
        Err(e) => {
            if said.as_deref() != Some(e.as_str()) {
                app.info(format!("widgets: {e}"));
                *said = Some(e);
            }
            return;
        }
    };
    if !scheduled(app, &file) {
        return;
    }
    let ready = match due(app) {
        Ok(d) => d,
        Err(e) => {
            app.info(format!("widgets: looking for due widgets failed: {}", e.message));
            return;
        }
    };
    for w in ready {
        if !RUNNING.lock().insert(w.def.id.clone()) {
            continue;
        }
        let a = app.clone();
        let spawned = std::thread::Builder::new().name(format!("widget-{}", w.def.id)).spawn(move || {
            let result = execute(&w);
            if let Err(e) = record(&a, &w.def.id, &result) {
                a.info(format!("widgets: keeping {}'s run failed: {}", w.def.id, e.message));
            }
            RUNNING.lock().remove(&w.def.id);
        });
        if spawned.is_err() {
            RUNNING.lock().clear();
        }
    }
}

pub fn run_loop(app: Arc<App>) {
    let mut said = None;
    while !app.stopping() {
        tick(&app, &mut said);
        app.sleep(TICK_SECS);
    }
}

/// Drops runs from before `before` (a timestamp), keeping each widget's last good one. How many went.
pub fn prune(app: &App, before: f64) -> Result<i64> {
    app.db.changed(
        "DELETE FROM widget_samples WHERE at < ? AND id NOT IN (SELECT MAX(id) FROM widget_samples WHERE error IS NULL GROUP BY widget)",
        p![iso(before)],
    )
}

// ------------------------------------------------------------------ reading them

/// Changes whenever a widget runs or widgets.toml changes: `GET /state` carries it, so the app
/// knows to read `GET /widgets` again.
pub fn stamp(app: &App) -> Value {
    let last = app.db.val("SELECT MAX(id) FROM widget_samples", p![]).ok().and_then(|v| v.as_i64()).unwrap_or(0);
    let modified = std::fs::metadata(path(app))
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis())
        .unwrap_or(0);
    json!(format!("{last}-{modified}"))
}

fn sample_value(r: &Row) -> Value {
    r.get("value").and_then(|v| v.as_f64()).map(|n| json!(n)).unwrap_or(Value::Null)
}

/// One widget for the page: its definition, the result to show, its latest error, and its runs
/// from `from` to `to` (local dates), by day and one by one. The result and error are as of the
/// end of `to`, so a past day shows that day's value and the list or series its last run kept.
fn listing(app: &App, w: &Widget, from: NaiveDate, to: NaiveDate) -> Result<Value> {
    let id = &w.def.id;
    let end = iso(days::start_of(to + Duration::days(1)));
    let latest = app.db.q1("SELECT * FROM widget_samples WHERE widget = ? AND at < ? ORDER BY id DESC LIMIT 1", p![id, end])?;
    let good = app.db.q1("SELECT * FROM widget_samples WHERE widget = ? AND at < ? AND error IS NULL ORDER BY id DESC LIMIT 1", p![id, end])?;
    let value = good.as_ref().map(sample_value).unwrap_or(Value::Null);
    let failing = latest.as_ref().filter(|l| l.s("error").is_some());
    let goal = w.def.goal.as_ref().map(|g| {
        let met = value.as_f64().map(|v| json!(meets(g, v))).unwrap_or(Value::Null);
        json!({"value": g.value, "direction": g.direction, "met": met})
    });
    let last_at = latest.as_ref().and_then(|l| l.s("at")).and_then(parse_iso);
    let mut out = json!({
        "id": id, "title": if w.def.title.is_empty() { id.clone() } else { w.def.title.clone() },
        "run": w.def.run, "show": w.show, "window_days": w.window_days,
        "every": say_every(w.every_secs), "every_secs": w.every_secs, "timeout_secs": w.timeout_secs,
        "goal": goal.unwrap_or(Value::Null),
        "value": value,
        "at": good.as_ref().map(|g| g.v("at")).unwrap_or(Value::Null),
        "error": failing.map(|l| l.v("error")).unwrap_or(Value::Null),
        "error_at": failing.map(|l| l.v("at")).unwrap_or(Value::Null),
        "last_run_at": latest.as_ref().map(|l| l.v("at")).unwrap_or(Value::Null),
        "next_at": json!(iso(last_at.map(|at| at + w.every_secs).unwrap_or_else(now_ts))),
        "running": running(id),
    });
    if let Some(Value::Object(p)) = good.as_ref().and_then(|g| g.s("payload")).and_then(|s| serde_json::from_str::<Value>(s).ok()) {
        for (k, v) in p {
            out[k.as_str()] = v;
        }
    }
    let (days, samples) = history(app, id, from, to)?;
    out["days"] = days;
    out["samples"] = samples;
    Ok(out)
}

/// A widget's runs from `from` to `to`: each day's last good value, lowest, highest and how many
/// runs and errors it had, oldest day first; and the runs themselves, the newest `SAMPLES_SHOWN`.
fn history(app: &App, id: &str, from: NaiveDate, to: NaiveDate) -> Result<(Value, Value)> {
    let rows = app.db.q(
        "SELECT at, value, error FROM widget_samples WHERE widget = ? AND at >= ? AND at < ? ORDER BY at, id",
        p![id, iso(days::start_of(from)), iso(days::start_of(to + Duration::days(1)))],
    )?;
    #[derive(Default)]
    struct Day {
        last: Option<f64>,
        min: Option<f64>,
        max: Option<f64>,
        runs: i64,
        errors: i64,
    }
    let mut by_day: BTreeMap<NaiveDate, Day> = BTreeMap::new();
    let mut d = from;
    while d <= to {
        by_day.insert(d, Day::default());
        d += Duration::days(1);
    }
    for r in &rows {
        let Some(at) = r.s("at").and_then(parse_iso) else { continue };
        let day = by_day.entry(local_dt(at).date_naive()).or_default();
        day.runs += 1;
        match r.get("value").and_then(|v| v.as_f64()) {
            Some(v) if r.s("error").is_none() => {
                day.last = Some(v);
                day.min = Some(day.min.map_or(v, |m| m.min(v)));
                day.max = Some(day.max.map_or(v, |m| m.max(v)));
            }
            _ => day.errors += 1,
        }
    }
    let days: Vec<Value> = by_day
        .into_iter()
        .map(|(date, d)| json!({"date": date.format("%Y-%m-%d").to_string(), "value": d.last, "min": d.min, "max": d.max, "runs": d.runs, "errors": d.errors}))
        .collect();
    let skip = rows.len().saturating_sub(SAMPLES_SHOWN);
    let samples: Vec<Value> = rows.iter().skip(skip).map(|r| json!({"at": r.v("at"), "value": sample_value(r), "error": r.v("error")})).collect();
    Ok((json!(days), json!(samples)))
}

/// The range asked for: `from` and `to` dates, else the widget's window ending today.
fn range(query: &crate::api::Query, window_days: i64) -> Result<(NaiveDate, NaiveDate)> {
    let date = |k: &str| -> Result<Option<NaiveDate>> {
        match query.get(k).map(|s| s.trim()).filter(|s| !s.is_empty()) {
            None => Ok(None),
            Some(s) => days::parse_date(s).map(Some).ok_or_else(|| ApiError::new(400, format!("{k} is a date like 2026-12-03, not \"{s}\"."))),
        }
    };
    let to = date("to")?.unwrap_or_else(days::today);
    let from = date("from")?.unwrap_or(to - Duration::days(window_days - 1));
    if from > to {
        return err(400, "from is after to.");
    }
    if (to - from).num_days() >= MAX_WINDOW_DAYS {
        return err(400, format!("Ask for at most {MAX_WINDOW_DAYS} days at a time."));
    }
    Ok((from, to))
}

/// `GET /widgets`: every widget with its result, error and history, and widgets.toml's own trouble.
pub fn page(app: &App, query: &crate::api::Query) -> Result<Value> {
    let (file, file_error) = match load(app) {
        Ok(f) => (f, Value::Null),
        Err(e) => (File::default(), json!(e)),
    };
    let (ok, bad) = widgets(&file);
    let mut list = vec![];
    for w in &ok {
        let (from, to) = range(query, w.window_days)?;
        list.push(listing(app, w, from, to)?);
    }
    let invalid: Vec<Value> = bad.into_iter().map(|(id, why)| json!({"id": id, "error": why})).collect();
    Ok(json!({
        "widgets": list, "invalid": invalid, "file": path(app).to_string_lossy(), "file_error": file_error,
        "scheduled": scheduled(app, &file), "now": now_iso(),
    }))
}

/// `GET /widgets/:id`.
pub fn one(app: &App, id: &str, query: &crate::api::Query) -> Result<Value> {
    let w = find(app, id)?;
    let (from, to) = range(query, w.window_days)?;
    Ok(json!({"widget": listing(app, &w, from, to)?}))
}

/// `POST /widgets`: `{id, title, every, run, show, goal, timeout, replace}`; goal is
/// `{value, direction}` or text like `under:5`.
pub fn add_from(app: &App, body: &Value) -> Result<Value> {
    let goal = match body.get("goal") {
        None | Some(Value::Null) => None,
        Some(Value::String(s)) if s.trim().is_empty() => None,
        Some(Value::String(s)) => Some(parse_goal(s).map_err(|e| ApiError::new(400, e))?),
        Some(v) => Some(serde_json::from_value::<Goal>(v.clone()).map_err(|_| ApiError::new(400, "goal is {value, direction} or text like under:5."))?),
    };
    let opt = |k: &str| Some(body_str(body, k)).filter(|s| !s.trim().is_empty());
    let def = Def {
        id: body_str(body, "id"),
        title: body_str(body, "title"),
        every: opt("every").unwrap_or_else(|| "15m".into()),
        run: body_str(body, "run"),
        show: opt("show").unwrap_or_else(default_show),
        timeout: opt("timeout"),
        goal,
    };
    let w = add(app, def, as_bool(body.get("replace"), false))?;
    let today = days::today();
    Ok(json!({"widget": listing(app, &w, today - Duration::days(w.window_days - 1), today)?}))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_reads_lengths_of_time() {
        assert_eq!(parse_every("15m"), Some(900.0));
        assert_eq!(parse_every("1h30m"), Some(5400.0));
        assert_eq!(parse_every("1h 30m"), Some(5400.0));
        assert_eq!(parse_every("90s"), Some(90.0));
        assert_eq!(parse_every("2"), Some(120.0));
        assert_eq!(parse_every("1d"), Some(86400.0));
        assert_eq!(parse_every("soon"), None);
        assert_eq!(parse_every("15"), Some(900.0));
        assert_eq!(parse_every("0m"), None);
        assert_eq!(say_every(5400.0), "1h 30m");
    }

    #[test]
    fn show_and_goal_read_their_short_forms() {
        assert_eq!(parse_show("line:14d"), Ok(("line".into(), 14)));
        assert_eq!(parse_show("list"), Ok(("list".into(), 30)));
        assert!(parse_show("pie").is_err());
        assert!(parse_show("line:0d").is_err());
        assert_eq!(parse_goal("under:5").unwrap(), Goal { value: 5.0, direction: "under".into() });
        assert_eq!(parse_goal(">10").unwrap(), Goal { value: 10.0, direction: "over".into() });
        assert!(parse_goal("sideways:3").is_err());
        assert!(meets(&Goal { value: 5.0, direction: "under".into() }, 5.0));
        assert!(!meets(&Goal { value: 5.0, direction: "over".into() }, 4.0));
    }

    #[test]
    fn output_is_a_value_a_series_or_a_list() {
        assert_eq!(read_output("{\"value\": 4}").unwrap().value, 4.0);
        assert_eq!(read_output("12\n").unwrap().value, 12.0);
        let s = read_output(r#"{"series": [{"label": "a", "value": 2}, {"label": "b", "value": 3}]}"#).unwrap();
        assert_eq!(s.value, 5.0);
        assert_eq!(s.payload["series"][1]["label"], "b");
        let l = read_output(r#"[{"title": "Fix it", "url": "https://x/1", "sub": "o/r"}, "Bare"]"#).unwrap();
        assert_eq!(l.value, 2.0);
        assert_eq!(l.payload["items"][1]["title"], "Bare");
        assert!(read_output("").is_err());
        assert!(read_output("not json").unwrap_err().contains("didn't print JSON"));
        assert!(read_output(r#"[{"url": "x"}]"#).unwrap_err().contains("no title"));
        assert!(read_output(r#"{"count": 3}"#).is_err());
    }

    #[test]
    fn a_definition_is_checked_before_it_runs() {
        let def = |id: &str, every: &str| Def { id: id.into(), title: String::new(), every: every.into(), run: "echo 1".into(), show: "count".into(), timeout: None, goal: None };
        assert!(check(&def("prs", "15m")).is_ok());
        assert!(check(&def("prs", "10s")).unwrap_err().contains("once a minute"));
        assert!(check(&def("my prs", "15m")).unwrap_err().contains("id"));
        assert_eq!(check(&def("prs", "2m")).unwrap().timeout_secs, 60.0);
    }
}

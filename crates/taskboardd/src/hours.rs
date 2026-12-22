//! Work hours: when the runner may start agents. In the Mac's local time.

use chrono::{Datelike, Duration, NaiveDateTime, Timelike};
use serde_json::{json, Value};

use crate::app::App;
use crate::usage;
use crate::usage_daily;
use crate::util::*;

const KEY: &str = "work_hours";
const TODAY_KEY: &str = "work_hours_today";
pub const DAYS: [&str; 7] = ["mon", "tue", "wed", "thu", "fri", "sat", "sun"];

#[derive(Debug, Clone)]
pub struct Hours {
    pub on: bool,
    pub start: String,
    pub end: String,
    pub days: Vec<String>,
    pub alert_every_mins: i64,
}

impl Hours {
    fn to_json(&self) -> Value {
        json!({"on": self.on, "start": self.start, "end": self.end, "days": self.days, "alert_every_mins": self.alert_every_mins})
    }
}

fn mins(hhmm: &str) -> i64 {
    let mut it = hhmm.split(':');
    let h: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    let m: i64 = it.next().and_then(|x| x.parse().ok()).unwrap_or(0);
    h * 60 + m
}

pub fn parse_time(v: &str, label: &str) -> Result<String> {
    let bad = || ApiError::new(400, format!("The {label} time should look like 06:00 or 3pm."));
    let mut s = v.trim().to_lowercase().replace('.', ":");
    let pm = s.ends_with("pm");
    let am = s.ends_with("am");
    if pm || am {
        s = s[..s.len() - 2].trim().to_string();
    }
    let (hs, ms) = match s.split_once(':') {
        Some((h, m)) => (h.to_string(), m.to_string()),
        None => (s.clone(), "0".to_string()),
    };
    let mut h: i64 = hs.trim().parse().map_err(|_| bad())?;
    let m: i64 = ms.trim().parse().map_err(|_| bad())?;
    if am || pm {
        if !(1..=12).contains(&h) {
            return Err(bad());
        }
        h = h % 12 + if pm { 12 } else { 0 };
    }
    if !(0..=23).contains(&h) || !(0..=59).contains(&m) {
        return Err(bad());
    }
    Ok(format!("{h:02}:{m:02}"))
}

pub fn parse_days(v: &Value) -> Result<Vec<String>> {
    let items: Vec<String> = match v {
        Value::String(s) => {
            let s = s.trim().to_lowercase();
            match s.as_str() {
                "all" | "every" | "everyday" | "every day" | "daily" => return Ok(DAYS.iter().map(|d| d.to_string()).collect()),
                "weekdays" | "mon-fri" => return Ok(DAYS[..5].iter().map(|d| d.to_string()).collect()),
                "weekends" | "sat-sun" => return Ok(DAYS[5..].iter().map(|d| d.to_string()).collect()),
                _ => s.replace(' ', ",").split(',').filter(|p| !p.is_empty()).map(|p| p.to_string()).collect(),
            }
        }
        Value::Array(a) => a.iter().map(|x| x.as_str().unwrap_or("").to_string()).collect(),
        _ => vec![],
    };
    let idx = |d: &str| DAYS.iter().position(|x| *x == d);
    let mut out = [false; 7];
    for p in items {
        let p = p.trim().to_lowercase();
        if let Some((a, b)) = p.split_once('-') {
            let a3: String = a.chars().take(3).collect();
            let b3: String = b.chars().take(3).collect();
            let (Some(i), Some(j)) = (idx(&a3), idx(&b3)) else {
                return err(400, format!("“{p}” isn't a range of days. Use mon, tue … sun."));
            };
            let mut k = i;
            loop {
                out[k] = true;
                if k == j {
                    break;
                }
                k = (k + 1) % 7;
            }
        } else {
            let p3: String = p.chars().take(3).collect();
            match idx(&p3) {
                Some(i) => out[i] = true,
                None => return err(400, format!("“{p}” isn't a day. Use mon, tue … sun.")),
            }
        }
    }
    let days: Vec<String> = DAYS.iter().enumerate().filter(|(i, _)| out[*i]).map(|(_, d)| d.to_string()).collect();
    if days.is_empty() {
        return err(400, "Pick at least one day.");
    }
    Ok(days)
}

pub fn get(app: &App) -> Hours {
    let d = &app.cfg.work_hours;
    let saved = jloads_obj(app.db.get_setting(KEY).ok().flatten().as_deref());
    let days_src: Vec<String> = match saved.get("days") {
        Some(Value::Array(a)) => a.iter().filter_map(|x| x.as_str().map(|s| s.to_string())).collect(),
        _ => d.days.clone(),
    };
    Hours {
        on: saved.get("on").and_then(|v| v.as_bool()).unwrap_or(d.on),
        start: saved.s("start").map(|s| s.to_string()).unwrap_or_else(|| d.start.clone()),
        end: saved.s("end").map(|s| s.to_string()).unwrap_or_else(|| d.end.clone()),
        days: DAYS.iter().filter(|x| days_src.iter().any(|d| d == *x)).map(|d| d.to_string()).collect(),
        alert_every_mins: saved.i("alert_every_mins").unwrap_or(d.alert_every_mins),
    }
}

pub fn set(app: &App, body: &Value) -> Result<Hours> {
    let mut h = get(app);
    if let Some(on) = body.get("on").filter(|v| !v.is_null()) {
        h.on = as_bool(Some(on), h.on);
    }
    if body_has(body, "start") {
        h.start = parse_time(&body_str(body, "start"), "start")?;
    }
    if body_has(body, "end") {
        h.end = parse_time(&body_str(body, "end"), "end")?;
    }
    if body_has(body, "days") {
        h.days = parse_days(&body["days"])?;
    }
    if body_has(body, "alert_every_mins") {
        let v = body["alert_every_mins"].as_i64().or_else(|| body_str(body, "alert_every_mins").parse().ok());
        match v {
            Some(n) => h.alert_every_mins = n.max(0),
            None => return err(400, "Give how often alerts repeat in whole minutes, or 0 for never."),
        }
    }
    if h.start == h.end {
        return err(400, "The start and end times are the same. Turn work hours off instead.");
    }
    app.db.set_setting(KEY, Some(&jdumps(&h.to_json())))?;
    Ok(h)
}

pub fn now_local() -> NaiveDateTime {
    local_now().naive_local()
}

pub fn minutes_iso(d: &NaiveDateTime) -> String {
    d.format("%Y-%m-%dT%H:%M").to_string()
}

fn parse_minute(s: &str) -> Option<NaiveDateTime> {
    NaiveDateTime::parse_from_str(s, "%Y-%m-%dT%H:%M").ok()
}

/// Hours that run on past (or stop short of) the usual end, once: open from `from` until `until`,
/// then the usual hours again. Set with `today_until`, `until` or `for`; 24 hours at most.
#[derive(Debug, Clone, PartialEq)]
pub struct Extra {
    pub from: NaiveDateTime,
    pub until: NaiveDateTime,
}

/// The extra hours, while they're on or still end the day early.
pub fn extra(app: &App, now: &NaiveDateTime) -> Option<Extra> {
    let t = jloads_obj(app.db.get_setting(TODAY_KEY).ok().flatten().as_deref());
    let x = match (t.s("date"), t.s("from")) {
        // Saved before the hours could run past midnight: today's start until a time today.
        (Some(d), _) => Extra { from: parse_minute(&format!("{d}T{}", get(app).start))?, until: parse_minute(&format!("{d}T{}", t.s("until")?))? },
        (None, Some(f)) => Extra { from: parse_minute(f)?, until: parse_minute(t.s("until")?)? },
        _ => return None,
    };
    live(&get(app), &x, now).then_some(x)
}

/// Whether extra hours still count at `now`: before their end, or after an end that cut the
/// usual hours short, until those hours next start.
fn live(h: &Hours, x: &Extra, now: &NaiveDateTime) -> bool {
    *now < x.until || cut_short(h, x, now)
}

/// The extra hours' end as `HH:MM` when it's today (the app's "until … today").
pub fn today_until(app: &App, now: &NaiveDateTime) -> Option<String> {
    extra(app, now).filter(|x| x.until.date() == now.date()).map(|x| x.until.format("%H:%M").to_string())
}

fn clears(v: &str) -> bool {
    matches!(v.trim().to_lowercase().as_str(), "" | "off" | "none" | "normal" | "clear")
}

/// Saves extra hours ending at `until`. With `wait`, an end set before today's start waits for
/// it (as `today_until` always has); otherwise they start now.
fn save_extra(app: &App, now: &NaiveDateTime, until: NaiveDateTime, wait: bool) -> Result<Extra> {
    let h = get(app);
    if !h.on {
        return err(400, "Work hours are off, so agents already start any time.");
    }
    if until - *now > Duration::hours(24) {
        return err(400, "Keep working 24 hours at most.");
    }
    let x = Extra { from: starts_from(&h, now, &until, wait), until };
    app.db.set_setting(TODAY_KEY, Some(&jdumps(&json!({"from": minutes_iso(&x.from), "until": minutes_iso(&x.until)}))))?;
    Ok(x)
}

/// When extra hours ending at `until` start: now, or with `wait`, today's start when it's still
/// ahead and before the end.
fn starts_from(h: &Hours, now: &NaiveDateTime, until: &NaiveDateTime, wait: bool) -> NaiveDateTime {
    let start = now.date().and_hms_opt(0, 0, 0).unwrap() + Duration::minutes(mins(&h.start));
    let from = if wait && *now < start && !in_window(h, now) && start < *until { start } else { *now };
    from.with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap_or(from)
}

/// `today_until`: the app's "Today until". A time that has passed today is tomorrow's (6am
/// typed at 4 PM runs overnight), as with `until`; only a bare time, no `tomorrow` prefix.
pub fn set_today_until(app: &App, v: &str) -> Result<Option<Extra>> {
    if clears(v) {
        app.db.set_setting(TODAY_KEY, None)?;
        return Ok(None);
    }
    let now = now_local();
    let until = parse_time(v, "end")?;
    let at = next_time(&now, &until)?;
    save_extra(app, &now, at, true).map(Some)
}

/// `until`: the next time it's that time, so a time that has passed today is tomorrow's
/// (`6am` at 4 PM runs overnight). `tomorrow 6am` says so outright.
pub fn set_until(app: &App, v: &str) -> Result<Option<Extra>> {
    if clears(v) {
        app.db.set_setting(TODAY_KEY, None)?;
        return Ok(None);
    }
    let now = now_local();
    let at = next_time(&now, v)?;
    save_extra(app, &now, at, true).map(Some)
}

/// The next time after `now` that it's `v` (`6am`), or tomorrow's with a `tomorrow` prefix.
pub fn next_time(now: &NaiveDateTime, v: &str) -> Result<NaiveDateTime> {
    let s = v.trim().to_lowercase();
    let (tomorrow, t) = match s.strip_prefix("tomorrow") {
        Some(rest) => (true, rest.trim()),
        None => (false, s.as_str()),
    };
    let until = parse_time(t, "end")?;
    let mut at = now.date().and_hms_opt(0, 0, 0).unwrap() + Duration::minutes(mins(&until));
    if tomorrow || at <= *now {
        at += Duration::days(1);
    }
    Ok(at)
}

/// `for`: from now, for a while (`8h`, `90m`, `1h30m`).
pub fn set_for(app: &App, v: &str) -> Result<Option<Extra>> {
    if clears(v) {
        app.db.set_setting(TODAY_KEY, None)?;
        return Ok(None);
    }
    let now = now_local();
    let d = parse_for(v)?;
    let minute = now.with_second(0).and_then(|t| t.with_nanosecond(0)).unwrap_or(now);
    save_extra(app, &now, minute + d, false).map(Some)
}

/// How long, as `8h`, `90m`, `1h30m`, `1.5 hours` or a bare number of hours.
pub fn parse_for(v: &str) -> Result<Duration> {
    let bad = || ApiError::new(400, "Say how long like 8h, 90m or 1h30m.");
    let s: String = v.to_lowercase().chars().filter(|c| !c.is_whitespace()).collect();
    let mut total = 0.0;
    let mut rest = s.as_str();
    while !rest.is_empty() {
        let n = rest.find(|c: char| !(c.is_ascii_digit() || c == '.')).unwrap_or(rest.len());
        let num: f64 = rest[..n].parse().map_err(|_| bad())?;
        rest = &rest[n..];
        let u = rest.find(|c: char| c.is_ascii_digit()).unwrap_or(rest.len());
        let per = match &rest[..u] {
            "" if total == 0.0 && u == rest.len() => 60.0,
            "h" | "hr" | "hrs" | "hour" | "hours" => 60.0,
            "m" | "min" | "mins" | "minute" | "minutes" => 1.0,
            _ => return Err(bad()),
        };
        total += num * per;
        rest = &rest[u..];
    }
    let m = total.round() as i64;
    if m <= 0 {
        return Err(bad());
    }
    Ok(Duration::minutes(m))
}

/// A weekday as the board's day key (`sun`, `mon` …).
pub fn weekday_key(w: chrono::Weekday) -> &'static str {
    DAYS[w.num_days_from_monday() as usize]
}

/// The day keys in week order, starting on `first` (config.toml's `first_weekday`).
pub fn week_days(first: chrono::Weekday) -> Vec<&'static str> {
    let k = first.num_days_from_monday() as usize;
    (0..7).map(|i| DAYS[(k + i) % 7]).collect()
}

fn minute_of(dt: &NaiveDateTime) -> i64 {
    (dt.hour() * 60 + dt.minute()) as i64
}

fn weekday(dt: &NaiveDateTime) -> usize {
    dt.weekday().num_days_from_monday() as usize
}

fn in_window(h: &Hours, dt: &NaiveDateTime) -> bool {
    let (s, e, m) = (mins(&h.start), mins(&h.end), minute_of(dt));
    let day = DAYS[weekday(dt)];
    let has = |d: &str| h.days.iter().any(|x| x == d);
    if s < e {
        return has(day) && s <= m && m < e;
    }
    if m >= s {
        return has(day);
    }
    m < e && has(DAYS[(weekday(dt) + 6) % 7])
}

fn open_at(h: &Hours, extra: Option<&Extra>, dt: &NaiveDateTime) -> bool {
    if !h.on {
        return true;
    }
    match extra {
        Some(x) if x.from <= *dt && *dt < x.until => true,
        Some(x) if x.until <= *dt && cut_short(h, x, dt) => false,
        _ => in_window(h, dt),
    }
}

/// Whether `dt` is still in the stretch of work hours that the extra hours ended early: they
/// began and ended in that one stretch (no start after `from` up to `until`), and it's still on.
fn cut_short(h: &Hours, x: &Extra, dt: &NaiveDateTime) -> bool {
    in_window(h, &x.from)
        && in_window(h, &x.until)
        && in_window(h, dt)
        && !starts_between(h, &(x.from + Duration::minutes(1)), &x.until)
        && !starts_between(h, &x.until, dt)
}

/// Whether the work hours start on a work day between `a` and `b`, both included.
fn starts_between(h: &Hours, a: &NaiveDateTime, b: &NaiveDateTime) -> bool {
    let mut day = a.date().and_hms_opt(0, 0, 0).unwrap();
    while day.date() <= b.date() {
        let at = day + Duration::minutes(mins(&h.start));
        if *a <= at && at <= *b && h.days.iter().any(|d| d == DAYS[weekday(&at)]) {
            return true;
        }
        day += Duration::days(1);
    }
    false
}

/// Whether a local time is inside these work hours (always, with the hours off).
pub fn within(h: &Hours, dt: &NaiveDateTime) -> bool {
    open_at(h, None, dt)
}

/// When the work hours open at `now` close next (extra hours included), to the minute: None when the
/// hours are off, closed at `now`, or open for the whole next day.
pub fn closes_at(app: &App, now: &NaiveDateTime) -> Option<NaiveDateTime> {
    let h = get(app);
    let x = extra(app, now);
    let start = now.with_second(0)?.with_nanosecond(0)?;
    if !h.on || !open_at(&h, x.as_ref(), &start) {
        return None;
    }
    (1..=24 * 60).map(|m| start + Duration::minutes(m)).find(|dt| !open_at(&h, x.as_ref(), dt))
}

pub fn is_open(app: &App) -> bool {
    let now = now_local();
    open_at(&get(app), extra(app, &now).as_ref(), &now)
}

pub fn may_start(app: &App) -> bool {
    is_open(app) && usage::out_until(app).is_none() && usage_daily::limited_until(app).is_none()
}

/// `may_start` for task `t`: past today's usage limit while it or its goal holds today's pass.
pub fn may_start_for(app: &App, t: &Row) -> Result<bool> {
    if !is_open(app) || usage::out_until(app).is_some() {
        return Ok(false);
    }
    Ok(usage_daily::limited_for(app, Some(t), crate::board::find_goal(app, t.i("goal_id"))?.as_ref()).is_none())
}

/// Whether a goal's work may start now: inside the hours, or the goal was started "now" until the hours open.
pub fn goal_open(app: &App, g: Option<&Row>) -> bool {
    open_for(app, None, g)
}

/// Whether task `t`'s work may start now: as `goal_open` for its goal, and past today's usage limit
/// while it or its goal holds today's pass.
pub fn task_open(app: &App, t: &Row) -> Result<bool> {
    Ok(open_for(app, Some(t), crate::board::find_goal(app, t.i("goal_id"))?.as_ref()))
}

/// `goal_open`, where task `t` (when given) or goal `g` holding today's pass starts past the daily limit.
pub fn open_for(app: &App, t: Option<&Row>, g: Option<&Row>) -> bool {
    if usage::out_until(app).is_some() || usage_daily::limited_for(app, t, g).is_some() {
        return false;
    }
    if is_open(app) {
        return true;
    }
    match g.and_then(|g| g.s("hours_until")).filter(|s| !s.is_empty()) {
        Some(until) => minutes_iso(&now_local()).as_str() < until,
        None => false,
    }
}

/// When tomorrow's work hours start, in the Mac's local time, as a board timestamp.
pub fn tomorrow_start(app: &App) -> f64 {
    day_start(app, now_local().date() + Duration::days(1))
}

/// When next Monday's work hours start, in the Mac's local time, as a board timestamp.
pub fn next_week_start(app: &App) -> f64 {
    let today = now_local().date();
    day_start(app, today + Duration::days(7 - today.weekday().num_days_from_monday() as i64))
}

/// When work hours start on `day`, in the Mac's local time, as a board timestamp.
pub fn day_start(app: &App, day: chrono::NaiveDate) -> f64 {
    let at = day.and_hms_opt(0, 0, 0).unwrap_or_default() + Duration::minutes(mins(&get(app).start));
    at.and_local_timezone(chrono::Local).earliest().map(|d| d.timestamp() as f64).unwrap_or_else(|| now_ts() + 86400.0)
}

pub fn until_open(app: &App) -> Option<String> {
    if is_open(app) {
        return None;
    }
    let now = now_local();
    let nxt = next_open(&get(app), &now, extra(app, &now).as_ref()).unwrap_or(now + Duration::days(7));
    Some(minutes_iso(&nxt))
}

/// When the hours next open after `now`: a day's start, or the extra hours'.
pub fn next_open(h: &Hours, now: &NaiveDateTime, extra: Option<&Extra>) -> Option<NaiveDateTime> {
    let midnight = now.date().and_hms_opt(0, 0, 0)?;
    let mut at: Vec<NaiveDateTime> = (0..8).map(|n| midnight + Duration::days(n) + Duration::minutes(mins(&h.start))).collect();
    at.extend(extra.map(|x| x.from));
    at.sort();
    at.into_iter().find(|t| t > now && open_at(h, extra, t))
}

/// Whether an ISO minute (`2026-10-01T06:00`) has been reached.
pub fn reached(at: Option<&str>) -> bool {
    match at.filter(|s| !s.is_empty()) {
        None => true,
        Some(at) => minutes_iso(&now_local()).as_str() >= at,
    }
}

pub fn clock(hhmm: &str) -> String {
    twelve_hour(hhmm)
}

fn when(dt: &NaiveDateTime, now: &NaiveDateTime) -> String {
    let t = clock(&dt.format("%H:%M").to_string());
    if dt.date() == now.date() {
        return t;
    }
    if dt.date() == (*now + Duration::days(1)).date() {
        return format!("tomorrow {t}");
    }
    format!("{} {t}", dt.format("%a"))
}

pub fn say_when(at: &str) -> String {
    match NaiveDateTime::parse_from_str(at, "%Y-%m-%dT%H:%M") {
        Ok(dt) => when(&dt, &now_local()),
        Err(_) => at.to_string(),
    }
}

/// A usage reset (ISO), as `when` says it: the 7-day window's can be days away.
pub fn say_reset(at: &str) -> String {
    match parse_iso(at) {
        Some(ts) => when(&local_dt(ts).naive_local(), &now_local()),
        None => clock(&local_hhmm(Some(at))),
    }
}

/// "at 12:50 PM" for a time today, else the day and time as they are.
pub fn at_time(when: &str) -> String {
    if when.starts_with(|c: char| c.is_ascii_digit()) {
        format!("at {when}")
    } else {
        when.to_string()
    }
}

fn span(h: &Hours, first: chrono::Weekday) -> String {
    let d = days_said(h, first).map(|d| format!(" {d}")).unwrap_or_default();
    format!("{}–{}{d}", clock(&h.start), clock(&h.end))
}

/// The work hours as a phone shows them: "8:00 AM to 5:00 PM, weekdays".
fn phone_span(h: &Hours, first: chrono::Weekday) -> String {
    let d = days_said(h, first).unwrap_or_else(|| "every day".into());
    format!("{} to {}, {d}", full_clock(&h.start), full_clock(&h.end))
}

/// The days of the work hours in words, or `None` for every day.
fn days_said(h: &Hours, first: chrono::Weekday) -> Option<String> {
    let all: Vec<String> = DAYS.iter().map(|d| d.to_string()).collect();
    Some(if h.days == all {
        return None;
    } else if h.days == all[..5] {
        "weekdays".into()
    } else if h.days == all[5..] {
        "weekends".into()
    } else {
        let mut ds = h.days.clone();
        ds.sort_by_key(|d| week_days(first).iter().position(|x| x == d));
        ds.iter().map(|d| capitalize(d)).collect::<Vec<_>>().join(", ")
    })
}

fn capitalize(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

pub fn state(app: &App) -> Value {
    let now = now_local();
    let h = get(app);
    let x = if h.on { extra(app, &now) } else { None };
    let open = open_at(&h, x.as_ref(), &now);
    let nxt = if open { None } else { next_open(&h, &now, x.as_ref()) };
    let mut line = if !h.on {
        "No work hours: agents start any time".to_string()
    } else if open {
        let end = match x.as_ref().filter(|x| x.from <= now) {
            Some(x) if x.until.date() == now.date() => format!("{} today", clock(&x.until.format("%H:%M").to_string())),
            Some(x) => when(&x.until, &now),
            None => clock(&h.end),
        };
        format!("Work hours {}: agents start until {end}", span(&h, app.cfg.first_weekday))
    } else if let Some(n) = nxt {
        format!("Outside work hours: agents start again {}", when(&n, &now))
    } else {
        "Outside work hours".into()
    };
    if let Some(out) = usage::out_until(app) {
        line = format!("Out of usage: agents start again {}", at_time(&say_reset(&out)));
    } else if let Some(until) = usage_daily::limited_until(app) {
        line = format!("Today's usage is used up: agents start again {}", at_time(&say_when(&until)));
    }
    let every = h.alert_every_mins;
    let alerts_line = if every > 0 {
        format!("Alerts repeat every {every} min{}", if h.on { " in work hours" } else { "" })
    } else {
        "Alerts don't repeat".into()
    };
    let mut v = h.to_json();
    let o = v.as_object_mut().unwrap();
    o.insert("open".into(), json!(open));
    o.insert("line".into(), json!(line));
    o.insert("alerts_line".into(), json!(alerts_line));
    o.insert("span".into(), json!(phone_span(&h, app.cfg.first_weekday)));
    o.insert("today_until".into(), json!(x.as_ref().filter(|x| x.until.date() == now.date()).map(|x| x.until.format("%H:%M").to_string())));
    o.insert("until".into(), json!(x.as_ref().map(|x| minutes_iso(&x.until))));
    o.insert("next_open".into(), json!(nxt.map(|n| minutes_iso(&n))));
    o.insert("week_days".into(), json!(week_days(app.cfg.first_weekday)));
    v
}

/// Why a queued task waits on the clock, if it does.
pub fn blocker(app: &App) -> Option<String> {
    blocker_for(app, None, None)
}

/// `blocker` for task `t` of goal `g`: no wait for today's usage limit while either holds today's pass.
pub fn blocker_for(app: &App, t: Option<&Row>, g: Option<&Row>) -> Option<String> {
    if let Some(out) = usage::out_until(app) {
        return Some(format!("Waits for the usage to reset ({})", say_reset(&out)));
    }
    if let Some(until) = usage_daily::limited_for(app, t, g) {
        return Some(format!("Waits for today's usage limit ({})", say_when(&until)));
    }
    if is_open(app) {
        return None;
    }
    let now = now_local();
    Some(match next_open(&get(app), &now, extra(app, &now).as_ref()) {
        Some(n) => format!("Waits for work hours ({})", when(&n, &now)),
        None => "Waits for work hours".into(),
    })
}

/// Work hours that are shut right now, for other modules' tests: one day a week, two days from today.
#[cfg(test)]
pub fn shut_for_tests(app: &App) {
    let day = DAYS[(now_local().weekday().num_days_from_monday() as usize + 2) % 7];
    set(app, &json!({"on": true, "start": "06:00", "end": "07:00", "days": [day]})).unwrap();
    assert!(!is_open(app));
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn h(start: &str, end: &str, days: &[&str]) -> Hours {
        Hours { on: true, start: start.into(), end: end.into(), days: days.iter().map(|d| d.to_string()).collect(), alert_every_mins: 5 }
    }

    fn at(y: i32, mo: u32, d: u32, hh: u32, mm: u32) -> NaiveDateTime {
        NaiveDate::from_ymd_opt(y, mo, d).unwrap().and_hms_opt(hh, mm, 0).unwrap()
    }

    #[test]
    fn parses_times_and_days() {
        assert_eq!(parse_time("3pm", "end").unwrap(), "15:00");
        assert_eq!(parse_time("06:30", "start").unwrap(), "06:30");
        assert_eq!(parse_time("12am", "start").unwrap(), "00:00");
        assert!(parse_time("25:00", "start").is_err());
        assert_eq!(parse_days(&json!("mon-fri")).unwrap().len(), 5);
        assert_eq!(parse_days(&json!("fri-mon")).unwrap(), vec!["mon", "fri", "sat", "sun"]);
        assert!(parse_days(&json!("funday")).is_err());
    }

    #[test]
    fn windows_and_overnight() {
        let day = h("09:00", "17:00", &["mon", "tue", "wed", "thu", "fri"]);
        // 2026-10-05 is a Monday.
        assert!(open_at(&day, None, &at(2026, 10, 5, 10, 0)));
        assert!(!open_at(&day, None, &at(2026, 10, 5, 17, 0)));
        assert!(!open_at(&day, None, &at(2026, 10, 4, 10, 0)));
        let night = h("22:00", "02:00", &["mon"]);
        assert!(open_at(&night, None, &at(2026, 10, 5, 23, 0)));
        assert!(open_at(&night, None, &at(2026, 10, 6, 1, 0)));
        assert!(!open_at(&night, None, &at(2026, 10, 7, 1, 0)));
        let late = Extra { from: at(2026, 10, 5, 9, 0), until: at(2026, 10, 5, 19, 0) };
        assert!(open_at(&day, Some(&late), &at(2026, 10, 5, 18, 0)));
        assert_eq!(next_open(&day, &at(2026, 10, 9, 18, 0), None), Some(at(2026, 10, 12, 9, 0)));
    }

    #[test]
    fn extra_hours_run_overnight_then_the_usual_hours_return() {
        let day = h("09:00", "17:00", &["mon", "tue", "wed", "thu", "fri"]);
        // Monday 4:25 PM, until Tuesday 6 AM.
        let x = Extra { from: at(2026, 10, 5, 16, 25), until: at(2026, 10, 6, 6, 0) };
        assert!(open_at(&day, Some(&x), &at(2026, 10, 5, 20, 0)));
        assert!(open_at(&day, Some(&x), &at(2026, 10, 6, 0, 0)), "past midnight");
        assert!(open_at(&day, Some(&x), &at(2026, 10, 6, 5, 59)));
        assert!(!open_at(&day, Some(&x), &at(2026, 10, 6, 6, 0)), "ends at 6 AM");
        assert!(open_at(&day, Some(&x), &at(2026, 10, 6, 9, 0)), "Tuesday's hours as usual");
        assert_eq!(next_open(&day, &at(2026, 10, 6, 6, 0), Some(&x)), Some(at(2026, 10, 6, 9, 0)));
        // Friday night into Saturday, not a work day.
        let fri = Extra { from: at(2026, 10, 9, 17, 0), until: at(2026, 10, 10, 3, 0) };
        assert!(open_at(&day, Some(&fri), &at(2026, 10, 10, 2, 0)));
        assert_eq!(next_open(&day, &at(2026, 10, 10, 3, 0), Some(&fri)), Some(at(2026, 10, 12, 9, 0)));
    }

    #[test]
    fn extra_hours_can_end_the_day_early_or_wait_for_its_start() {
        let day = h("09:00", "17:00", &["mon", "tue", "wed", "thu", "fri"]);
        let short = Extra { from: at(2026, 10, 5, 10, 0), until: at(2026, 10, 5, 15, 0) };
        assert!(!open_at(&day, Some(&short), &at(2026, 10, 5, 16, 0)), "the day ends at 3 PM");
        assert!(open_at(&day, Some(&short), &at(2026, 10, 6, 10, 0)), "the next day as usual");
        // The ended window still counts for the rest of that day, then drops off.
        assert!(live(&day, &short, &at(2026, 10, 5, 16, 0)), "kept after 3 PM so the day stays ended");
        assert!(!live(&day, &short, &at(2026, 10, 5, 17, 0)));
        assert!(!live(&day, &short, &at(2026, 10, 6, 10, 0)));
        let late = Extra { from: at(2026, 10, 5, 16, 0), until: at(2026, 10, 5, 19, 0) };
        assert!(!live(&day, &late, &at(2026, 10, 5, 20, 0)), "a late end cuts nothing short");
        // Ending inside the next day's hours, or running from before the start, cuts nothing short.
        let overnight = Extra { from: at(2026, 10, 5, 16, 0), until: at(2026, 10, 6, 10, 0) };
        assert!(open_at(&day, Some(&overnight), &at(2026, 10, 6, 10, 30)), "Tuesday stays open after 10 AM");
        assert!(!live(&day, &overnight, &at(2026, 10, 6, 10, 30)));
        let dawn = Extra { from: at(2026, 10, 5, 7, 0), until: at(2026, 10, 5, 10, 0) };
        assert!(open_at(&day, Some(&dawn), &at(2026, 10, 5, 11, 0)), "Monday stays open after 10 AM");
        // Set before the start to end early: from the start, so that day still ends early.
        let waited = Extra { from: at(2026, 10, 5, 9, 0), until: at(2026, 10, 5, 15, 0) };
        assert!(!open_at(&day, Some(&waited), &at(2026, 10, 5, 16, 0)));
        // Set at 7 AM to run until 7 PM: from 9 AM, as the hours would.
        let early = Extra { from: at(2026, 10, 5, 9, 0), until: at(2026, 10, 5, 19, 0) };
        assert!(!open_at(&day, Some(&early), &at(2026, 10, 5, 8, 0)));
        assert_eq!(next_open(&day, &at(2026, 10, 5, 7, 0), Some(&early)), Some(at(2026, 10, 5, 9, 0)));
        // Extra hours ending right as the next day's start: open then.
        let to_start = Extra { from: at(2026, 10, 5, 17, 0), until: at(2026, 10, 6, 9, 0) };
        assert!(open_at(&day, Some(&to_start), &at(2026, 10, 6, 9, 0)));
    }

    #[test]
    fn until_waits_for_the_start_but_for_starts_now() {
        let day = h("09:00", "17:00", &["mon", "tue", "wed", "thu", "fri"]);
        let one_am = at(2026, 10, 5, 1, 0);
        assert_eq!(starts_from(&day, &one_am, &at(2026, 10, 5, 19, 0), true), at(2026, 10, 5, 9, 0));
        assert_eq!(starts_from(&day, &one_am, &at(2026, 10, 5, 11, 0), false), one_am, "--for: from now");
        assert_eq!(starts_from(&day, &one_am, &at(2026, 10, 5, 7, 0), true), one_am, "ends before the start");
        assert_eq!(starts_from(&day, &at(2026, 10, 5, 10, 0), &at(2026, 10, 5, 19, 0), true), at(2026, 10, 5, 10, 0));
    }

    #[test]
    fn until_is_the_next_time_it_comes_round() {
        let four_pm = at(2026, 10, 5, 16, 0);
        assert_eq!(next_time(&four_pm, "6am").unwrap(), at(2026, 10, 6, 6, 0), "passed today: tomorrow");
        assert_eq!(next_time(&four_pm, "6pm").unwrap(), at(2026, 10, 5, 18, 0));
        assert_eq!(next_time(&four_pm, "4pm").unwrap(), at(2026, 10, 6, 16, 0), "now is passed");
        let seven_am = at(2026, 10, 5, 7, 0);
        assert_eq!(next_time(&seven_am, "tomorrow 9am").unwrap(), at(2026, 10, 6, 9, 0), "tomorrow even when still ahead");
        assert_eq!(next_time(&seven_am, "  Tomorrow   9AM ").unwrap(), at(2026, 10, 6, 9, 0));
        assert!(next_time(&seven_am, "tomorrow").is_err());
        assert!(next_time(&seven_am, "later").is_err());
    }

    #[test]
    fn parses_how_long() {
        assert_eq!(parse_for("8h").unwrap(), Duration::hours(8));
        assert_eq!(parse_for("90m").unwrap(), Duration::minutes(90));
        assert_eq!(parse_for("1h30m").unwrap(), Duration::minutes(90));
        assert_eq!(parse_for("1.5 hours").unwrap(), Duration::minutes(90));
        assert_eq!(parse_for("8").unwrap(), Duration::hours(8));
        assert!(parse_for("soon").is_err());
        assert!(parse_for("0h").is_err());
        assert!(parse_for("8d").is_err());
    }

    #[test]
    fn weeks_start_on_the_configured_day() {
        use chrono::Weekday;
        assert_eq!(week_days(Weekday::Sun), vec!["sun", "mon", "tue", "wed", "thu", "fri", "sat"]);
        assert_eq!(week_days(Weekday::Mon)[6], "sun");
        assert_eq!(weekday_key(Weekday::Sat), "sat");
        let odd = h("09:00", "17:00", &["mon", "sat", "sun"]);
        assert_eq!(span(&odd, Weekday::Sun), "9am–5pm Sun, Mon, Sat");
        assert_eq!(span(&odd, Weekday::Mon), "9am–5pm Mon, Sat, Sun");
        assert_eq!(phone_span(&odd, Weekday::Sun), "9:00 AM to 5:00 PM, Sun, Mon, Sat");
        assert_eq!(phone_span(&h("08:30", "17:00", &DAYS[..5]), Weekday::Sun), "8:30 AM to 5:00 PM, weekdays");
        assert_eq!(phone_span(&h("08:00", "00:00", &DAYS), Weekday::Sun), "8:00 AM to 12:00 AM, every day");
    }

    #[test]
    fn todays_pass_lets_a_goal_or_task_past_the_daily_limit_but_not_the_weekly_cap() {
        let dir = tempfile::tempdir().unwrap();
        let app = App::for_tests(crate::config::Config::for_tests(dir.path()));
        let now = now_ts();
        let weekly = |pct: i64, at: f64| json!({"seven_day": {"used_percentage": pct, "resets_at": iso(now + 3.0 * 86400.0)}, "observed_at": iso(at)});
        app.shared.lock().midna_usage = Some(weekly(30, now - 60.0));
        usage_daily::set(&app, &json!({"base": "even"})).unwrap();
        assert_eq!(usage_daily::limited_until(&app), None, "today starts at 30%");
        app.shared.lock().midna_usage = Some(weekly(95, now));
        let row = |day: Option<String>| -> Row { serde_json::from_value(json!({"past_limit_day": day})).unwrap() };
        let today = Some(usage_daily::day_str(usage_daily::today_local()));
        let (passed, plain) = (row(today.clone()), row(None));
        let lapsed = row(Some(usage_daily::day_str(usage_daily::today_local() - Duration::days(1))));

        assert!(blocker(&app).unwrap().starts_with("Waits for today's usage limit"));
        assert!(!open_for(&app, Some(&plain), Some(&plain)));
        assert!(!open_for(&app, Some(&lapsed), Some(&lapsed)), "yesterday's pass lapsed at midnight");
        assert!(open_for(&app, None, Some(&passed)), "a passed goal's tasks start");
        assert!(open_for(&app, Some(&passed), Some(&plain)), "a task's own pass works without its goal's");
        assert!(open_for(&app, Some(&passed), None));
        assert_eq!(blocker_for(&app, Some(&passed), None), None);
        assert!(blocker_for(&app, Some(&plain), Some(&lapsed)).unwrap().starts_with("Waits for today's usage limit"));

        app.shared.lock().midna_usage = Some(weekly(100, now));
        assert!(!open_for(&app, Some(&passed), Some(&passed)), "the weekly cap still stops everything");
        assert!(blocker_for(&app, Some(&passed), None).unwrap().starts_with("Waits for the usage to reset"));
    }
}

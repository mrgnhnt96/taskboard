//! What a long background comes down to, for a phone: the few points the owner needs before they answer,
//! from a headless `claude -p` (Haiku, on the check-in's model and budget). The whole text stays a tap away,
//! and is all there is when Haiku can't help. `[alerts] suggest = false` turns it off.

use serde_json::{json, Map, Value};
use sha2::{Digest, Sha256};

use crate::app::App;
use crate::util::*;
use crate::{checkin, phone_needs, phones};

const TICK_SECS: f64 = 5.0;
/// A background longer than this many characters gets a gist.
pub const OVER: usize = 900;
/// The most of a background Haiku reads.
const READS: usize = 20_000;
const MAX_POINTS: usize = 5;
/// Each background's points under its hash. No points when Haiku had none, so it's asked once.
const KEPT: &str = "phone_gists";

pub fn run(app: std::sync::Arc<App>) {
    while !app.stopping() {
        if app.cfg.alerts.suggest && phones::on(&app).unwrap_or(false) {
            if let Err(e) = tick(&app) {
                app.info(format!("phone gist: {e}"));
            }
        }
        app.sleep(TICK_SECS);
    }
}

pub fn kept(app: &App) -> Result<Value> {
    Ok(app.db.get_setting(KEPT)?.and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_else(|| json!({})))
}

/// The points kept for `background`.
pub fn of(kept: &Value, background: &str) -> Vec<String> {
    if background.chars().count() <= OVER {
        return vec![];
    }
    str_list(kept.get(hash(background)))
}

/// Asks about every long background that has no gist yet, and forgets the ones no longer shown.
pub fn tick(app: &App) -> Result<()> {
    let old = kept(app)?;
    let mut now = Map::new();
    let mut items = phone_needs::all(app)?;
    items.extend(phone_needs::held(app)?);
    for item in items {
        if item["background"].as_str().map_or(true, |b| b.chars().count() <= OVER) {
            continue;
        }
        let Some(text) = phone_needs::whole_text(app, item["key"].as_str().unwrap_or(""), "background")? else { continue };
        let name = hash(&text);
        if now.contains_key(&name) {
            continue;
        }
        let points = match old.get(&name) {
            Some(points) => points.clone(),
            None if app.stopping() => break,
            None => {
                let asked = prompt(&app.cfg.owner, item["title"].as_str().unwrap_or(""), item["text"].as_str().unwrap_or(""), &text);
                json!(checkin::ask_haiku(app, asked, &schema()).map(|v| parse(&v)).unwrap_or_default())
            }
        };
        now.insert(name, points);
    }
    let now = Value::Object(now);
    if now != old {
        app.db.set_setting(KEPT, Some(&now.to_string()))?;
    }
    Ok(())
}

fn hash(text: &str) -> String {
    Sha256::digest(text.as_bytes()).iter().take(12).map(|b| format!("{b:02x}")).collect()
}

fn schema() -> Value {
    json!({"type": "object", "required": ["points"], "properties": {
        "points": {"type": "array", "minItems": 1, "maxItems": MAX_POINTS, "items": {"type": "string"}}}})
}

fn prompt(owner: &str, title: &str, asks: &str, background: &str) -> String {
    format!(
        "An AI coding agent works on a task for {owner} and waits for them. {owner} reads its background on a phone before they \
         answer. The background is too long to read there.\n\n\
         Write points: two to {MAX_POINTS} of them, the most important first, each one short plain sentence of at most 120 characters. \
         Say what matters for the answer: what's done, what went wrong, what comes next. Keep names, numbers and versions exactly as \
         they are. Add nothing that isn't in the background, and don't answer the question.\n\n\
         The task: {title}\n\nWhat it asks: {}\n\nThe background:\n{}",
        clip(asks, 2_000),
        clip(background, READS)
    )
}

fn parse(v: &Value) -> Vec<String> {
    str_list(v.get("points")).iter().map(|p| one_line(p, 240)).filter(|p| !p.is_empty()).take(MAX_POINTS).collect()
}

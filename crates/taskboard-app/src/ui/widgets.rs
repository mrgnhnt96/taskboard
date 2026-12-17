//! The owner's widgets on the Days page (`GET /widgets`): each a card at the bottom of the side
//! column with its value, an optional goal, a line of its last days, bars of a series or a list
//! whose rows open their link. A failed run keeps the last good value, blurred, behind the error.
//!
//! The cards are read again when `/state`'s `widgets` stamp moves or the day shown changes. The
//! view model (`Card::of`) is built from one widget of the answer and the day shown; the render
//! only lays it out.
use crate::app::MainWindow;
use crate::fmt;
use crate::theme::Theme;
use crate::ui::{focus, kit};
use chrono::{DateTime, FixedOffset, NaiveDate};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::Value;
use std::cell::Cell;
use std::collections::HashSet;
use std::rc::Rc;

/// A list shows this many rows until Show all.
const LIST_SHOWN: usize = 3;
/// An expanded list's row, and how many are in view before it scrolls (only those are drawn).
const ROW_H: f32 = 52.;
const ROWS_IN_VIEW: usize = 8;
const LINE_H: f32 = 64.;
/// The failed card keeps at least this height, so the error box has room over the last value.
const FAILED_MIN_H: f32 = 168.;

/// What the cards were read for: the day's query (`to`, none for today) and `/state`'s
/// `widgets` stamp at the time.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Ask {
    pub query: Vec<(&'static str, String)>,
    pub stamp: String,
}

/// The cards' own state: the answer shown (and what it was asked for), the cards built from it,
/// the lists shown in full and the day read off a line.
#[derive(Clone, Debug, Default)]
pub struct State {
    landed: Option<(Ask, Rc<Value>)>,
    built: Option<(Rc<Value>, Option<NaiveDate>, Rc<Vec<Card>>)>,
    open: HashSet<String>,
    /// The widget whose line has its cursor, and the day under it (an index into its line).
    cursor: Option<(String, usize)>,
}

fn query(date: Option<NaiveDate>) -> Vec<(&'static str, String)> {
    date.map(|d| vec![("to", d.format("%Y-%m-%d").to_string())]).unwrap_or_default()
}

/// What the Days page needs read: nothing off the page, or once the cards shown are for this
/// day and stamp.
pub fn wanted(m: &MainWindow) -> Option<Ask> {
    if m.page != crate::app::Page::Days {
        return None;
    }
    let ask = Ask { query: query(m.days.date), stamp: m.state()["widgets"].as_str().unwrap_or_default().to_string() };
    (m.days.widgets.landed.as_ref().map(|(a, _)| a) != Some(&ask)).then_some(ask)
}

/// Takes an answer while the page still shows its day. A failed read keeps the cards shown and
/// asks again on the next refresh.
pub fn land(m: &mut MainWindow, ask: Ask, answer: Result<Value, String>) {
    if m.page != crate::app::Page::Days || ask.query != query(m.days.date) {
        return;
    }
    if let Ok(v) = answer {
        let s = &mut m.days.widgets;
        if s.landed.as_ref().is_some_and(|(a, _)| a.query != ask.query) {
            s.open.clear();
            s.cursor = None;
        }
        s.landed = Some((ask, Rc::new(v)));
    }
}

impl State {
    /// The cards for day `date` (`None`: today), built once per answer; none until that day's answer.
    fn cards(&mut self, date: Option<NaiveDate>) -> Option<Rc<Vec<Card>>> {
        let (ask, v) = self.landed.as_ref()?;
        if ask.query != query(date) {
            return None;
        }
        if let Some((b, d, cards)) = &self.built {
            if Rc::ptr_eq(b, v) && *d == date {
                return Some(cards.clone());
            }
        }
        let today = fmt::local(fmt::now()).date_naive();
        let cards = Rc::new(fmt::arr(v, "widgets").iter().map(|w| Card::of(w, date, today)).collect::<Vec<_>>());
        self.built = Some((v.clone(), date, cards.clone()));
        Some(cards)
    }
}

// ------------------------------------------------------------------ view model

#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub id: String,
    /// The anchor's name for it: its title in lowercase words joined by `-`.
    pub slug: String,
    pub title: String,
    /// The last run's time, and the tip that says when it runs.
    pub at: Option<String>,
    pub at_tip: String,
    pub body: Body,
    /// What it shows, which sets how small and large its card can be.
    pub kind: crate::ui::grid::Kind,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Body {
    /// Nothing to show yet: "No runs on Thu, Nov 19", "Running…".
    Note(String),
    Shown(Shown),
    /// Today's last run failed: the last good result (if any) behind the error.
    Failed { stale: Option<Shown>, status: String, error: String, last_good: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shown {
    pub value: String,
    /// A count's change from the day before: "+2 since yesterday".
    pub change: Option<String>,
    pub goal: Option<String>,
    /// The goal isn't met: the value, goal and border take the needs-you colour.
    pub over: bool,
    pub line: Option<Line>,
    pub bars: Vec<Bar>,
    pub items: Vec<Item>,
}

/// The widget's days ending on the day shown, oldest first.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub values: Vec<Option<f64>>,
    pub dates: Vec<NaiveDate>,
    /// The first day with a value: a widget younger than its window starts its line there.
    pub first: usize,
    /// The chart's top (the bottom is 0).
    pub top: f64,
    pub goal: Option<f64>,
    /// The first day's label (none when the line starts later), and the last's ("Today").
    pub from: Option<String>,
    pub to: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub label: String,
    pub value: String,
    pub share: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Item {
    /// A leading "#123", shown muted before the title.
    pub num: Option<String>,
    pub title: String,
    pub sub: Option<String>,
    pub url: Option<String>,
}

/// "7", "2.5", "1,204".
pub fn num(v: f64) -> String {
    if v.fract().abs() < 1e-9 && v.abs() < 1e15 {
        let n = v as i64;
        let digits = n.unsigned_abs().to_string();
        let mut out = String::new();
        for (k, c) in digits.chars().enumerate() {
            if k > 0 && (digits.len() - k) % 3 == 0 {
                out.push(',');
            }
            out.push(c);
        }
        if n < 0 { format!("-{out}") } else { out }
    } else {
        format!("{v:.1}").trim_end_matches('0').trim_end_matches('.').to_string()
    }
}

/// The anchor name of a title: "PRs I'm reviewing" → "prs-i-m-reviewing".
pub fn slug(title: &str) -> String {
    title.to_lowercase().split(|c: char| !c.is_ascii_alphanumeric()).filter(|w| !w.is_empty()).collect::<Vec<_>>().join("-")
}

fn local(iso: &str) -> Option<DateTime<FixedOffset>> {
    fmt::parse(iso).map(fmt::local)
}

fn clock(iso: &str) -> String {
    local(iso).map(|t| t.format("%-I:%M %p").to_string()).unwrap_or_default()
}

fn day_long(d: NaiveDate) -> String {
    d.format("%a, %b %-d").to_string()
}

fn ymd(v: &Value) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(v.as_str()?, "%Y-%m-%d").ok()
}

/// Whether `v` meets the goal (the board's own rule: under means at most, over means at least).
fn meets(goal: &Value, v: f64) -> bool {
    let g = goal["value"].as_f64().unwrap_or(0.0);
    if goal["direction"] == "over" { v >= g } else { v <= g }
}

impl Card {
    /// Widget `w` from `GET /widgets` as shown on day `date` (`None`: today, `today`).
    pub fn of(w: &Value, date: Option<NaiveDate>, today: NaiveDate) -> Card {
        let id = fmt::s(w, "id").to_string();
        let title = Some(fmt::s(w, "title")).filter(|t| !t.is_empty()).unwrap_or(&id).to_string();
        let every = fmt::s(w, "every");
        let shown_day = date.unwrap_or(today);
        let days = fmt::arr(w, "days");
        let (at, at_tip, body) = match date.filter(|d| *d != today) {
            None => {
                let last = fmt::s(w, "last_run_at");
                let at = (!last.is_empty()).then(|| clock(last));
                let tip = format!("Last run {} · runs every {every}", at.clone().unwrap_or_default());
                let value = w["value"].as_f64();
                let shown = value.map(|v| shown(w, v, days, shown_day, today, true));
                if w["error"].is_string() {
                    let error = fmt::s(w, "error").lines().next().unwrap_or_default().to_string();
                    let next = clock(fmt::s(w, "next_at"));
                    let last_good = match (value, fmt::s(w, "at")) {
                        (Some(v), at) if !at.is_empty() => format!("Last good run {}, {} · next try {next}", good_at(at, today), num(v)),
                        _ => format!("No good run yet · next try {next}"),
                    };
                    let status = format!("Couldn’t run at {}", clock(fmt::s(w, "error_at")));
                    (None, tip, Body::Failed { stale: shown, status, error, last_good })
                } else if let Some(s) = shown {
                    (at, tip, Body::Shown(s))
                } else if w["running"].as_bool() == Some(true) {
                    (None, tip, Body::Note("Running…".into()))
                } else {
                    (None, tip, Body::Note("No runs yet".into()))
                }
            }
            Some(d) => {
                let entry = days.iter().find(|e| ymd(&e["date"]) == Some(d));
                let runs = entry.and_then(|e| e["runs"].as_i64()).unwrap_or(0);
                // The day's last run, from its runs one by one.
                let last = fmt::arr(w, "samples").iter().filter_map(|s| s["at"].as_str()).filter(|at| local(at).is_some_and(|t| t.date_naive() == d)).max_by_key(|at| fmt::parse(at)).map(clock);
                let tip = format!("Last run {}, {} · runs every {every}", day_long(d), last.clone().unwrap_or_default());
                match entry.and_then(|e| e["value"].as_f64()) {
                    _ if runs == 0 => (None, tip, Body::Note(format!("No runs on {}", day_long(d)))),
                    None => (last, tip, Body::Note(format!("No good run on {}", day_long(d)))),
                    // The list or series the answer carries is that day's only when its last good run was that day.
                    Some(v) => {
                        let kept = local(fmt::s(w, "at")).is_some_and(|t| t.date_naive() == d);
                        (last, tip, Body::Shown(shown(w, v, days, d, today, kept)))
                    }
                }
            }
        };
        let kind = crate::ui::grid::Kind::of_show(fmt::s(w, "show"));
        Card { slug: slug(&title), id, title, at, at_tip, body, kind }
    }

    /// The card's border takes the needs-you colour.
    pub fn over(&self) -> bool {
        matches!(&self.body, Body::Shown(s) if s.over)
    }
}

/// The last good run's time: "11:42 AM" today, "Nov 19, 6:02 PM" on another day.
fn good_at(iso: &str, today: NaiveDate) -> String {
    match local(iso) {
        Some(t) if t.date_naive() == today => t.format("%-I:%M %p").to_string(),
        Some(t) => t.format("%b %-d, %-I:%M %p").to_string(),
        None => String::new(),
    }
}

/// Value `v` on `day`, with what goes with it: the goal, the line, and (when `kept`, the answer's
/// own result is that day's) the series and list it kept, whatever it shows: a line can carry a list.
fn shown(w: &Value, v: f64, days: &[Value], day: NaiveDate, today: NaiveDate, kept: bool) -> Shown {
    let show = fmt::s(w, "show");
    let goal = w["goal"].is_object().then(|| &w["goal"]);
    let over = goal.is_some_and(|g| !meets(g, v));
    let goal_text = goal.map(|g| format!("Goal {} {}", if g["direction"] == "over" { "over" } else { "under" }, num(g["value"].as_f64().unwrap_or(0.0))));
    // The days up to the day shown (a past day's answer ends there already).
    let upto: Vec<&Value> = days.iter().filter(|e| ymd(&e["date"]).is_some_and(|d| d <= day)).collect();
    let change = (show == "count")
        .then(|| {
            let prev = upto.iter().rev().find(|e| ymd(&e["date"]).is_some_and(|d| d < day))?;
            let (pd, pv) = (ymd(&prev["date"])?, prev["value"].as_f64()?);
            let since = if day == today && pd == day.pred_opt()? { "yesterday".to_string() } else { pd.format("%b %-d").to_string() };
            let d = v - pv;
            Some(if d.abs() < 1e-9 { format!("Same as {since}") } else { format!("{}{} since {since}", if d > 0. { "+" } else { "−" }, num(d.abs())) })
        })
        .flatten();
    let line = (show == "line").then(|| line(&upto, goal.and_then(|g| g["value"].as_f64()), today)).flatten();
    let bars = if kept {
        let series = fmt::arr(w, "series");
        let max = series.iter().filter_map(|b| b["value"].as_f64()).fold(0.0, f64::max);
        series
            .iter()
            .map(|b| {
                let x = b["value"].as_f64().unwrap_or(0.0);
                Bar { label: fmt::s(b, "label").to_string(), value: num(x), share: if max > 0. { (x / max).clamp(0., 1.) as f32 } else { 0. } }
            })
            .collect()
    } else {
        vec![]
    };
    let items = if kept { fmt::arr(w, "items").iter().map(item).collect() } else { vec![] };
    Shown { value: num(v), change, goal: goal_text, over, line, bars, items }
}

fn line(days: &[&Value], goal: Option<f64>, today: NaiveDate) -> Option<Line> {
    let values: Vec<Option<f64>> = days.iter().map(|e| e["value"].as_f64()).collect();
    let dates: Vec<NaiveDate> = days.iter().filter_map(|e| ymd(&e["date"])).collect();
    let first = values.iter().position(Option::is_some)?;
    if dates.len() != values.len() {
        return None;
    }
    let top = values.iter().flatten().copied().chain(goal).fold(0.0, f64::max) + 1.0;
    let label = |d: NaiveDate| d.format("%b %-d").to_string();
    let last = *dates.last()?;
    Some(Line { from: (first == 0).then(|| label(dates[0])), to: if last == today { "Today".into() } else { label(last) }, values, dates, first, top, goal })
}

fn item(v: &Value) -> Item {
    let full = fmt::s(v, "title").trim();
    let split = full.strip_prefix('#').and_then(|rest| {
        let (n, title) = rest.split_once(' ')?;
        (!n.is_empty() && n.chars().all(|c| c.is_ascii_digit())).then(|| (format!("#{n}"), title.trim().to_string()))
    });
    let (num, title) = match split {
        Some((n, t)) => (Some(n), t),
        None => (None, full.to_string()),
    };
    let opt = |k: &str| Some(fmt::s(v, k).to_string()).filter(|s| !s.is_empty());
    Item { num, title, sub: opt("sub"), url: opt("url") }
}

// ------------------------------------------------------------------ render

/// The widgets on the day shown (id, title and kind), once that day's answer is in.
pub fn listed(m: &mut MainWindow) -> Option<Vec<(String, String, crate::ui::grid::Kind)>> {
    Some(m.days.widgets.cards(m.days.date)?.iter().map(|c| (c.id.clone(), c.title.clone(), c.kind)).collect())
}

/// The widget cards for the day shown, each under its id in the page's layout (`w:<id>`).
pub fn cards(m: &mut MainWindow, t: &Theme, cx: &mut Context<MainWindow>) -> Vec<(String, Div)> {
    let past = m.days.date.is_some();
    let Some(cards) = m.days.widgets.cards(m.days.date) else { return vec![] };
    let s = &m.days.widgets;
    cards
        .iter()
        .map(|c| {
            let cur = s.cursor.as_ref().filter(|(id, _)| *id == c.id).map(|(_, i)| *i);
            (crate::ui::arrange::widget_id(&c.id), card(c, t, if past { "past-day" } else { "days" }, cur, s.open.contains(&c.id), cx))
        })
        .collect()
}

fn anchor(screen: &str, c: &Card, part: &str) -> SharedString {
    if part.is_empty() { format!("{screen}.{}", c.slug).into() } else { format!("{screen}.{}.{part}", c.slug).into() }
}

fn card(c: &Card, t: &Theme, screen: &str, cur: Option<usize>, open: bool, cx: &mut Context<MainWindow>) -> Div {
    let a = |part: &str| anchor(screen, c, part);
    let head = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .child(div().flex_1().min_w_0().truncate().text_size(px(13.5)).font_weight(FontWeight::SEMIBOLD).debug_selector({
            let a = a("title");
            move || a.to_string()
        }).child(c.title.clone()))
        .children(c.at.clone().map(|at| {
            let la = a("last-run");
            div()
                .id(SharedString::from(format!("widget-at-{}", c.id)))
                .flex_none()
                .text_size(px(12.))
                .text_color(t.muted)
                .debug_selector(move || la.to_string())
                .tooltip(kit::tip(c.at_tip.clone()))
                .child(at)
        }));
    let body = match &c.body {
        Body::Note(text) => div().text_size(px(12.)).text_color(t.muted).child(text.clone()),
        Body::Shown(s) => shown_el(c, s, t, screen, cur, open, Some(cx)),
        Body::Failed { stale, status, error, last_good } => failed_el(c, stale.as_ref(), status, error, last_good, t, screen),
    };
    let ca = a("");
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .p(px(14.))
        .bg(t.card)
        .border_1()
        .border_color(if c.over() { t.warn } else { t.border })
        .rounded(px(12.))
        .debug_selector(move || ca.to_string())
        .child(head)
        .child(body)
}

/// The value, goal and the widget's line, bars or list. Without `cx` it draws inert (behind an
/// error): no ids, no hover, nothing to click.
fn shown_el(c: &Card, s: &Shown, t: &Theme, screen: &str, cur: Option<usize>, open: bool, cx: Option<&mut Context<MainWindow>>) -> Div {
    let a = |part: &str| anchor(screen, c, part);
    let va = a("value");
    let value_row = div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap(px(10.))
        .child(div().text_size(px(24.)).font_weight(FontWeight::BOLD).text_color(if s.over { t.warn_text } else { t.text }).debug_selector(move || va.to_string()).child(s.value.clone()))
        .children(s.change.clone().map(|ch| div().text_size(px(12.)).text_color(t.text_2).child(ch)))
        .children(s.goal.clone().map(|g| {
            let ga = a("goal");
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .text_size(px(12.))
                .text_color(if s.over { t.warn_text } else { t.muted })
                .when(s.over, |d| d.font_weight(FontWeight::SEMIBOLD).child("⚠"))
                .child(dash(t.border_2))
                .child(g)
                .debug_selector(move || ga.to_string())
        }));
    let mut out = div().flex().flex_col().gap(px(10.)).min_w_0().child(value_row);
    let live = cx.is_some();
    let mut cx = cx;
    if let Some(l) = &s.line {
        out = out.child(line_el(c, l, s.over, t, a("line"), cur, cx.as_deref_mut()));
    }
    if !s.bars.is_empty() {
        let ba = a("bars");
        let row = a("bars.row");
        // Labels come first: their column is as wide as the widest label (up to 60% of the card),
        // the bars take what is left, and a label still cut shows all of it on hover.
        const ROW_H: f32 = 16.;
        let labels = div().flex().flex_col().gap(px(8.)).flex_none().max_w(relative(0.6)).min_w_0().children(s.bars.iter().enumerate().map(|(i, b)| {
            let cell = div().h(px(ROW_H)).flex().items_center().min_w_0().truncate();
            if live { cell.child(kit::clipped(ElementId::Name(format!("{}.label{i}", a("bars")).into()), b.label.clone())) } else { cell.child(b.label.clone()) }
        }));
        let rows = div().flex().flex_col().gap(px(8.)).flex_1().min_w(px(48.)).children(s.bars.iter().map(|b| {
            let row = row.clone();
            div()
                .h(px(ROW_H))
                .flex()
                .items_center()
                .gap(px(12.))
                .debug_selector(move || row.to_string())
                .child(div().flex_1().h(px(8.)).rounded(px(4.)).bg(t.divider).child(div().h_full().w(relative(b.share)).rounded(px(4.)).bg(t.muted)))
                .child(div().min_w(px(24.)).flex_none().flex().justify_end().child(b.value.clone()))
        }));
        out = out.child(div().flex().gap(px(12.)).text_size(px(12.)).debug_selector(move || ba.to_string()).child(labels).child(rows));
    }
    if !s.items.is_empty() {
        out = out.child(list_el(c, &s.items, t, screen, open && live, cx));
    }
    out
}

/// The 14px dashed swatch that names the goal line.
fn dash(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| {},
        move |b, _, window, _| {
            let y = b.origin.y + b.size.height / 2.;
            let mut p = PathBuilder::stroke(px(1.5)).dash_array(&[px(3.), px(2.)]);
            p.move_to(point(b.origin.x, y));
            p.line_to(point(b.origin.x + b.size.width, y));
            if let Ok(p) = p.build() {
                window.paint_path(p, color);
            }
        },
    )
    .w(px(14.))
    .h(px(4.))
    .flex_none()
}

fn dot(window: &mut Window, c: Point<Pixels>, r: f32, color: Hsla) {
    let mut p = PathBuilder::fill();
    for i in 0..=20 {
        let a = std::f32::consts::TAU * i as f32 / 20.;
        let q = point(c.x + px(r * a.cos()), c.y + px(r * a.sin()));
        if i == 0 {
            p.move_to(q);
        } else {
            p.line_to(q);
        }
    }
    if let Ok(p) = p.build() {
        window.paint_path(p, color);
    }
}

/// The line of the widget's days: ← → read a day, ↩ or a click opens it, Esc clears it.
fn line_el(c: &Card, l: &Line, over: bool, t: &Theme, anchor: SharedString, cur: Option<usize>, cx: Option<&mut Context<MainWindow>>) -> Div {
    let n = l.values.len();
    let (ink, fill, goal_c, end_c, ring) = (t.text, t.text.opacity(0.07), t.border_2, if over { t.warn } else { t.text }, t.card);
    let (values, first, top, goal) = (l.values.clone(), l.first, l.top, l.goal);
    let bounds: Rc<Cell<Option<Bounds<Pixels>>>> = Rc::default();
    let seen = bounds.clone();
    let chart = canvas(
        move |b, _, _| seen.set(Some(b)),
        move |b, _, window, _| {
            let (w, h) = (b.size.width.as_f32(), b.size.height.as_f32());
            let x = |k: usize| b.origin.x + px(if n > 1 { w * k as f32 / (n - 1) as f32 } else { w });
            let y = |v: f64| b.origin.y + px(h * (1. - (v / top) as f32));
            let pts: Vec<Point<Pixels>> = values.iter().enumerate().skip(first).filter_map(|(k, v)| v.map(|v| point(x(k), y(v)))).collect();
            if pts.len() > 1 {
                let mut a = PathBuilder::fill();
                a.move_to(point(pts[0].x, b.origin.y + px(h)));
                for p in &pts {
                    a.line_to(*p);
                }
                a.line_to(point(pts[pts.len() - 1].x, b.origin.y + px(h)));
                if let Ok(a) = a.build() {
                    window.paint_path(a, fill);
                }
                let mut p = PathBuilder::stroke(px(1.5));
                p.move_to(pts[0]);
                for q in &pts[1..] {
                    p.line_to(*q);
                }
                if let Ok(p) = p.build() {
                    window.paint_path(p, ink);
                }
            }
            if let Some(g) = goal {
                let mut p = PathBuilder::stroke(px(1.5)).dash_array(&[px(4.), px(3.)]);
                p.move_to(point(b.origin.x, y(g)));
                p.line_to(point(b.origin.x + px(w), y(g)));
                if let Ok(p) = p.build() {
                    window.paint_path(p, goal_c);
                }
            }
            if let Some(last) = pts.last() {
                dot(window, *last, if over { 4.5 } else { 3.5 }, end_c);
            }
            if let Some(i) = cur.filter(|i| *i < n) {
                let mut p = PathBuilder::stroke(px(1.));
                p.move_to(point(x(i), b.origin.y));
                p.line_to(point(x(i), b.origin.y + px(h)));
                if let Ok(p) = p.build() {
                    window.paint_path(p, goal_c);
                }
                if let Some(v) = values[i] {
                    dot(window, point(x(i), y(v)), 5.5, ring);
                    dot(window, point(x(i), y(v)), 3.5, ink);
                }
            }
        },
    )
    .absolute()
    .inset_0();
    let tip = cur.filter(|i| *i < n).map(|i| {
        let text = format!("{} · {}", l.dates[i].format("%b %-d"), l.values[i].map(num).unwrap_or_else(|| "no runs".into()));
        let at = if n > 1 { i as f32 / (n - 1) as f32 } else { 1. };
        let tip = div().absolute().bottom(px(LINE_H - 8.)).px(px(6.)).py(px(2.)).rounded(px(4.)).bg(t.text).text_color(t.card).text_size(px(12.)).whitespace_nowrap().child(text);
        if at <= 0.5 { tip.left(relative(at)) } else { tip.right(relative(1. - at)) }
    });
    let mut area = div().relative().h(px(LINE_H)).mt(px(12.)).mr(px(4.)).child(chart).children(tip);
    if let Some(cx) = cx {
        let (id, dates) = (c.id.clone(), l.dates.clone());
        let (id2, id3, id4, dates2) = (id.clone(), id.clone(), id.clone(), dates.clone());
        let at = move |pos: Point<Pixels>| -> Option<usize> {
            let b = bounds.get()?;
            let f = ((pos.x - b.origin.x).as_f32() / b.size.width.as_f32()).clamp(0., 1.);
            Some(((f * (n.max(1) - 1) as f32).round() as usize).max(first))
        };
        let at2 = at.clone();
        let area_id = SharedString::from(format!("widget-line-{}", c.id));
        let stateful = focus::stop(t, area.id(area_id))
            .cursor(CursorStyle::Crosshair)
            .on_mouse_move(cx.listener(move |m, e: &MouseMoveEvent, _, cx| {
                if let Some(i) = at(e.position) {
                    let s = &mut m.days.widgets;
                    if s.cursor.as_ref() != Some(&(id.clone(), i)) {
                        s.cursor = Some((id.clone(), i));
                        cx.notify();
                    }
                }
            }))
            .on_hover(cx.listener(move |m, hovered: &bool, _, cx| {
                if !*hovered && m.days.widgets.cursor.as_ref().is_some_and(|(w, _)| *w == id2) {
                    m.days.widgets.cursor = None;
                    cx.notify();
                }
            }))
            .on_key_down(cx.listener(move |m, ev: &KeyDownEvent, _, cx| {
                let s = &mut m.days.widgets;
                let now = s.cursor.as_ref().filter(|(w, _)| *w == id3).map(|(_, i)| *i);
                let next = match ev.keystroke.key.as_str() {
                    "left" => Some(now.unwrap_or(n - 1).saturating_sub(1).max(first)),
                    "right" => Some((now.unwrap_or(n - 1) + 1).min(n - 1)),
                    "escape" if now.is_some() => {
                        s.cursor = None;
                        cx.stop_propagation();
                        cx.notify();
                        return;
                    }
                    _ => None,
                };
                if let Some(i) = next {
                    s.cursor = Some((id3.clone(), i));
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |m, e: &ClickEvent, _, cx| {
                let i = match e {
                    ClickEvent::Mouse(e) => at2(e.down.position),
                    _ => m.days.widgets.cursor.as_ref().filter(|(w, _)| *w == id4).map(|(_, i)| *i),
                };
                if let Some(d) = i.and_then(|i| dates2.get(i)) {
                    m.days.widgets.cursor = None;
                    crate::ui::days::set_date(m, Some(*d), cx);
                }
            }));
        area = div().child(stateful);
    }
    div()
        .flex()
        .flex_col()
        .gap(px(4.))
        .debug_selector(move || anchor.to_string())
        .child(area)
        .child(div().flex().justify_between().text_size(px(12.)).text_color(t.muted).child(l.from.clone().unwrap_or_default()).child(l.to.clone()))
}

fn item_el(t: &Theme, i: &Item, row: SharedString, id: Option<SharedString>, cx: Option<&mut Context<MainWindow>>) -> AnyElement {
    let title = div()
        .truncate()
        .text_size(px(13.))
        .child(div().flex().gap(px(4.)).min_w_0().children(i.num.clone().map(|n| div().flex_none().text_color(t.muted).child(n))).child(div().min_w_0().truncate().child(i.title.clone())));
    let body = div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .py(px(6.))
        .px(px(4.))
        .mx(px(-4.))
        .border_t_1()
        .border_color(t.divider)
        .debug_selector(move || row.to_string())
        .child(title)
        .children(i.sub.clone().map(|s| div().truncate().text_size(px(12.)).text_color(t.muted).child(s)));
    match (id, cx, i.url.clone()) {
        (Some(id), Some(cx), Some(url)) => {
            let name = match &i.num {
                Some(n) => format!("Open {n} {} in the browser", i.title),
                None => format!("Open {} in the browser", i.title),
            };
            focus::stop(t, body.id(id))
                .cursor_pointer()
                .hover(|s| s.bg(t.hover_overlay))
                .tooltip(kit::tip(name))
                .on_click(cx.listener(move |_, _, _, cx| cx.open_url(&url)))
                .into_any_element()
        }
        _ => body.into_any_element(),
    }
}

/// The first rows, then Show all N; shown in full, only the rows in view are drawn.
fn list_el(c: &Card, items: &[Item], t: &Theme, screen: &str, open: bool, mut cx: Option<&mut Context<MainWindow>>) -> Div {
    let (la, row, more) = (anchor(screen, c, "list"), anchor(screen, c, "list.row"), anchor(screen, c, "show-all"));
    let n = items.len();
    let rows: AnyElement = if open && n > LIST_SHOWN && cx.is_some() {
        let (list, tt, row, id) = (items.to_vec(), t.clone(), row.clone(), c.id.clone());
        let cx = cx.as_deref_mut().unwrap();
        uniform_list(
            SharedString::from(format!("widget-list-{}", c.id)),
            n,
            cx.processor(move |_, range: std::ops::Range<usize>, _, cx| {
                range.map(|k| div().h(px(ROW_H)).child(item_el(&tt, &list[k], row.clone(), Some(format!("widget-row-{id}-{k}").into()), Some(cx)))).collect::<Vec<_>>()
            }),
        )
        .h(px(n.min(ROWS_IN_VIEW) as f32 * ROW_H))
        .into_any_element()
    } else {
        let live = cx.is_some();
        div()
            .flex()
            .flex_col()
            .children(items.iter().take(LIST_SHOWN).enumerate().map(|(k, i)| {
                let id = live.then(|| SharedString::from(format!("widget-row-{}-{k}", c.id)));
                div().h(px(ROW_H)).child(item_el(t, i, row.clone(), id, cx.as_deref_mut()))
            }))
            .into_any_element()
    };
    let toggle = (n > LIST_SHOWN).then(|| {
        let label = if open { "Show fewer".to_string() } else { format!("Show all {n}") };
        match cx {
            Some(cx) => {
                let id = c.id.clone();
                kit::link(t, SharedString::from(format!("widget-more-{}", c.id)), label)
                    .text_size(px(12.5))
                    .debug_selector(move || more.to_string())
                    .on_click(cx.listener(move |m, _, _, cx| {
                        let s = &mut m.days.widgets.open;
                        if !s.remove(&id) {
                            s.insert(id.clone());
                        }
                        cx.notify();
                    }))
                    .into_any_element()
            }
            None => div().text_size(px(12.5)).text_color(t.accent).child(label).into_any_element(),
        }
    });
    div().flex().flex_col().debug_selector(move || la.to_string()).child(rows).children(toggle.map(|b| div().pt(px(8.)).child(b)))
}

/// The last good result, blurred and inert, under what went wrong. GPUI has no blur, so the
/// result is laid out once unseen and drawn a few times, faint and a little apart.
fn failed_el(c: &Card, stale: Option<&Shown>, status: &str, error: &str, last_good: &str, t: &Theme, screen: &str) -> Div {
    let e = |part: &str| SharedString::from(format!("widget-error.{}.{part}", c.slug));
    let behind = stale.map(|s| {
        let copy = || shown_el(c, s, t, screen, None, false, None);
        let lv = e("last-value");
        let mut d = div().relative().child(copy().opacity(0.)).debug_selector(move || lv.to_string());
        for (dx, dy) in [(0., 0.), (-3., 0.), (3., 0.), (0., -3.), (0., 3.), (-2., -2.), (2., 2.)] {
            d = d.child(div().absolute().top(px(dy)).left(px(dx)).w_full().opacity(0.13).child(copy()));
        }
        d
    });
    let (sa, ca, la) = (e("status"), e("command"), e("last-good"));
    let card_bg = t.card.opacity(0.9);
    let err_box = div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .w_full()
        .p(px(12.))
        .rounded(px(8.))
        .bg(card_bg)
        .border_1()
        .border_color(t.border)
        .child(div().flex().items_center().gap(px(6.)).text_size(px(13.)).font_weight(FontWeight::SEMIBOLD).text_color(t.down).child("✕").child(status.to_string()).debug_selector(move || sa.to_string()))
        .child(kit::mono(t, error.to_string()).text_size(px(12.)).text_color(t.muted).debug_selector(move || ca.to_string()))
        .child(div().text_size(px(12.)).text_color(t.muted).child(last_good.to_string()).debug_selector(move || la.to_string()));
    div().relative().min_h(px(FAILED_MIN_H)).children(behind).child(div().absolute().inset_0().flex().items_center().child(err_box))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::core::prelude::v1::test;
    use serde_json::json;

    fn d(s: &str) -> NaiveDate {
        NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
    }

    /// Days ending on `end`, one value each (`None`: no runs that day).
    fn days(end: &str, values: &[Option<f64>]) -> Value {
        let end = d(end);
        let n = values.len() as i64;
        json!(values
            .iter()
            .enumerate()
            .map(|(k, v)| {
                let day = end - chrono::Duration::days(n - 1 - k as i64);
                json!({"date": day.format("%Y-%m-%d").to_string(), "value": v, "runs": if v.is_some() { 3 } else { 0 }, "errors": 0})
            })
            .collect::<Vec<_>>())
    }

    fn prs() -> Value {
        let mut vals: Vec<Option<f64>> = vec![Some(3.); 29];
        vals.push(Some(7.));
        json!({
            "id": "prs", "title": "PRs I'm reviewing", "show": "line", "window_days": 30, "every": "15m",
            "goal": {"value": 5.0, "direction": "under", "met": false},
            "value": 7.0, "at": "2026-11-20T13:38:00Z", "last_run_at": "2026-11-20T13:38:00Z", "next_at": "2026-11-20T13:53:00Z",
            "error": null, "error_at": null, "running": false,
            "items": [
                {"title": "#1258 Look up builds by task", "url": "https://github.com/o/r/pull/1258", "sub": "taskboard · 2 h"},
                {"title": "Offline banner", "sub": "mobile"},
                {"title": "#97 Retry a flaky upload"},
                {"title": "Theme tokens"}
            ],
            "days": days("2026-11-20", &vals),
            "samples": [{"at": "2026-11-19T18:02:00Z", "value": 3.0, "error": null}, {"at": "2026-11-19T09:00:00Z", "value": 4.0, "error": null}, {"at": "2026-11-20T13:38:00Z", "value": 7.0, "error": null}]
        })
    }

    #[test]
    fn todays_card_shows_the_value_over_its_goal_the_line_and_the_list() {
        let c = Card::of(&prs(), None, d("2026-11-20"));
        assert_eq!((c.slug.as_str(), c.at.as_deref()), ("prs-i-m-reviewing", Some("1:38 PM")));
        assert_eq!(c.at_tip, "Last run 1:38 PM · runs every 15m");
        assert!(c.over());
        let Body::Shown(s) = &c.body else { panic!("{:?}", c.body) };
        assert_eq!((s.value.as_str(), s.goal.as_deref(), s.change.as_ref()), ("7", Some("Goal under 5"), None));
        let l = s.line.as_ref().unwrap();
        assert_eq!((l.values.len(), l.first, l.top, l.goal), (30, 0, 8.0, Some(5.0)));
        assert_eq!((l.from.as_deref(), l.to.as_str()), (Some("Oct 22"), "Today"));
        assert_eq!(s.items.len(), 4);
        assert_eq!(s.items[0], Item { num: Some("#1258".into()), title: "Look up builds by task".into(), sub: Some("taskboard · 2 h".into()), url: Some("https://github.com/o/r/pull/1258".into()) });
        assert_eq!((s.items[1].num.as_ref(), s.items[1].url.as_ref()), (None, None));
    }

    #[test]
    fn a_met_goal_is_quiet_and_at_the_goal_still_meets_under() {
        let mut w = prs();
        w["value"] = json!(5.0);
        let Body::Shown(s) = Card::of(&w, None, d("2026-11-20")).body else { panic!() };
        assert!(!s.over, "under 5 means at most 5, as the board counts it");
        w["goal"] = json!({"value": 10.0, "direction": "over", "met": false});
        let Body::Shown(s) = Card::of(&w, None, d("2026-11-20")).body else { panic!() };
        assert_eq!((s.over, s.goal.as_deref()), (true, Some("Goal over 10")));
    }

    #[test]
    fn a_young_widget_starts_its_line_at_its_first_run_and_one_run_is_one_dot() {
        let mut w = prs();
        let mut vals = vec![None; 29];
        vals.push(Some(2.));
        w["days"] = days("2026-11-20", &vals);
        w["value"] = json!(2.0);
        let Body::Shown(s) = Card::of(&w, None, d("2026-11-20")).body else { panic!() };
        let l = s.line.unwrap();
        assert_eq!((l.first, l.from), (29, None));
    }

    #[test]
    fn a_failed_run_keeps_the_last_good_result_behind_the_error() {
        let mut w = prs();
        w["error"] = json!("exited 4: gh: not logged in · run gh auth login\nTo get started…");
        w["error_at"] = json!("2026-11-20T14:05:00Z");
        w["last_run_at"] = json!("2026-11-20T14:05:00Z");
        w["at"] = json!("2026-11-20T11:42:00Z");
        w["next_at"] = json!("2026-11-20T14:20:00Z");
        let c = Card::of(&w, None, d("2026-11-20"));
        assert_eq!(c.at, None, "the error says when");
        assert!(!c.over(), "the border stays quiet behind an error");
        let Body::Failed { stale, status, error, last_good } = c.body else { panic!() };
        assert_eq!(status, "Couldn’t run at 2:05 PM");
        assert_eq!(error, "exited 4: gh: not logged in · run gh auth login");
        assert_eq!(last_good, "Last good run 11:42 AM, 7 · next try 2:20 PM");
        assert_eq!(stale.unwrap().value, "7");

        w["value"] = Value::Null;
        w["at"] = Value::Null;
        let Body::Failed { stale, last_good, .. } = Card::of(&w, None, d("2026-11-20")).body else { panic!() };
        assert_eq!((stale, last_good.as_str()), (None, "No good run yet · next try 2:20 PM"));
    }

    #[test]
    fn a_past_day_shows_that_days_value_and_last_run_and_its_own_list_only() {
        let mut w = prs();
        // A past day's answer ends on that day; its last good run kept the list.
        let mut vals: Vec<Option<f64>> = vec![Some(3.); 29];
        vals.push(Some(4.));
        w["days"] = days("2026-11-19", &vals);
        w["value"] = json!(4.0);
        w["at"] = json!("2026-11-19T18:02:00Z");
        w["error"] = json!("exited 1");
        let c = Card::of(&w, Some(d("2026-11-19")), d("2026-11-20"));
        assert_eq!(c.at.as_deref(), Some("6:02 PM"));
        assert_eq!(c.at_tip, "Last run Thu, Nov 19, 6:02 PM · runs every 15m");
        let Body::Shown(s) = &c.body else { panic!("a past day never shows today's error: {:?}", c.body) };
        assert_eq!((s.value.as_str(), s.over), ("4", false));
        assert_eq!(s.line.as_ref().unwrap().to, "Nov 19");
        assert_eq!(s.items.len(), 4);

        w["at"] = json!("2026-11-17T18:02:00Z");
        let Body::Shown(s) = Card::of(&w, Some(d("2026-11-19")), d("2026-11-20")).body else { panic!() };
        assert!(s.items.is_empty(), "an older day's list isn't that day's");
    }

    #[test]
    fn a_day_without_runs_says_so() {
        let mut w = prs();
        let mut vals: Vec<Option<f64>> = vec![Some(3.); 29];
        vals.push(None);
        w["days"] = days("2026-11-19", &vals);
        let c = Card::of(&w, Some(d("2026-11-19")), d("2026-11-20"));
        assert_eq!((c.at, c.body), (None, Body::Note("No runs on Thu, Nov 19".into())));

        let fresh = json!({"id": "new", "title": "", "show": "count", "value": null, "error": null, "running": true, "days": []});
        let c = Card::of(&fresh, None, d("2026-11-20"));
        assert_eq!((c.title.as_str(), c.body), ("new", Body::Note("Running…".into())));
    }

    #[test]
    fn a_count_says_how_it_changed_since_the_day_before() {
        let w = json!({"id": "n", "title": "Open bugs", "show": "count", "value": 9.0, "last_run_at": "2026-11-20T10:00:00Z",
            "days": days("2026-11-20", &[Some(4.), Some(11.), Some(9.)])});
        let Body::Shown(s) = Card::of(&w, None, d("2026-11-20")).body else { panic!() };
        assert_eq!((s.change.as_deref(), s.line.as_ref()), (Some("−2 since yesterday"), None));
        let Body::Shown(s) = Card::of(&json!({"days": days("2026-11-19", &[Some(4.), Some(11.)]), "show": "count", "id": "n"}), Some(d("2026-11-19")), d("2026-11-20")).body else { panic!() };
        assert_eq!(s.change.as_deref(), Some("+7 since Nov 18"));
    }

    #[test]
    fn bars_share_the_longest_and_numbers_read_plainly() {
        let w = json!({"id": "repos", "title": "Open PRs by repo", "show": "bars", "value": 11.0, "at": "2026-11-20T13:30:00Z", "last_run_at": "2026-11-20T13:30:00Z",
            "series": [{"label": "taskboard", "value": 5}, {"label": "midna", "value": 4}, {"label": "gpui-kit", "value": 2}], "days": []});
        let Body::Shown(s) = Card::of(&w, None, d("2026-11-20")).body else { panic!() };
        assert_eq!(s.bars.iter().map(|b| (b.label.as_str(), b.value.as_str(), b.share)).collect::<Vec<_>>(), vec![("taskboard", "5", 1.0), ("midna", "4", 0.8), ("gpui-kit", "2", 0.4)]);
        assert_eq!((num(1204.0), num(2.5), num(-3.0), num(0.26)), ("1,204".into(), "2.5".into(), "-3".into(), "0.3".into()));
    }

    /// Tier 1 of the design check: each card's anchors are drawn, in the spec's reading order,
    /// and a failed run draws the error's anchors.
    #[gpui_kit::test]
    fn the_cards_draw_their_anchors_in_the_designs_order(cx: &mut gpui_kit::TestAppContext) {
        use crate::app::Page;
        use crate::backend::Backend;
        use gpui_kit::{size, VisualTestContext};
        let (w, rec) = crate::parity::window(cx);
        let items = r##"[{"title":"#1 One","url":"https://example.com/1"},{"title":"#2 Two"},{"title":"#3 Three"},{"title":"#4 Four"}]"##;
        let add = |id: &str, title: &str, run: String, show: &str, goal: Value| {
            rec.board().post("widgets", json!({"id": id, "title": title, "run": run, "every": "15m", "show": show, "goal": goal})).unwrap();
            let _ = rec.board().post(&format!("widgets/{id}/run"), json!({}));
        };
        add("prs", "PRs I'm reviewing", format!("echo '{items}'"), "line:30d", json!("under:2"));
        add("bad", "Deploys", "echo nope; exit 1".into(), "count", Value::Null);
        w.update(cx, |m, _, cx| m.go(Page::Days, cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        cx.simulate_resize(size(px(1500.), px(4000.)));
        for _ in 0..2 {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
        let top = |a: &str, cx: &mut VisualTestContext| cx.debug_bounds(Box::leak(a.to_string().into_boxed_str())).unwrap_or_else(|| panic!("{a} is drawn"));
        let order = ["title", "last-run", "value", "goal", "line", "list", "show-all"].map(|k| top(&format!("days.prs-i-m-reviewing.{k}"), cx));
        for k in [2, 3, 4, 5, 6] {
            assert!(order[k].origin.y >= order[k - 1].origin.y, "member {k} reads after the one before it");
        }
        assert!(order[1].origin.x > order[0].origin.x, "the last run time sits right of the title");
        assert!(top("days.prs-i-m-reviewing.list.row", cx).origin.y >= order[5].origin.y);
        // The failed card lands wherever the grid has room first; its own anchors still read in order.
        let failed = top("widget-error.deploys.status", cx);
        assert!(top("widget-error.deploys.command", cx).origin.y >= failed.origin.y);
        top("widget-error.deploys.last-good", cx);
    }
}

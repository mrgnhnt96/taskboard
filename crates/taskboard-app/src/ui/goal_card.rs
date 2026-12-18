//! The hover card of a goal row in the left panel: the goal's full name, what it's doing now, how
//! much is left, its projects and its last update. This file says what the card holds and when it
//! opens and closes; [`super::sidebar`] draws the rows it belongs to.
//!
//! It opens after a short rest on a row, by pointer or by keyboard, and moves at once to the next
//! row. While the pointer heads for the open card, the rows it crosses don't take the card over.
use crate::app::MainWindow;
use crate::fmt::{self, arr, i, opt_s, s};
use crate::theme::Theme;
use crate::ui::a11y::Node;
use crate::ui::stop::{self, Kind};
use crate::ui::{focus, kit, sidebar};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::Value;
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

const WIDTH: f32 = 300.;
/// How long the pointer or the focus rests on a row before its card opens, how long the card
/// stays once the pointer left both, and how long the pointer rests on a row it crosses on the
/// way to the card before that row takes over.
const OPEN_MS: u64 = 300;
const CLOSE_MS: u64 = 300;
const HOLD_MS: u64 = 150;
/// How far above and below the card a path may end and still count as heading for it.
const AIM_SLACK: f32 = 8.;
/// The longest question or task the card quotes.
const QUOTE: usize = 160;

// ------------------------------------------------------------------ what it says

/// How loud a figure or a lead is: yours to move, or failed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Quiet,
    Warn,
    Bad,
}

/// Where a goal stands, for its row and its card.
#[derive(Clone, Debug, PartialEq)]
pub struct Standing {
    /// The status line's bold start: "Asks you", "Stuck on", "Working on", "Next".
    pub lead: String,
    pub tone: Tone,
    /// What follows it: the question, why it failed, or the task.
    pub text: Option<String>,
    /// How many other questions wait beside the one shown.
    pub more: i64,
    /// The goal it waits for.
    pub after: Option<String>,
    pub stuck: bool,
    pub done: i64,
    pub total: i64,
    pub review: i64,
    pub working: i64,
}

impl Standing {
    /// `state` is the board's state, which has the goal's questions and its tasks in review.
    pub fn of(g: &Value, state: &Value) -> Standing {
        let (done, total) = (i(g, "done"), i(g, "total"));
        let review = (arr(g, "prs_open").len() as i64).min((total - done).max(0));
        let working = (i(g, "active") - i(g, "needs")).clamp(0, (total - done - review).max(0));
        let after = crate::ui::goals_page::after_ref(g).or_else(|| arr(g, "after").first().and_then(Value::as_str).filter(|_| opt_s(g, "after_blocker").is_some()).map(str::to_string));
        // A goal that waits for another isn't stuck, unless it has work running.
        let stuck = sidebar::stale(g) && (after.is_none() || working > 0);
        let task = |st: &[&str]| arr(g, "peek").iter().find(|t| st.contains(&s(t, "status"))).map(|t| s(t, "title").to_string());
        let next = || task(&["queued", "blocked", "starting"]);
        let stop = stop::of(g);
        let mut more = 0;
        let (lead, tone, text) = match &stop {
            Some(st) => match st.kind {
                Kind::Answer => {
                    more = (i(g, "needs") - 1).max(0);
                    ("Asks you".into(), Tone::Warn, question(g, state).or_else(|| task(&["needs"])))
                }
                Kind::Failed => ("Failed".into(), Tone::Bad, failure(g, state).or_else(|| task(&["failed"]))),
                Kind::Held => ("Held".into(), Tone::Quiet, Some(match st.wave {
                    Some(n) => format!("Wave {n} starts when you let it go"),
                    None => st.line.clone(),
                })),
                k => (k.word().to_string(), Tone::Warn, Some(st.line.clone())),
            },
            None if stuck => ("Stuck on".into(), Tone::Warn, task(&["working"]).or_else(|| in_review(g, state)).or_else(next)),
            None => match &after {
                Some(a) => (format!("Starts after {a}"), Tone::Quiet, None),
                None if working > 0 => ("Working on".into(), Tone::Quiet, task(&["working"])),
                None if review > 0 => ("In review".into(), Tone::Quiet, in_review(g, state)),
                None => ("Next".into(), Tone::Quiet, next()),
            },
        };
        // A lead that names nothing reads as a cut sentence, so it says the state alone.
        let lead = match (lead.as_str(), &text) {
            ("Stuck on", None) => "Looks stuck".to_string(),
            ("Working on", None) => "Working".to_string(),
            ("Next", None) => "Nothing running".to_string(),
            _ => lead,
        };
        let text = text.filter(|x| !x.trim().is_empty()).map(|x| shorten(&x, QUOTE));
        Standing { lead, tone, text, more, after, stuck, done, total, review, working }
    }

    /// "6 of 21 · 1 in review · 5 working", without a count the status line already names.
    pub fn counts(&self) -> String {
        let named = |lead: &str, n: i64| n == 1 && self.lead == lead && self.text.is_some();
        let mut out = format!("{} of {}", self.done, self.total);
        if self.review > 0 && !named("In review", self.review) {
            out.push_str(&format!(" · {} in review", self.review));
        }
        if self.working > 0 && !named("Working on", self.working) {
            out.push_str(&format!(" · {} working", self.working));
        }
        out
    }

    /// The bar's parts: done, in review, working and left.
    pub fn bar(&self) -> [i64; 4] {
        [self.done, self.review, self.working, (self.total - self.done - self.review - self.working).max(0)]
    }
}

/// The text on one line, cut at a word once it's longer than `max`.
fn shorten(text: &str, max: usize) -> String {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= max {
        return line;
    }
    let cut: String = line.chars().take(max).collect();
    let cut = cut.rsplit_once(' ').map_or(cut.as_str(), |(a, _)| a);
    format!("{}…", cut.trim_end_matches([',', '.', ';', ':', ' ']))
}

/// The goal's cards in one of the state's columns.
fn cards<'a>(g: &Value, state: &'a Value, column: &str) -> impl Iterator<Item = &'a Value> {
    let r = fmt::ref_of(g, "G");
    arr(&state["columns"], column).iter().filter(move |c| s(&c["goal"], "ref") == r)
}

/// The goal's newest open question, worded as on Needs you. A closed or lost terminal doesn't ask.
fn question(g: &Value, state: &Value) -> Option<String> {
    let card = cards(g, state, "needs").filter(|c| !fmt::b(c, "lost") && !fmt::b(c, "closed_by_hand")).max_by_key(|c| s(c, "updated_at"))?;
    // A to-do of yours is called by its name; its question only says to follow the steps.
    if s(card, "needs_reason") == "human" {
        return opt_s(card, "title").map(str::to_string);
    }
    let late = crate::ui::status::wait_line(card).filter(|w| w.0 == crate::ui::status::St::Needs).map(|w| w.1);
    late.or_else(|| opt_s(card, "question").or(opt_s(card, "title")).map(str::to_string))
}

/// Why the goal's newest failed task failed.
fn failure(g: &Value, state: &Value) -> Option<String> {
    let card = cards(g, state, "done").filter(|c| fmt::b(c, "failed")).max_by_key(|c| s(c, "updated_at"))?;
    ["summary", "latest", "title"].iter().find_map(|k| opt_s(card, k).filter(|x| !x.is_empty())).map(str::to_string)
}

/// The task whose PR waits to merge.
fn in_review(g: &Value, state: &Value) -> Option<String> {
    let open = arr(g, "prs_open");
    cards(g, state, "done").find(|c| open.contains(&c["pr"]["num"])).map(|c| s(c, "title").to_string())
}

// ------------------------------------------------------------------ when it shows

/// What the pointer is over.
#[derive(Clone, Debug, Default, PartialEq)]
enum Over {
    #[default]
    Elsewhere,
    Row(String),
    Card,
}

/// Where the rows and the card were last drawn.
#[derive(Default)]
struct Spots {
    rows: Vec<(String, Hitbox)>,
    card: Option<Hitbox>,
}

/// The card that shows and what's about to change it.
#[derive(Default)]
pub struct Live {
    /// The goal whose card shows.
    row: Option<String>,
    /// The goal whose card showed last: where the focus goes back to from its pills.
    from: Option<String>,
    /// The row the pointer rests on while it heads for the open card.
    held: Option<String>,
    /// Opens a card, or hands it to the held row.
    opening: Option<Task<()>>,
    closing: Option<Task<()>>,
    over: Over,
    last: Option<Point<Pixels>>,
    /// The row the keyboard is on, as of the last draw.
    focused: Option<String>,
    /// The rows in the order shown, with their place among the list's children.
    order: Vec<(String, usize)>,
    rows: HashMap<String, FocusHandle>,
    pills: Vec<FocusHandle>,
    pub scroll: ScrollHandle,
    spots: Rc<RefCell<Spots>>,
}

impl Live {
    pub fn shown(&self) -> Option<&str> {
        self.row.as_deref()
    }

    pub fn hide(&mut self) {
        self.row = None;
        self.held = None;
        self.opening = None;
        self.closing = None;
    }

    fn show(&mut self, r: &str) {
        self.hide();
        self.row = Some(r.to_string());
        self.from = self.row.clone();
    }

    /// The row's focus handle: a Tab stop.
    pub fn handle(&mut self, r: &str, cx: &mut App) -> FocusHandle {
        self.rows.entry(r.to_string()).or_insert_with(|| cx.focus_handle().tab_index(0).tab_stop(true)).clone()
    }

    /// The handles of a card's `n` pills. The arrow keys reach them, Tab doesn't.
    fn pills(&mut self, n: usize, cx: &mut App) -> Vec<FocusHandle> {
        while self.pills.len() < n {
            self.pills.push(cx.focus_handle());
        }
        self.pills[..n].to_vec()
    }

    fn on_pill(&self, window: &Window) -> bool {
        self.pills.iter().any(|h| h.is_focused(window))
    }
}

/// Whether a pointer that went from `last` to `at` heads for a card at `card`: its path meets the
/// card's left edge.
fn aiming(last: Point<Pixels>, at: Point<Pixels>, card: Bounds<Pixels>) -> bool {
    if at.x <= last.x || card.left() <= last.x {
        return false;
    }
    let y = last.y + (at.y - last.y) * ((card.left() - last.x) / (at.x - last.x));
    y >= card.top() - px(AIM_SLACK) && y <= card.bottom() + px(AIM_SLACK)
}

fn after(ms: u64, cx: &mut Context<MainWindow>, f: impl FnOnce(&mut MainWindow) + 'static) -> Option<Task<()>> {
    Some(cx.spawn(async move |this, cx| {
        cx.background_executor().timer(Duration::from_millis(ms)).await;
        let _ = this.update(cx, |m, cx| {
            f(m);
            cx.notify();
        });
    }))
}

fn show_after(m: &mut MainWindow, ms: u64, r: String, cx: &mut Context<MainWindow>) {
    m.goal_card.opening = after(ms, cx, move |m| m.goal_card.show(&r));
}

fn hold(m: &mut MainWindow, r: String, cx: &mut Context<MainWindow>) {
    m.goal_card.closing = None;
    m.goal_card.held = Some(r.clone());
    show_after(m, HOLD_MS, r, cx);
}

fn pointer_moved(m: &mut MainWindow, at: Point<Pixels>, over: Over, card: Option<Bounds<Pixels>>, cx: &mut Context<MainWindow>) {
    let c = &mut m.goal_card;
    let aimed = c.row.is_some() && c.last.zip(card).is_some_and(|(last, card)| aiming(last, at, card));
    let moved = c.last != Some(at);
    let entered = c.over != over;
    c.last = Some(at);
    c.over = over.clone();
    if !entered {
        // Still on the row it crosses: each move towards the card starts the rest again.
        if let Some(r) = c.held.clone().filter(|_| moved) {
            if aimed {
                hold(m, r, cx);
            } else {
                c.show(&r);
                cx.notify();
            }
        }
        return;
    }
    if c.held.take().is_some() {
        c.opening = None;
    }
    match over {
        Over::Card => c.closing = None,
        Over::Row(r) if c.row.as_ref() == Some(&r) => c.closing = None,
        Over::Row(r) if aimed => hold(m, r, cx),
        Over::Row(r) if c.row.is_some() => {
            c.show(&r);
            cx.notify();
        }
        Over::Row(r) => show_after(m, OPEN_MS, r, cx),
        Over::Elsewhere if c.row.is_none() => c.opening = None,
        Over::Elsewhere => c.closing = after(CLOSE_MS, cx, |m| m.goal_card.hide()),
    }
}

/// Marks a row (or, without a ref, the card) for the pointer.
pub fn spot(m: &MainWindow, r: Option<String>) -> impl IntoElement {
    let spots = m.goal_card.spots.clone();
    canvas(
        move |bounds, window, _| {
            let hitbox = window.insert_hitbox(bounds, HitboxBehavior::Normal);
            match r {
                Some(r) => spots.borrow_mut().rows.push((r, hitbox)),
                None => spots.borrow_mut().card = Some(hitbox),
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// Follows the pointer over the whole window while the panel shows.
pub fn watch(m: &MainWindow, cx: &mut Context<MainWindow>) -> impl IntoElement {
    let (spots, this) = (m.goal_card.spots.clone(), cx.weak_entity());
    canvas(
        |_, _, _| {},
        move |_, _, window, _| {
            let (on, main) = (spots.clone(), this.clone());
            window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                if phase != DispatchPhase::Capture || e.pressed_button.is_some() {
                    return;
                }
                let (over, card) = {
                    let spots = on.borrow();
                    let over = if spots.card.as_ref().is_some_and(|h| h.is_hovered(window)) {
                        Over::Card
                    } else {
                        spots.rows.iter().find(|(_, h)| h.is_hovered(window)).map_or(Over::Elsewhere, |(r, _)| Over::Row(r.clone()))
                    };
                    (over, spots.card.as_ref().map(|h| h.bounds))
                };
                let _ = main.update(cx, |m, cx| {
                    // A menu or a dialog lies over the list.
                    if m.menu.is_none() && m.modal.is_none() {
                        pointer_moved(m, e.position, over, card, cx);
                    }
                });
            });
            let (on, main) = (spots.clone(), this.clone());
            window.on_mouse_event(move |_: &MouseDownEvent, phase, window, cx| {
                if phase == DispatchPhase::Capture && !on.borrow().card.as_ref().is_some_and(|h| h.is_hovered(window)) {
                    let _ = main.update(cx, put_away);
                }
            });
            let (on, main) = (spots, this.clone());
            window.on_mouse_event(move |_: &ScrollWheelEvent, phase, window, cx| {
                // The rows move under the pointer, away from their card.
                if phase == DispatchPhase::Capture && on.borrow().rows.iter().any(|(_, h)| h.is_hovered(window)) {
                    let _ = main.update(cx, |m, cx| {
                        m.goal_card.over = Over::Elsewhere;
                        put_away(m, cx);
                    });
                }
            });
            window.on_mouse_event(move |_: &MouseExitEvent, phase, _, cx| {
                if phase == DispatchPhase::Capture {
                    let _ = this.update(cx, |m, cx| {
                        m.goal_card.over = Over::Elsewhere;
                        m.goal_card.last = None;
                        put_away(m, cx);
                    });
                }
            });
        },
    )
    .absolute()
    .size_0()
}

/// Closes the card, or one about to open.
fn put_away(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let shown = m.goal_card.row.is_some();
    m.goal_card.hide();
    if shown {
        cx.notify();
    }
}

// ------------------------------------------------------------------ the keyboard

/// Before the rows are drawn: keep to the goals in the list, and follow the focus. A row reached
/// with the keyboard scrolls into view and opens its card; a card that closed under its focused
/// pill gives the focus back to its row, which doesn't open it again.
pub fn sync(m: &mut MainWindow, order: Vec<(String, usize)>, window: &mut Window, cx: &mut Context<MainWindow>) {
    let covered = m.menu.is_some() || m.modal.is_some();
    let main = m.focus.clone();
    let c = &mut m.goal_card;
    *c.spots.borrow_mut() = Spots::default();
    c.rows.retain(|r, _| order.iter().any(|(o, _)| o == r));
    c.order = order;
    if covered || c.row.as_ref().is_some_and(|r| !c.rows.contains_key(r)) {
        c.hide();
    }
    if c.on_pill(window) {
        if c.row.is_none() {
            let back = c.from.clone().and_then(|r| c.rows.get(&r).cloned().map(|h| (r, h)));
            c.focused = back.as_ref().map(|(r, _)| r.clone());
            window.focus(&back.map_or(main, |(_, h)| h), cx);
        }
        return;
    }
    let now = c.rows.iter().find(|(_, h)| h.is_focused(window)).map(|(r, _)| r.clone());
    if now == c.focused {
        return;
    }
    c.focused = now.clone();
    c.hide();
    if let Some(r) = now.filter(|_| window.last_input_was_keyboard() && !covered) {
        reveal(c, &r);
        show_after(m, OPEN_MS, r, cx);
    }
}

/// Scrolls a row into view, clear of the group heading over the list's top.
fn reveal(c: &Live, r: &str) {
    let Some(row) = c.order.iter().find(|(o, _)| o == r).and_then(|(_, ix)| c.scroll.bounds_for_item(*ix)) else { return };
    let (list, mut at) = (c.scroll.bounds(), c.scroll.offset());
    let over = list.top() + px(sidebar::HEAD_H) - (row.top() + at.y);
    let under = row.bottom() + at.y - (list.bottom() - px(8.));
    if over > px(0.) {
        at.y = (at.y + over).min(px(0.));
    } else if under > px(0.) {
        at.y -= under;
    }
    c.scroll.set_offset(at);
}

/// Moves the focus to a row: the one before or after `r`, the first or the last.
fn go_to(m: &mut MainWindow, r: &str, key: &str, window: &mut Window, cx: &mut Context<MainWindow>) {
    let c = &mut m.goal_card;
    let Some(at) = c.order.iter().position(|(o, _)| o == r) else { return };
    let last = c.order.len() - 1;
    let to = match key {
        "up" => at.saturating_sub(1),
        "down" => (at + 1).min(last),
        "home" => 0,
        _ => last,
    };
    if let Some(h) = c.rows.get(&c.order[to].0).cloned() {
        window.focus(&h, cx);
    }
}

/// An arrow key, Home or End on a goal's row with `projects` projects. Whether it was one.
pub fn row_key(m: &mut MainWindow, r: &str, projects: usize, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<MainWindow>) -> bool {
    if e.keystroke.modifiers.modified() || m.menu.is_some() {
        return false;
    }
    match e.keystroke.key.as_str() {
        key @ ("up" | "down" | "home" | "end") => go_to(m, r, key, window, cx),
        "right" => {
            m.goal_card.focused = Some(r.to_string());
            m.goal_card.show(r);
            if let Some(h) = m.goal_card.pills(projects, cx).first() {
                window.focus(h, cx);
            }
        }
        _ => return false,
    }
    cx.notify();
    true
}

fn pill_key(m: &mut MainWindow, n: usize, count: usize, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<MainWindow>) {
    if e.keystroke.modifiers.modified() {
        return;
    }
    let to = match e.keystroke.key.as_str() {
        "left" if n == 0 => {
            leave(m, window, cx);
            return cx.stop_propagation();
        }
        "left" => n - 1,
        "right" => (n + 1).min(count - 1),
        "home" => 0,
        "end" => count - 1,
        key @ ("up" | "down") => {
            let Some(r) = m.goal_card.row.clone() else { return };
            m.goal_card.hide();
            go_to(m, &r, key, window, cx);
            cx.notify();
            return cx.stop_propagation();
        }
        _ => return,
    };
    let h = m.goal_card.pills[to].clone();
    window.focus(&h, cx);
    cx.notify();
    cx.stop_propagation();
}

/// Tab on a pill: back to the card's row. Whether a pill had the focus.
pub fn leave(m: &mut MainWindow, window: &Window, cx: &mut Context<MainWindow>) -> bool {
    let on = m.goal_card.on_pill(window);
    if on {
        put_away(m, cx);
    }
    on
}

/// Esc closes an open card, focused or not. Whether one was open.
pub fn escape(m: &mut MainWindow, cx: &mut Context<MainWindow>) -> bool {
    let open = m.goal_card.row.is_some();
    put_away(m, cx);
    open
}

// ------------------------------------------------------------------ the card

/// The open card of goal `g`, beside the panel and level with the row anchored at `key`.
pub fn render(m: &mut MainWindow, t: &Theme, g: &Value, projects: &[&str], key: &str, panel: f32, cx: &mut Context<MainWindow>) -> Option<AnyElement> {
    let row = kit::anchor_bounds(key)?;
    let v = Standing::of(g, &m.state_rc());
    let name = s(g, "name").to_string();
    let color = match v.tone {
        Tone::Quiet => t.text,
        Tone::Warn => t.warn_fg,
        Tone::Bad => t.down,
    };
    let mut line = v.lead.clone();
    if let Some(x) = &v.text {
        line.push_str(&format!(" · {x}"));
    }
    if v.more > 0 {
        line.push_str(&format!(" · {} more", v.more));
    }
    let bold = HighlightStyle { font_weight: Some(FontWeight::BOLD), color: Some(color), ..Default::default() };
    let status = StyledText::new(line).with_highlights(vec![(0..v.lead.len(), bold)]);
    let mut bar = div().flex().gap(px(2.)).h(px(4.)).mt(px(12.)).rounded(px(2.)).overflow_hidden();
    for (n, c) in v.bar().into_iter().zip([t.up, t.results, t.accent, t.border_2]) {
        if n > 0 {
            bar = bar.child(div().h_full().min_w(px(3.)).flex_grow(n as f32).flex_basis(px(0.)).bg(c));
        }
    }
    let count = projects.len();
    let handles = m.goal_card.pills(count, cx);
    let mut pills = div().flex().flex_1().flex_wrap().min_w_0().gap(px(4.));
    for (n, (p, handle)) in projects.iter().zip(handles).enumerate() {
        let (text, edge, ring, open) = (t.text, t.muted, focus::ring(t), p.to_string());
        pills = pills.child(
            div()
                .id(SharedString::from(format!("goal-card-project-{n}")))
                .debug_selector(|| "active-goals.card.project".into())
                .node(Role::Button, format!("Open project {p}"))
                .track_focus(&handle)
                .focus_visible(move |s| s.shadow(ring))
                .max_w_full()
                .min_h(px(24.))
                .px(px(8.))
                .py(px(2.))
                .rounded_full()
                .border_1()
                .border_color(t.border_2)
                .bg(t.panel_2)
                .truncate()
                .text_color(t.text_2)
                .cursor_pointer()
                .hover(move |s| s.text_color(text).border_color(edge))
                // A click leaves the focus where it was.
                .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                .on_key_down(cx.listener(move |m, e: &KeyDownEvent, window, cx| pill_key(m, n, count, e, window, cx)))
                .on_click(cx.listener(move |m, _, _, cx| {
                    put_away(m, cx);
                    crate::ui::projects::open_for(m, &open, cx)
                }))
                .child(kit::clipped(SharedString::from(format!("goal-card-project-name-{n}")), p.to_string())),
        );
    }
    let when = opt_s(g, "last_update").map(fmt::ago).filter(|a| !a.is_empty()).map(|ago| {
        div()
            .id("goal-card-when")
            .debug_selector(|| "active-goals.card.when".into())
            .node(Role::Label, format!("Updated {ago}"))
            .flex_none()
            .line_height(px(24.))
            .text_color(t.muted)
            .child(crate::ui::home::short_ago(s(g, "last_update")))
    });
    let card = div()
        .id("goal-card")
        .debug_selector(|| "active-goals.card".into())
        .node(Role::Group, name.clone())
        .relative()
        .occlude()
        .flex()
        .flex_col()
        .w(px(WIDTH))
        .p(px(12.))
        .rounded(px(6.))
        .border_1()
        .border_color(t.border_2)
        .bg(t.card)
        .shadow(t.shadow_overlay())
        .text_size(px(12.))
        .line_height(px(18.))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(spot(m, None))
        .child(div().text_size(px(13.)).font_weight(FontWeight::BOLD).text_color(t.text).child(name))
        .child(div().mt(px(4.)).text_color(t.text_2).child(status))
        .child(bar)
        .child(div().mt(px(4.)).text_color(t.muted).child(v.counts()))
        .when(count > 0 || when.is_some(), |d| d.child(div().flex().items_end().gap(px(12.)).mt(px(12.)).child(pills).children(when)));
    Some(kit::popover(point(px(panel + 8.), row.top()), card))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ago(mins: i64) -> String {
        (fmt::now() - chrono::Duration::minutes(mins)).to_rfc3339()
    }

    fn card(g: i64, extra: Value) -> Value {
        let mut c = json!({"goal": {"ref": format!("G{g}")}});
        c.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
        c
    }

    fn line(v: &Standing) -> (&str, Option<&str>, Tone) {
        (v.lead.as_str(), v.text.as_deref(), v.tone)
    }

    #[::core::prelude::v1::test]
    fn a_question_is_the_newest_one_still_open() {
        let g = json!({"id": 5, "done": 2, "total": 7, "needs": 3, "active": 3, "peek": [{"title": "Pick a logo", "status": "needs"}]});
        let ask = |at: &str, q: &str| json!({"status": "needs", "needs_reason": "question", "question": q, "title": "T", "updated_at": at});
        let mut lost = card(5, ask("2026-01-09", "Gone?"));
        lost["lost"] = json!(true);
        let state = json!({"columns": {"needs": [card(5, ask("2026-01-01", "Old?")), card(5, ask("2026-01-03", "Which\n logo?")), card(6, ask("2026-01-08", "Other goal?")), lost]}});
        let v = Standing::of(&g, &state);
        assert_eq!(line(&v), ("Asks you", Some("Which logo?"), Tone::Warn));
        assert_eq!(v.more, 2);
        assert_eq!(v.counts(), "2 of 7");
        // Without its card, the task that asks.
        assert_eq!(Standing::of(&g, &Value::Null).text.as_deref(), Some("Pick a logo"));
        let todo = json!({"columns": {"needs": [card(5, json!({"needs_reason": "human", "question": "Your task: follow its steps", "title": "Make the account"}))]}});
        assert_eq!(Standing::of(&g, &todo).text.as_deref(), Some("Make the account"));
    }

    #[::core::prelude::v1::test]
    fn a_stopped_or_waiting_goal_says_why() {
        let of = |extra: Value, state: &Value| {
            let mut g = json!({"id": 5, "done": 1, "total": 4});
            g.as_object_mut().unwrap().extend(extra.as_object().unwrap().clone());
            Standing::of(&g, state)
        };
        let state = json!({"columns": {"done": [card(5, json!({"failed": true, "title": "Build it", "summary": "The build ran out of disk"}))]}});
        let failed = of(json!({"stop": {"kind": "failed", "wave": 1, "tasks": ["T4"]}}), &state);
        assert_eq!(line(&failed), ("Failed", Some("The build ran out of disk"), Tone::Bad));
        assert_eq!(line(&of(json!({"stop": {"kind": "held", "wave": 2}}), &Value::Null)), ("Held", Some("Wave 2 starts when you let it go"), Tone::Quiet));
        let waits = of(json!({"after": ["G1"], "after_blocker": "Its goal runs after G1 (One)", "last_update": ago(9000)}), &Value::Null);
        assert_eq!(line(&waits), ("Starts after G1", None, Tone::Quiet));
        assert!(!waits.stuck, "it waits on another goal");
        let stuck = of(json!({"active": 1, "last_update": ago(4000), "peek": [{"title": "Build it", "status": "working"}]}), &Value::Null);
        assert_eq!(line(&stuck), ("Stuck on", Some("Build it"), Tone::Warn));
    }

    #[::core::prelude::v1::test]
    fn a_count_the_status_line_names_is_left_out() {
        let peek = json!([{"title": "Build it", "status": "working"}, {"title": "Ship it", "status": "queued"}]);
        let one = Standing::of(&json!({"id": 5, "done": 6, "total": 21, "active": 1, "prs_open": [4], "peek": peek}), &Value::Null);
        assert_eq!(line(&one), ("Working on", Some("Build it"), Tone::Quiet));
        assert_eq!(one.counts(), "6 of 21 · 1 in review");
        assert_eq!(one.bar(), [6, 1, 1, 13]);
        let many = Standing::of(&json!({"id": 5, "done": 6, "total": 21, "active": 5, "peek": peek}), &Value::Null);
        assert_eq!(many.counts(), "6 of 21 · 5 working");
        let state = json!({"columns": {"done": [card(5, json!({"title": "Ship it", "pr": {"num": 4}}))]}});
        let review = Standing::of(&json!({"id": 5, "done": 3, "total": 4, "prs_open": [4]}), &state);
        assert_eq!(line(&review), ("In review", Some("Ship it"), Tone::Quiet));
        assert_eq!(review.counts(), "3 of 4");
        let next = Standing::of(&json!({"id": 5, "done": 3, "total": 5, "peek": [peek[1]]}), &Value::Null);
        assert_eq!(line(&next), ("Next", Some("Ship it"), Tone::Quiet));
    }

    #[::core::prelude::v1::test]
    fn a_long_question_is_cut_at_a_word() {
        assert_eq!(shorten("one  two\nthree", 40), "one two three");
        assert_eq!(shorten("one two, three", 10), "one two…");
    }

    #[::core::prelude::v1::test]
    fn the_pointer_aims_at_the_card_when_its_path_meets_the_near_edge() {
        let at = |x: f32, y: f32| point(px(x), px(y));
        let card = Bounds::new(at(328., 200.), size(px(300.), px(160.)));
        assert!(aiming(at(100., 216.), at(120., 222.), card), "down and right, to the pills");
        assert!(!aiming(at(100., 216.), at(102., 240.), card), "nearly straight down the list");
        assert!(!aiming(at(100., 216.), at(90., 222.), card), "away from it");
        assert!(!aiming(at(100., 216.), at(100., 222.), card));
    }
}

/// The card in a window (kept apart: the kit's `test` would shadow the built-in one).
#[cfg(test)]
mod in_window {
    use super::WIDTH;
    use crate::app::{MainWindow, Page};
    use crate::fmt;
    use gpui_kit::{Modifiers, MouseButton, Pixels, Point, TestAppContext, VisualTestContext, WindowHandle, point, px, size};
    use serde_json::{Value, json};
    use std::rc::Rc;
    use std::time::Duration;

    type Win = WindowHandle<MainWindow>;

    fn draw(cx: &mut VisualTestContext) {
        // Twice: the card hangs off where its row was last drawn.
        for _ in 0..2 {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
        }
    }

    /// Four goals: G4 asks, then G3 (two projects), G2 and G1 in progress.
    fn open(cx: &mut TestAppContext) -> (Win, VisualTestContext) {
        let (w, _rec) = crate::parity::window(cx);
        let mut cx = VisualTestContext::from_window(w.into(), cx);
        cx.simulate_resize(size(px(1440.), px(900.)));
        w.update(&mut cx, |m, _, _| {
            let goal = |id: i64, projects: Value, needs: i64| json!({"id": id, "ref": format!("G{id}"), "name": format!("Goal {id}"), "status": "active", "projects": projects, "done": 1, "total": 4, "active": 1, "needs": needs, "last_update": fmt::now().to_rfc3339()});
            m.data.goals = Rc::new(vec![goal(1, json!(["sip"]), 0), goal(2, json!(["sip"]), 0), goal(3, json!(["purah", "sip"]), 0), goal(4, json!(["sip"]), 1)]);
        })
        .unwrap();
        draw(&mut cx);
        (w, cx)
    }

    fn shown(w: Win, cx: &mut VisualTestContext) -> Option<String> {
        w.update(cx, |m, _, _| m.goal_card.row.clone()).unwrap()
    }

    fn on(w: Win, r: &str, cx: &mut VisualTestContext) -> Point<Pixels> {
        w.update(cx, |m, _, _| m.goal_card.spots.borrow().rows.iter().find(|(o, _)| o == r).expect("the row").1.bounds.center()).unwrap()
    }

    fn go(at: Point<Pixels>, cx: &mut VisualTestContext) {
        cx.simulate_mouse_move(at, None, Modifiers::default());
        draw(cx);
    }

    fn pass(ms: u64, cx: &mut VisualTestContext) {
        cx.executor().advance_clock(Duration::from_millis(ms));
        cx.run_until_parked();
        draw(cx);
    }

    fn focused(w: Win, cx: &mut VisualTestContext) -> (Option<String>, Option<usize>) {
        w.update(cx, |m, window, _| {
            let c = &m.goal_card;
            (c.rows.iter().find(|(_, h)| h.is_focused(window)).map(|(r, _)| r.clone()), c.pills.iter().position(|h| h.is_focused(window)))
        })
        .unwrap()
    }

    #[gpui_kit::test]
    fn the_card_opens_after_a_rest_moves_at_once_and_closes_after_the_pointer_left(cx: &mut TestAppContext) {
        let (w, mut cx) = open(cx);
        let cx = &mut cx;
        assert!(cx.debug_bounds("active-goals.line").is_some(), "a line parts the two groups");
        let (a, b) = (on(w, "G3", cx), on(w, "G2", cx));
        assert_eq!(cx.debug_bounds("active-goals.list.row").unwrap().size.height, px(32.));
        go(a, cx);
        pass(200, cx);
        assert_eq!(shown(w, cx), None);
        pass(120, cx);
        assert_eq!(shown(w, cx).as_deref(), Some("G3"));
        let (card, panel) = (cx.debug_bounds("active-goals.card").expect("the card"), cx.debug_bounds("panel").unwrap());
        assert_eq!((card.left(), card.size.width), (panel.right() + px(8.), px(WIDTH)));
        go(b, cx);
        assert_eq!(shown(w, cx).as_deref(), Some("G2"), "the next row's card replaces it at once");
        go(point(px(900.), px(20.)), cx);
        pass(200, cx);
        assert!(shown(w, cx).is_some());
        pass(120, cx);
        assert_eq!(shown(w, cx), None);
        assert!(cx.debug_bounds("active-goals.card").is_none());
    }

    /// From a row to its pills the pointer crosses the rows under it.
    #[gpui_kit::test]
    fn the_way_to_the_pills_doesnt_swap_the_card(cx: &mut TestAppContext) {
        let (w, mut cx) = open(cx);
        let cx = &mut cx;
        let start = on(w, "G3", cx);
        go(start, cx);
        pass(320, cx);
        let pill = cx.debug_bounds("active-goals.card.project").expect("a pill").center();
        let mut crossed = false;
        for n in 1..=20 {
            let k = n as f32 / 20.;
            go(point(start.x + (pill.x - start.x) * k, start.y + (pill.y - start.y) * k), cx);
            crossed |= w.update(cx, |m, _, _| m.goal_card.held.is_some()).unwrap();
            pass(10, cx);
            assert_eq!(shown(w, cx).as_deref(), Some("G3"), "step {n}");
        }
        assert!(crossed, "it went over another row");
        pass(1000, cx);
        assert_eq!(shown(w, cx).as_deref(), Some("G3"), "it stays while the pointer is on it");
        cx.simulate_click(pill, Modifiers::default());
        draw(cx);
        assert_eq!(shown(w, cx), None);
        w.update(cx, |m, _, _| {
            assert_eq!(m.page, Page::Projects);
            assert!(m.projects.selected.is_some());
        })
        .unwrap();
    }

    #[gpui_kit::test]
    fn resting_on_a_row_on_the_way_takes_the_card(cx: &mut TestAppContext) {
        let (w, mut cx) = open(cx);
        let cx = &mut cx;
        let (a, b) = (on(w, "G3", cx), on(w, "G2", cx));
        go(point(px(20.), a.y), cx);
        pass(320, cx);
        go(point(px(250.), b.y), cx);
        assert_eq!(shown(w, cx).as_deref(), Some("G3"));
        pass(160, cx);
        assert_eq!(shown(w, cx).as_deref(), Some("G2"));
    }

    #[gpui_kit::test]
    fn the_arrow_keys_reach_the_pills_and_come_back(cx: &mut TestAppContext) {
        let (w, mut cx) = open(cx);
        let cx = &mut cx;
        let focus_row = |r: &str, cx: &mut VisualTestContext| {
            let h = w.update(cx, |m, _, cx| m.goal_card.handle(r, cx)).unwrap();
            cx.update(|window, cx| window.focus(&h, cx));
            draw(cx);
        };
        let press = |k: &str, cx: &mut VisualTestContext| {
            cx.simulate_keystrokes(k);
            draw(cx);
        };
        let row = |r: &str| (Some(r.to_string()), None);
        focus_row("G4", cx);
        press("down", cx);
        assert_eq!(focused(w, cx), row("G3"));
        pass(320, cx);
        assert_eq!(shown(w, cx).as_deref(), Some("G3"), "a row reached with the keyboard opens its card");
        press("right", cx);
        assert_eq!(focused(w, cx), (None, Some(0)));
        press("right", cx);
        press("right", cx);
        assert_eq!(focused(w, cx), (None, Some(1)), "it stops at the last");
        press("home", cx);
        for back in ["left", "escape", "tab"] {
            assert_eq!(focused(w, cx), (None, Some(0)));
            press(back, cx);
            assert_eq!(focused(w, cx), row("G3"), "{back} goes back to the row");
            pass(400, cx);
            assert_eq!(shown(w, cx), None, "{back} closes the card, which stays closed");
            press("right", cx);
        }
        press("down", cx);
        assert_eq!((focused(w, cx), shown(w, cx)), (row("G2"), None));
        press("end", cx);
        press("down", cx);
        assert_eq!(focused(w, cx), row("G1"));
        press("home", cx);
        assert_eq!(focused(w, cx), row("G4"));
    }

    #[gpui_kit::test]
    fn escape_a_press_elsewhere_and_a_menu_close_the_card(cx: &mut TestAppContext) {
        let (w, mut cx) = open(cx);
        let cx = &mut cx;
        let (a, away) = (on(w, "G3", cx), point(px(900.), px(20.)));
        let hover = |cx: &mut VisualTestContext| {
            go(away, cx);
            go(a, cx);
            pass(320, cx);
            assert_eq!(shown(w, cx).as_deref(), Some("G3"));
        };
        hover(cx);
        w.update(cx, |m, window, cx| m.escape(window, cx)).unwrap();
        assert_eq!(shown(w, cx), None, "with nothing focused");
        hover(cx);
        cx.simulate_mouse_down(away, MouseButton::Left, Modifiers::default());
        assert_eq!(shown(w, cx), None);
        cx.simulate_mouse_up(away, MouseButton::Left, Modifiers::default());
        hover(cx);
        cx.simulate_mouse_down(a, MouseButton::Right, Modifiers::default());
        draw(cx);
        pass(400, cx);
        assert_eq!(shown(w, cx), None);
        assert!(w.update(cx, |m, _, _| m.menu.is_some()).unwrap());
    }
}

//! Where the Days page's cards sit, and Arrange mode, which moves and resizes them.
//!
//! The layout model is [`crate::ui::grid`]. Here the layout is kept in the app's prefs, packed
//! for the cards the page has today, and drawn: each card at its place on the snap grid. In
//! Arrange a card moves by drag or by Space and the arrows, and resizes by its corner or ⇧ arrows.
//!
//! A built-in card's id is its name (`week`, `waits`); a widget's is `w:<id>`. A widget the saved
//! layout doesn't place lands in the highest free spot.
use crate::app::MainWindow;
use crate::theme::Theme;
use crate::ui::grid::{self, Card, Kind, Metrics, Spec};
use crate::ui::kit;
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};
use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

pub const PREF: &str = "taskboard.days.layout";

pub fn widget_id(id: &str) -> String {
    format!("w:{id}")
}

/// What the owner saved: the grid's two layouts, or (from before the grid) the two columns'
/// card ids, which move over to the grid when read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Saved {
    Columns { main: Vec<String>, rail: Vec<String> },
    /// The 12-column layout, and the 6-column one once the owner arranged at 6 columns.
    Grid { wide: Vec<Card>, narrow: Option<Vec<Card>> },
}

impl Saved {
    /// The layout the owner saved, if any.
    pub fn saved() -> Option<Saved> {
        crate::prefs::get(PREF).and_then(|v| Saved::of_pref(&v))
    }

    pub fn save(&self) {
        crate::prefs::set(PREF, self.pref());
    }

    pub fn of_pref(v: &Value) -> Option<Saved> {
        if v["v"].as_i64() == Some(2) {
            let cards = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(Card::of_json).collect::<Vec<_>>());
            return Some(Saved::Grid { wide: cards("wide")?, narrow: cards("narrow") });
        }
        let ids = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
        Some(Saved::Columns { main: ids("main")?, rail: ids("rail")? })
    }

    pub fn pref(&self) -> Value {
        let cards = |l: &[Card]| l.iter().map(Card::json).collect::<Vec<_>>();
        match self {
            Saved::Columns { main, rail } => json!({"main": main, "rail": rail}),
            Saved::Grid { wide, narrow } => json!({"v": 2, "wide": cards(wide), "narrow": narrow.as_deref().map(cards)}),
        }
    }
}

/// A card's sizes: a built-in's own, a widget's by what it shows.
fn spec(id: &str, kinds: &HashMap<String, Kind>) -> Spec {
    grid::built_in_spec(id).unwrap_or_else(|| Spec::of_kind(kinds.get(id).copied().unwrap_or(Kind::Number)))
}

/// `lay` with only the cards in `ids`, each once; one it misses lands where the page is highest.
/// Then packed.
fn fit(lay: &[Card], ids: &[String], cols: i32, specs: &impl grid::Specs) -> Vec<Card> {
    let mut seen = HashSet::new();
    let mut out: Vec<Card> = lay.iter().filter(|c| ids.contains(&c.id) && seen.insert(c.id.clone())).cloned().collect();
    for id in ids {
        if !seen.contains(id) {
            grid::land(&mut out, id, cols, specs);
        }
    }
    grid::pack(&out, cols, &[], specs)
}

/// The 12-column layout of the cards in `ids`: as saved (an old two-column layout moved over),
/// else the default one.
fn wide_of(saved: Option<&Saved>, ids: &[String], specs: &impl grid::Specs) -> Vec<Card> {
    let lay = match saved {
        None => grid::default_layout(&ids.iter().filter(|i| !grid::is_built_in(i)).cloned().collect::<Vec<_>>(), specs),
        Some(Saved::Columns { main, rail }) => grid::of_columns(main, rail, specs),
        Some(Saved::Grid { wide, .. }) => wide.clone(),
    };
    fit(&lay, ids, grid::WIDE, specs)
}

/// The layout of the cards in `ids` at `cols` columns. At 6 columns: the owner's own 6-column
/// layout, else the one made from the 12-column layout.
pub fn resolve(saved: Option<&Saved>, ids: &[String], cols: i32, specs: &impl grid::Specs) -> Vec<Card> {
    match saved {
        Some(Saved::Grid { narrow: Some(n), .. }) if cols == grid::NARROW => fit(n, ids, cols, specs),
        _ if cols == grid::NARROW => fit(&grid::narrow(&wide_of(saved, ids, specs), specs), ids, cols, specs),
        _ => wide_of(saved, ids, specs),
    }
}

// ------------------------------------------------------------------ Arrange mode

const MORE_MENU: &str = "days-more";
/// What the toast's Undo carries: it puts the layout back in the app, with no call to the board.
pub const UNDO: &str = "local:days-layout";
/// A drag moves the card once the pointer has gone this far.
const DRAG_START: f64 = 4.;
/// Within this far of the cards area's top or bottom edge a drag scrolls it, up to
/// [`EDGE_SPEED`] pixels a frame.
const EDGE: f32 = 48.;
const EDGE_SPEED: f32 = 20.;
/// The card area's sides: the page's padding.
const PAD_X: f32 = 28.;

/// A drag of a card (`resize`: of its corner) under way.
#[derive(Clone, Debug)]
struct Drag {
    id: String,
    resize: bool,
    /// The layout from before the drag: each step starts from it, and Esc goes back to it.
    base: Vec<Card>,
    /// Where the pointer took the card, from its top left (a move) or from the grid's (a resize).
    grab: Point<Pixels>,
    /// The pointer and the grid's top left in the window, as last seen.
    at: Point<Pixels>,
    origin: Point<Pixels>,
    /// The cell the card is over (a move), or the columns and rows it's grown by (a resize).
    target: (i32, i32),
    /// Pixels a frame the cards area scrolls by near its edge (down when positive).
    scroll: f32,
}

/// Arrange mode while it's on.
#[derive(Clone, Debug)]
pub struct Arranging {
    /// Every card the page can show, and their names and kinds.
    ids: Vec<String>,
    names: HashMap<String, String>,
    kinds: HashMap<String, Kind>,
    /// Both layouts as Arrange began: Cancel goes back to them, and Done saves only a change.
    start: (Vec<Card>, Option<Vec<Card>>),
    wide: Vec<Card>,
    /// The owner's own 6-column layout; none while it comes from the wide one.
    narrow: Option<Vec<Card>>,
    /// The columns being arranged, their geometry, and the layout at them.
    pub cols: i32,
    met: Metrics,
    pub work: Vec<Card>,
    /// The card picked up from the keyboard, with the layout from before (for Esc).
    lifted: Option<(String, Vec<Card>)>,
    drag: Option<Drag>,
    press: Option<Point<Pixels>>,
    /// The status line, red at a card's own limit.
    msg: Option<(String, bool)>,
    /// The card showing its size tag, red at its limit.
    tag: Option<(String, bool)>,
}

impl Arranging {
    fn specs(&self) -> impl Fn(&str) -> Spec + use<> {
        let kinds = self.kinds.clone();
        move |id: &str| spec(id, &kinds)
    }

    /// The layout at `cols` from the two kept.
    fn at(&self, cols: i32) -> Vec<Card> {
        let specs = self.specs();
        match &self.narrow {
            _ if cols == grid::WIDE => self.wide.clone(),
            Some(n) => n.clone(),
            None => fit(&grid::narrow(&self.wide, &specs), &self.ids, grid::NARROW, &specs),
        }
    }

    /// A change to the layout being made, kept as the one at its column count.
    fn set(&mut self, lay: Vec<Card>) {
        if self.cols == grid::WIDE {
            self.wide = lay.clone();
        } else {
            self.narrow = Some(lay.clone());
        }
        self.work = lay;
    }

    fn changed(&self) -> bool {
        let same = |a: Option<&Vec<Card>>, b: Option<&Vec<Card>>| match (a, b) {
            (Some(a), Some(b)) => grid::same(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        !grid::same(&self.wide, &self.start.0) || !same(self.narrow.as_ref(), self.start.1.as_ref())
    }

    fn name(&self, id: &str) -> String {
        self.names.get(id).cloned().unwrap_or_else(|| "Widget".into())
    }

    /// The status: "Hours saved · 4 columns × 2 rows · column 9, row 13".
    fn say(&mut self, id: &str, extra: &str) {
        let size = grid::find(&self.work, id).map(grid::size_words).unwrap_or_default();
        let msg = if extra.is_empty() { format!("{} · {size}", self.name(id)) } else { format!("{} · {size} · {extra}", self.name(id)) };
        crate::ui::status::announce(&msg);
        self.msg = Some((msg, false));
    }

    /// The status at a limit: "Hours saved can't get wider than 6 columns".
    fn say_limit(&mut self, id: &str, lim: grid::Limit) {
        let s = self.specs()(id);
        let msg = format!("{} {}", self.name(id), lim.words(&s, self.cols));
        crate::ui::status::announce(&msg);
        self.msg = Some((msg, lim.own()));
        self.tag = Some((id.to_string(), lim.own()));
    }

    fn place(&self, id: &str) -> String {
        grid::find(&self.work, id).map(|c| format!("column {}, row {}", c.x + 1, c.y + 1)).unwrap_or_default()
    }
}

/// The grid's width and its top in the scrolled page, as last painted.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    width: f32,
    top: f32,
}

/// What the toast's Undo puts back: the layout saved before Done or Reset, or Arrange as it was
/// when it was cancelled.
#[derive(Clone, Debug)]
enum Undo {
    Saved(Option<Saved>),
    Cancelled(Box<Arranging>),
}

/// The page's packed layout, kept while what it's packed from stays the same.
type Key = (Option<Saved>, Vec<String>, i32, Vec<(String, Kind)>);

#[derive(Clone, Debug, Default)]
pub struct State {
    pub on: Option<Arranging>,
    undo: Option<Undo>,
    handles: HashMap<String, FocusHandle>,
    more: Option<FocusHandle>,
    /// The page's scroll, and the cards area's in Arrange.
    pub scroll: ScrollHandle,
    pub arrange_scroll: ScrollHandle,
    seen: Rc<Cell<Option<Seen>>>,
    packed: Option<(Key, Rc<Vec<Card>>)>,
}

/// What a dragged card carries: its id. A dragged corner carries a [`Resized`].
pub struct Dragged(pub String);
pub struct Resized(pub String);

/// The drag draws nothing at the pointer: the page draws the card there itself.
struct Ghost;

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A card's name: a built-in card's title, a widget's own.
pub fn name(id: &str, widgets: &[(String, String, Kind)]) -> String {
    let n = match id {
        "week" => "Agent time",
        "timeline" => "Timeline",
        "tasks" => "How long tasks took",
        "finished" => "Done on the day",
        "notes" => "Notable",
        "waits" => "Waiting on you",
        "split" => "Agent time by project",
        "saved" => "Hours saved",
        "done" => "Tasks done",
        "planning" => "Planning, last 30 days",
        "accuracy" => "Agent estimates, last 30 days",
        _ => return id.strip_prefix("w:").and_then(|w| widgets.iter().find(|(i, _, _)| i == w)).map(|(_, t, _)| t.clone()).unwrap_or_else(|| "Widget".into()),
    };
    n.to_string()
}

fn kinds_of(widgets: &[(String, String, Kind)]) -> HashMap<String, Kind> {
    widgets.iter().map(|(i, _, k)| (widget_id(i), *k)).collect()
}

/// The grid's geometry: from the width it was last painted at, else from the window's.
fn metrics(m: &MainWindow, window: &Window) -> Metrics {
    let guess = || (crate::app::room(m, window).as_f32() - crate::ui::sidebar::width_in(m, window) - PAD_X * 2.).max(1.);
    Metrics::of_width(m.days.arrange.seen.get().map_or_else(guess, |s| s.width))
}

fn handle(m: &mut MainWindow, id: &str, cx: &mut Context<MainWindow>) -> FocusHandle {
    m.days.arrange.handles.entry(id.to_string()).or_insert_with(|| cx.focus_handle()).clone()
}

fn more_focus(m: &mut MainWindow, cx: &mut Context<MainWindow>) -> FocusHandle {
    m.days.arrange.more.get_or_insert_with(|| cx.focus_handle()).clone()
}

fn focus_card(m: &mut MainWindow, id: &str, window: &mut Window, cx: &mut Context<MainWindow>) {
    let h = handle(m, id, cx);
    window.focus(&h, cx);
}

pub fn start(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    if m.days.arrange.on.is_some() {
        return;
    }
    let widgets = crate::ui::widgets::listed(m).unwrap_or_default();
    let ids: Vec<String> = grid::built_in_ids().map(String::from).chain(widgets.iter().map(|(i, _, _)| widget_id(i))).collect();
    let kinds = kinds_of(&widgets);
    let specs = |id: &str| spec(id, &kinds);
    let saved = m.days.layout.clone();
    let wide = resolve(saved.as_ref(), &ids, grid::WIDE, &specs);
    let narrow = match &saved {
        Some(Saved::Grid { narrow: Some(n), .. }) => Some(fit(n, &ids, grid::NARROW, &specs)),
        _ => None,
    };
    let met = metrics(m, window);
    let names = ids.iter().map(|id| (id.clone(), name(id, &widgets))).collect();
    let mut a = Arranging {
        ids,
        names,
        kinds: kinds.clone(),
        start: (wide.clone(), narrow.clone()),
        wide,
        narrow,
        cols: met.cols,
        met,
        work: vec![],
        lifted: None,
        drag: None,
        press: None,
        msg: None,
        tag: None,
    };
    a.work = a.at(met.cols);
    let first = grid::reading(&a.work).first().map(|c| c.id.clone());
    m.menu = None;
    m.days.arrange.on = Some(a);
    m.days.arrange.arrange_scroll.set_offset(point(px(0.), px(0.)));
    if let Some(id) = first {
        focus_card(m, &id, window, cx);
    }
    cx.notify();
}

/// Done (`save`) keeps the layouts made, with one Undo, when they changed; Cancel goes back to
/// the ones Arrange began from, with an Undo that picks Arrange up again. Either way focus goes
/// back to the page's ⋯.
pub fn finish(m: &mut MainWindow, save: bool, window: &mut Window, cx: &mut Context<MainWindow>) {
    let Some(a) = m.days.arrange.on.take() else { return };
    if a.drag.is_some() {
        cx.stop_active_drag(window);
    }
    if a.changed() {
        if save {
            let s = Saved::Grid { wide: a.wide.clone(), narrow: a.narrow.clone() };
            s.save();
            m.days.arrange.undo = Some(Undo::Saved(m.days.layout.replace(s)));
            m.toast_undo("Layout saved", UNDO, cx);
        } else {
            m.days.arrange.undo = Some(Undo::Cancelled(Box::new(a)));
            m.toast_undo("Arranging cancelled", UNDO, cx);
        }
    }
    let f = more_focus(m, cx);
    window.focus(&f, cx);
    cx.notify();
}

/// ⌥⌘A: Arrange on, or Done when it's on.
pub fn toggle(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    if m.days.arrange.on.is_some() { finish(m, true, window, cx) } else { start(m, window, cx) }
}

/// The toast's Undo: the layout saved before the last Done or Reset, or Arrange as it was cancelled.
pub fn undo(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    match m.days.arrange.undo.take() {
        Some(Undo::Saved(before)) => {
            match &before {
                Some(l) => l.save(),
                None => crate::prefs::remove(PREF),
            }
            m.days.layout = before;
            m.toast("Undone: Arrange cards", false, cx);
        }
        Some(Undo::Cancelled(a)) => {
            let mut a = *a;
            a.drag = None;
            a.lifted = None;
            a.press = None;
            a.msg = None;
            m.days.arrange.on = Some(a);
            cx.notify();
        }
        None => {}
    }
}

/// Esc: a drag or a picked-up card goes back where it was; with neither, Arrange is cancelled.
pub fn escape(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) -> bool {
    if m.page != crate::app::Page::Days {
        return false;
    }
    let Some(a) = m.days.arrange.on.as_mut() else { return false };
    let back = if let Some(d) = a.drag.take() {
        cx.stop_active_drag(window);
        Some((d.id, d.base))
    } else {
        a.lifted.take()
    };
    let Some((id, before)) = back else {
        finish(m, false, window, cx);
        return true;
    };
    a.set(before);
    a.tag = None;
    a.say(&id, "put back");
    focus_card(m, &id, window, cx);
    cx.notify();
    true
}

/// Reset layout in Arrange: the default layout, at both column counts.
fn reset(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    let specs = a.specs();
    let widgets: Vec<String> = a.ids.iter().filter(|i| !grid::is_built_in(i)).cloned().collect();
    a.wide = fit(&grid::default_layout(&widgets, &specs), &a.ids, grid::WIDE, &specs);
    a.narrow = None;
    a.work = a.at(a.cols);
    a.lifted = None;
    a.tag = None;
    a.msg = None;
    cx.notify();
}

/// Reset layout from the ⋯ menu: the saved layout goes, with Undo.
fn reset_saved(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    m.menu = None;
    if m.days.layout.is_some() {
        crate::prefs::remove(PREF);
        m.days.arrange.undo = Some(Undo::Saved(m.days.layout.take()));
        m.toast_undo("Layout reset", UNDO, cx);
    }
    cx.notify();
}

/// "Match wide layout" at 6 columns: the 6-column layout made again from the 12-column one.
fn match_wide(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    a.narrow = None;
    a.work = a.at(a.cols);
    a.lifted = None;
    a.msg = None;
    cx.notify();
}

/// Space or Return (or a click): pick the card up, or drop the one picked up.
fn lift(m: &mut MainWindow, id: &str, window: &mut Window, cx: &mut Context<MainWindow>) {
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    a.drag = None;
    if a.lifted.as_ref().is_some_and(|(l, _)| l == id) {
        a.lifted = None;
        a.say(id, "dropped");
    } else {
        a.lifted = Some((id.to_string(), a.work.clone()));
        let at = format!("lifted at {}", a.place(id));
        a.say(id, &at);
    }
    focus_card(m, id, window, cx);
    cx.notify();
}

fn key(m: &mut MainWindow, id: &str, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<MainWindow>) {
    let mods = e.keystroke.modifiers;
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    let k = e.keystroke.key.as_str();
    // Space or Return picks up or drops on the press, not on the release as a click would.
    if !mods.modified() && matches!(k, "space" | "enter") {
        cx.stop_propagation();
        window.prevent_default();
        lift(m, id, window, cx);
        return;
    }
    let (dx, dy) = match k {
        "left" => (-1, 0),
        "right" => (1, 0),
        "up" => (0, -1),
        "down" => (0, 1),
        _ => return,
    };
    let shift = mods.shift && !(mods.control || mods.alt || mods.platform || mods.function);
    if mods.modified() && !shift {
        return;
    }
    cx.stop_propagation();
    let specs = a.specs();
    if shift {
        let (lay, lim) = grid::resize_by(&a.work, id, dx, dy, a.cols, &specs);
        a.set(lay);
        match lim {
            Some(l) => a.say_limit(id, l),
            None => {
                a.tag = Some((id.to_string(), false));
                a.say(id, "");
            }
        }
    } else if a.lifted.as_ref().is_some_and(|(l, _)| l == id) {
        match grid::move_by(&a.work, id, dx, dy, a.cols, &specs) {
            Ok(lay) => {
                a.set(lay);
                let at = a.place(id);
                a.say(id, &at);
            }
            Err(s) => a.say(id, s.words()),
        }
    } else {
        a.say(id, "press Space to pick it up and move it");
    }
    cx.notify();
}

/// A drag over the page: past the first few pixels the card moves to the cell under it (or its
/// corner resizes it), and the page reflows around it.
fn drag_move(m: &mut MainWindow, id: &str, resize: bool, pos: Point<Pixels>, origin: Point<Pixels>, cx: &mut Context<MainWindow>) {
    let view = m.days.arrange.arrange_scroll.bounds();
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    if a.drag.as_ref().is_none_or(|d| d.id != id) {
        let press = a.press.unwrap_or(pos);
        if (pos - press).magnitude() < DRAG_START {
            return;
        }
        let Some(c) = grid::find(&a.work, id) else { return };
        let corner = point(px(a.met.left(c.x)), px(Metrics::top(c.y)));
        let at_press = press - origin;
        let (grab, target) = if resize { (at_press, (0, 0)) } else { (at_press - corner, (c.x, c.y)) };
        a.drag = Some(Drag { id: id.to_string(), resize, base: a.work.clone(), grab, at: pos, origin, target, scroll: 0. });
        a.lifted = None;
    }
    let Some(d) = a.drag.as_mut() else { return };
    d.at = pos;
    d.origin = origin;
    // Near the cards area's top or bottom edge the page scrolls, faster nearer the edge.
    let (top, bottom) = (view.top().as_f32(), view.bottom().as_f32());
    let y = pos.y.as_f32();
    d.scroll = if view.size.height <= px(EDGE * 3.) {
        0.
    } else if y < top + EDGE {
        -EDGE_SPEED * ((top + EDGE - y) / EDGE).min(1.)
    } else if y > bottom - EDGE {
        EDGE_SPEED * ((y - bottom + EDGE) / EDGE).min(1.)
    } else {
        0.
    };
    retarget(a);
    cx.notify();
}

/// The drag's card at the cell its pointer is over, or its size by the steps its corner went.
fn retarget(a: &mut Arranging) {
    let Some(d) = a.drag.clone() else { return };
    let specs = a.specs();
    let p = d.at - d.origin - d.grab;
    if d.resize {
        let steps = a.met.steps(p.x.as_f32(), p.y.as_f32());
        if steps == d.target {
            return;
        }
        let (lay, lim) = grid::resize_by(&d.base, &d.id, steps.0, steps.1, a.cols, &specs);
        a.set(lay);
        match lim {
            Some(l) => a.say_limit(&d.id, l),
            None => {
                a.tag = Some((d.id.clone(), false));
                a.say(&d.id, "");
            }
        }
        a.drag.as_mut().unwrap().target = steps;
    } else {
        let Some(c) = grid::find(&d.base, &d.id) else { return };
        let (x, y) = a.met.cell(p.x.as_f32(), p.y.as_f32());
        let to = (x.clamp(0, (a.cols - c.w).max(0)), y);
        if to == d.target {
            return;
        }
        a.set(grid::move_to(&d.base, &d.id, to.0, to.1, a.cols, &[], &specs));
        let at = a.place(&d.id);
        a.say(&d.id, &at);
        a.drag.as_mut().unwrap().target = to;
    }
}

/// The drop: the card stays where the drag left it and takes focus.
pub fn dropped(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    a.press = None;
    let Some(d) = a.drag.take() else { return };
    a.tag = None;
    a.say(&d.id, "dropped");
    focus_card(m, &d.id, window, cx);
    cx.notify();
}

/// The page with both drops: a card or a corner let go anywhere on it.
pub fn drops(el: Stateful<Div>, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    el.on_drop(cx.listener(|m, _: &Dragged, window, cx| dropped(m, window, cx))).on_drop(cx.listener(|m, _: &Resized, window, cx| dropped(m, window, cx)))
}

/// The page's ⋯, after the Day and Week tabs.
pub fn more_button(m: &mut MainWindow, t: &Theme, cx: &mut Context<MainWindow>) -> AnyElement {
    let f = more_focus(m, cx);
    kit::icon_btn(t, "days-more", "⋯")
        .track_focus(&f)
        .relative()
        .child(kit::anchor(MORE_MENU))
        .tooltip(kit::tip("More"))
        .on_click(cx.listener(|m, e: &ClickEvent, _, cx| m.toggle_menu(MORE_MENU, e.position(), cx)))
        .into_any_element()
}

pub fn more_menu(m: &MainWindow, t: &Theme, cx: &mut Context<MainWindow>) -> Option<AnyElement> {
    let at = m.menu_open(MORE_MENU)?;
    let arrange = kit::menu_item(t, "days-arrange", "Arrange cards", false)
        .child(div().flex_1())
        .child(div().font_family(t.mono_font.clone()).text_size(px(12.)).text_color(t.muted).child(crate::app::ARRANGE_KEY.1))
        .on_click(cx.listener(|m, _, window, cx| start(m, window, cx)));
    let reset = kit::menu_item(t, "days-reset", "Reset layout", false)
        .when(m.days.layout.is_none(), kit::disabled)
        .on_click(cx.listener(|m, _, _, cx| reset_saved(m, cx)));
    let menu = kit::menu_box(t, 220.).id("days-more-menu").on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(arrange).child(reset);
    Some(kit::menu_under(MORE_MENU, kit::Align::Right, at, menu))
}

/// The bar in place of the day's controls: the column count, Match wide layout (at 6 columns),
/// the status, Reset layout, Cancel and Done.
pub fn bar(m: &MainWindow, t: &Theme, cx: &mut Context<MainWindow>) -> Div {
    let Some(a) = m.days.arrange.on.as_ref() else { return div() };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .min_h(px(48.))
        .py(px(8.))
        .pr(px(8.))
        .pl(px(16.))
        .rounded(px(12.))
        .bg(t.col)
        .border_1()
        .border_color(t.border)
        .text_size(px(13.))
        .child(div().flex_none().font_weight(FontWeight::BOLD).child("Arranging cards"))
        .child(div().flex_none().text_color(t.text_2).debug_selector(|| "arrange-cols".into()).child(format!("{} columns", a.cols)))
        .when(a.cols == grid::NARROW, |d| {
            d.child(kit::button(t, "arrange-match", "Match wide layout", kit::Kind::Quiet, kit::Size::Regular).on_click(cx.listener(|m, _, _, cx| match_wide(m, cx))))
        })
        .children(a.msg.clone().map(|(s, red)| div().min_w_0().truncate().text_color(if red { t.warn_text } else { t.text_2 }).debug_selector(|| "arrange-msg".into()).child(s)))
        .child(div().flex_1())
        .child(kit::button(t, "arrange-reset", "Reset layout", kit::Kind::Quiet, kit::Size::Regular).on_click(cx.listener(|m, _, _, cx| reset(m, cx))))
        .child(kit::btn(t, "arrange-cancel", "Cancel").tooltip(kit::tip("Cancel  Esc")).on_click(cx.listener(|m, _, window, cx| finish(m, false, window, cx))))
        .child(kit::btn_primary(t, "arrange-done", "Done").tooltip(kit::tip(format!("Done  {}", crate::app::ARRANGE_KEY.1))).on_click(cx.listener(|m, _, window, cx| finish(m, true, window, cx))))
}

/// A card's box on the grid.
fn place(met: &Metrics, c: &Card) -> Div {
    div().absolute().left(px(met.left(c.x))).top(px(Metrics::top(c.y))).w(px(met.width(c.w))).h(px(Metrics::height(c.h)))
}

/// Notes the grid's width (and, given the page's scroll, its top in the page) as painted, and
/// draws again when they differ from the ones the cards were placed by.
fn measure(seen: Rc<Cell<Option<Seen>>>, used: Option<Seen>, scroll: Option<ScrollHandle>) -> impl IntoElement {
    canvas(
        move |b, window, _| {
            let top = scroll.as_ref().map_or(0., |s| (b.origin.y - s.bounds().origin.y - s.offset().y).as_f32());
            let now = Seen { width: b.size.width.as_f32(), top };
            seen.set(Some(now));
            let moved = used.is_none_or(|u| (u.width - now.width).abs() > 0.5 || (scroll.is_some() && (u.top - now.top).abs() > 0.5));
            if moved {
                window.request_animation_frame();
            }
        },
        |_, _, _, _| {},
    )
    .absolute()
    .top_0()
    .left_0()
    .size_full()
}

/// The cards in `ids` on the snap grid, each made by `make` (none: a card with nothing to show).
/// Outside Arrange only the cards in and near the view are made; in Arrange every card is, each
/// with a grip and a resize corner.
pub fn grid(
    m: &mut MainWindow,
    t: &Theme,
    ids: &[String],
    mut make: impl FnMut(&str, &mut Context<MainWindow>) -> Option<Div>,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let met = metrics(m, window);
    let seen = m.days.arrange.seen.clone();
    if m.days.arrange.on.is_some() {
        return arrange_grid(m, t, met, &mut make, window, cx);
    }
    let widgets = crate::ui::widgets::listed(m).unwrap_or_default();
    let kinds = kinds_of(&widgets);
    let mut kv: Vec<(String, Kind)> = kinds.iter().map(|(k, v)| (k.clone(), *v)).collect();
    kv.sort_by(|a, b| a.0.cmp(&b.0));
    let key: Key = (m.days.layout.clone(), ids.to_vec(), met.cols, kv);
    let lay = match &m.days.arrange.packed {
        Some((k, l)) if *k == key => l.clone(),
        _ => {
            let specs = |id: &str| spec(id, &kinds);
            let l = Rc::new(resolve(m.days.layout.as_ref(), ids, met.cols, &specs));
            m.days.arrange.packed = Some((key, l.clone()));
            l
        }
    };
    // The cards in view, with a view's height more above and below.
    let scroll = m.days.arrange.scroll.clone();
    let used = seen.get();
    let view_h = scroll.bounds().size.height.as_f32();
    let span = used.filter(|_| view_h > 0.).map(|s| {
        let top = -scroll.offset().y.as_f32() - s.top;
        (top - view_h, top + view_h * 2.)
    });
    let cards: Vec<Div> = lay
        .iter()
        .filter(|c| span.is_none_or(|(a, b)| Metrics::top(c.y) < b && Metrics::top(c.y) + Metrics::height(c.h) > a))
        .filter_map(|c| make(&c.id, cx).map(|el| place(&met, c).child(el.size_full().overflow_hidden())))
        .collect();
    div()
        .relative()
        .w_full()
        .max_w(px(grid::MAX_W))
        .h(px(Metrics::height(grid::bottom(&lay))))
        .debug_selector(|| "days-grid".into())
        .child(measure(seen, used, Some(scroll)))
        .children(cards)
        .into_any_element()
}

fn arrange_grid(
    m: &mut MainWindow,
    t: &Theme,
    met: Metrics,
    make: &mut impl FnMut(&str, &mut Context<MainWindow>) -> Option<Div>,
    window: &mut Window,
    cx: &mut Context<MainWindow>,
) -> AnyElement {
    let seen = m.days.arrange.seen.clone();
    let used = seen.get();
    let scroll = m.days.arrange.arrange_scroll.clone();
    let active = cx.has_active_drag();
    let Some(a) = m.days.arrange.on.as_mut() else { return div().into_any_element() };
    a.met = met;
    // Past 840px either way the layout being made is the one at the new column count.
    if a.cols != met.cols {
        a.cols = met.cols;
        a.work = a.at(met.cols);
        a.lifted = None;
        a.drag = None;
        a.tag = None;
        a.msg = None;
    }
    // A drag let go off the page ends where it was.
    if a.drag.is_some() && !active {
        a.drag = None;
        a.tag = None;
    }
    // Near the edge, the page scrolls a step each frame and the card follows.
    if let Some(speed) = a.drag.as_ref().map(|d| d.scroll).filter(|s| *s != 0.) {
        let off = scroll.offset();
        let max = scroll.max_offset().y.as_f32();
        let y = (off.y.as_f32() - speed).clamp(-max, 0.);
        let moved = y - off.y.as_f32();
        if moved != 0. {
            scroll.set_offset(point(off.x, px(y)));
            if let Some(d) = a.drag.as_mut() {
                d.origin.y += px(moved);
            }
            retarget(a);
            cx.on_next_frame(window, |_, _, cx| cx.notify());
        }
    }
    let a = a.clone();
    let mut cards: Vec<AnyElement> = vec![];
    let mut ghost = None;
    for c in grid::reading(&a.work) {
        let content = make(&c.id, cx).unwrap_or_else(|| empty_card(t, &a.name(&c.id)));
        let dragging = a.drag.as_ref().filter(|d| d.id == c.id && !d.resize);
        if let Some(d) = dragging {
            // The slot where it lands; the card itself is at the pointer.
            cards.push(place(&met, &c).rounded(px(12.)).border_2().border_dashed().border_color(t.control_line).into_any_element());
            let at = d.at - d.origin - d.grab;
            ghost = Some(
                div()
                    .absolute()
                    .left(at.x)
                    .top(at.y)
                    .w(px(met.width(c.w)))
                    .h(px(Metrics::height(c.h)))
                    .rounded(px(12.))
                    .shadow(t.shadow_overlay())
                    .child(content.size_full().overflow_hidden())
                    .child(div().absolute().top_0().left_0().size_full().rounded(px(12.)).border_2().border_color(t.text))
                    .into_any_element(),
            );
            continue;
        }
        let f = handle(m, &c.id, cx);
        cards.push(arrange_card(t, &a, &met, &c, content, f, cx));
    }
    div()
        .id("arrange-grid")
        .relative()
        .w_full()
        .max_w(px(grid::MAX_W))
        .h(px(Metrics::height(grid::bottom(&a.work))))
        .debug_selector(|| "arrange-grid".into())
        .child(measure(seen, used, None))
        .children(cards)
        .children(ghost)
        .on_drag_move::<Dragged>(cx.listener(|m, e: &DragMoveEvent<Dragged>, _, cx| {
            let id = e.drag(cx).0.clone();
            drag_move(m, &id, false, e.event.position, e.bounds.origin, cx)
        }))
        .on_drag_move::<Resized>(cx.listener(|m, e: &DragMoveEvent<Resized>, _, cx| {
            let id = e.drag(cx).0.clone();
            drag_move(m, &id, true, e.event.position, e.bounds.origin, cx)
        }))
        .into_any_element()
}

/// A built-in card with nothing to show today, in Arrange: its place, with its name.
fn empty_card(t: &Theme, name: &str) -> Div {
    div()
        .flex()
        .flex_col()
        .p(px(14.))
        .bg(t.card)
        .border_1()
        .border_color(t.border)
        .rounded(px(12.))
        .text_size(px(13.5))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(t.text_2)
        .child(name.to_string())
}

/// A card in Arrange: its body at full contrast, under a Tab stop that takes the keys and the
/// drag, with a grip, a resize corner and (while sized or at a limit) a W × H tag.
fn arrange_card(t: &Theme, a: &Arranging, met: &Metrics, c: &Card, content: Div, f: FocusHandle, cx: &mut Context<MainWindow>) -> AnyElement {
    let id = c.id.clone();
    let lifted = a.lifted.as_ref().is_some_and(|(l, _)| *l == id);
    let resizing = a.drag.as_ref().is_some_and(|d| d.id == id && d.resize);
    let tag = a.tag.as_ref().filter(|(i, _)| *i == id).map(|(_, red)| *red).or((lifted || resizing).then_some(false));
    let edge = match tag {
        Some(true) => Some(t.warn),
        _ if lifted || resizing => Some(t.text),
        _ => None,
    };
    let sel = format!("arrange-{id}");
    let (lift_id, key_id, drag_id, corner_id) = (id.clone(), id.clone(), id.clone(), id.clone());
    let corner = div()
        .id(SharedString::from(format!("arrange-corner-{id}")))
        .absolute()
        .right(px(4.))
        .bottom(px(4.))
        .size(px(24.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(6.))
        .cursor(CursorStyle::ResizeUpLeftDownRight)
        .child(corner_mark(t.text_2))
        .on_mouse_down(MouseButton::Left, cx.listener(|m, e: &MouseDownEvent, _, cx| {
            cx.stop_propagation();
            if let Some(a) = m.days.arrange.on.as_mut() {
                a.press = Some(e.position);
            }
        }))
        .on_drag(Resized(corner_id), |_, _, _, cx| cx.new(|_| Ghost));
    // A shadow on this see-through layer would paint over the card, so the focus ring is an edge.
    let ring = t.accent;
    let overlay = div()
        .id(SharedString::from(sel.clone()))
        .track_focus(&f)
        .tab_index(0)
        .absolute()
        .top_0()
        .left_0()
        .size_full()
        .rounded(px(12.))
        .border_2()
        .border_color(edge.unwrap_or(transparent_black()))
        .focus_visible(move |s| s.border_color(ring))
        .cursor(if lifted { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
        .debug_selector(move || sel.clone())
        .child(div().absolute().top(px(8.)).right(px(8.)).p(px(4.)).rounded(px(6.)).bg(t.card).child(grip(t.text_2)))
        .children(tag.map(|red| {
            div()
                .absolute()
                .right(px(32.))
                .bottom(px(8.))
                .px(px(8.))
                .py(px(2.))
                .rounded(px(6.))
                .bg(if red { t.warn } else { t.accent })
                .text_color(t.on_accent)
                .text_size(px(12.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(format!("{} × {}", c.w, c.h))
        }))
        .child(corner)
        .on_mouse_down(MouseButton::Left, cx.listener(|m, e: &MouseDownEvent, _, _| {
            if let Some(a) = m.days.arrange.on.as_mut() {
                a.press = Some(e.position);
            }
        }))
        .on_click(cx.listener(move |m, e: &ClickEvent, window, cx| {
            if !matches!(e, ClickEvent::Keyboard(_)) {
                lift(m, &lift_id, window, cx)
            }
        }))
        .on_key_down(cx.listener(move |m, e: &KeyDownEvent, window, cx| key(m, &key_id, e, window, cx)))
        .on_drag(Dragged(drag_id), |_, _, _, cx| cx.new(|_| Ghost));
    place(met, c).rounded(px(12.)).when(lifted, |d| d.shadow(t.shadow_overlay())).child(content.size_full().overflow_hidden()).child(overlay).into_any_element()
}

/// Six dots, two across and three down, in a 16px square.
fn grip(color: Hsla) -> impl IntoElement {
    dots(color, 16., &[(6., 4.), (10., 4.), (6., 8.), (10., 8.), (6., 12.), (10., 12.)])
}

/// The resize corner's mark: six dots in a stair down to the bottom right of a 12px square.
fn corner_mark(color: Hsla) -> impl IntoElement {
    dots(color, 12., &[(10., 2.), (10., 6.), (6., 6.), (10., 10.), (6., 10.), (2., 10.)])
}

fn dots(color: Hsla, side: f32, at: &'static [(f32, f32)]) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        for (x, y) in at {
            let c = point(b.origin.x + px(*x), b.origin.y + px(*y));
            let r = px(0.9);
            window.paint_quad(fill(Bounds::new(point(c.x - r, c.y - r), size(r * 2., r * 2.)), color).corner_radii(r));
        }
    })
    .flex_none()
    .w(px(side))
    .h(px(side))
}

#[cfg(test)]
mod tests {
    use super::{PREF, Saved, fit, resolve, spec};
    use crate::ui::grid::{self, Card, Kind};
    use serde_json::json;
    use std::collections::HashMap;

    fn ids(widgets: &[&str]) -> Vec<String> {
        grid::built_in_ids().map(String::from).chain(widgets.iter().map(|w| format!("w:{w}"))).collect()
    }

    fn no_overlaps(lay: &[Card]) -> bool {
        lay.iter().enumerate().all(|(i, a)| lay.iter().skip(i + 1).all(|b| a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y))
    }

    #[test]
    fn an_old_two_column_layout_moves_over_with_its_order() {
        let old = json!({"main": ["timeline", "week", "tasks", "finished"], "rail": ["w:prs", "waits", "notes", "split", "saved", "done", "planning", "accuracy"]});
        let saved = Saved::of_pref(&old).unwrap();
        assert!(matches!(saved, Saved::Columns { .. }));
        let kinds = HashMap::from([("w:prs".to_string(), Kind::Number)]);
        let specs = |id: &str| spec(id, &kinds);
        let lay = resolve(Some(&saved), &ids(&["prs"]), grid::WIDE, &specs);
        assert_eq!(lay.len(), 12, "every card once");
        assert!(no_overlaps(&lay));
        let at = |id: &str| grid::find(&lay, id).unwrap().clone();
        assert!(at("timeline").y < at("week").y, "the main column's order stays");
        assert_eq!((at("timeline").x, at("w:prs").y), (0, 0), "the side column's first card stays at its top");
        assert!(at("w:prs").x >= 8);
    }

    #[test]
    fn the_grid_round_trips_through_its_pref_and_a_bad_one_is_none() {
        let wide = vec![Card { set: true, ..Card::new("week", 0, 0, 6, 5) }, Card::new("w:prs", 6, 0, 3, 2)];
        let a = Saved::Grid { wide: wide.clone(), narrow: None };
        assert_eq!(Saved::of_pref(&a.pref()), Some(a.clone()));
        let b = Saved::Grid { wide: wide.clone(), narrow: Some(vec![Card::new("week", 0, 0, 6, 5)]) };
        assert_eq!(Saved::of_pref(&b.pref()), Some(b));
        assert_eq!(Saved::of_pref(&json!({"main": ["week"]})), None, "half a layout is no layout");
        assert_eq!(Saved::of_pref(&json!({"v": 2})), None);
        crate::prefs::set(PREF, a.pref());
        assert_eq!(Saved::saved(), Some(a));
    }

    #[test]
    fn a_saved_grid_keeps_set_sizes_a_new_widget_lands_and_a_gone_one_drops_out() {
        let kinds = HashMap::from([("w:new".to_string(), Kind::Line), ("w:old".to_string(), Kind::List)]);
        let specs = |id: &str| spec(id, &kinds);
        let base = resolve(None, &ids(&["old"]), grid::WIDE, &specs);
        let sized = grid::size_to(&base, "week", 6, 4, grid::WIDE, &specs);
        let saved = Saved::Grid { wide: sized, narrow: None };
        let lay = resolve(Some(&saved), &ids(&["new"]), grid::WIDE, &specs);
        assert!(grid::find(&lay, "w:old").is_none());
        assert!(grid::find(&lay, "w:new").is_some());
        let week = grid::find(&lay, "week").unwrap();
        assert_eq!((week.w, week.h, week.set), (6, 4, true));
        assert!(no_overlaps(&lay));
    }

    #[test]
    fn at_six_columns_the_layout_comes_from_the_wide_one_until_the_owner_makes_their_own() {
        let kinds = HashMap::new();
        let specs = |id: &str| spec(id, &kinds);
        let all = ids(&[]);
        let derived = resolve(None, &all, grid::NARROW, &specs);
        assert!(derived.iter().all(|c| c.x + c.w <= grid::NARROW));
        assert!(no_overlaps(&derived));
        let own = grid::move_to(&derived, "accuracy", 0, 0, grid::NARROW, &[], &specs);
        let saved = Saved::Grid { wide: resolve(None, &all, grid::WIDE, &specs), narrow: Some(own.clone()) };
        assert!(grid::same(&resolve(Some(&saved), &all, grid::NARROW, &specs), &fit(&own, &all, grid::NARROW, &specs)));
        assert_eq!(grid::find(&resolve(Some(&saved), &all, grid::NARROW, &specs), "accuracy").map(|c| c.y), Some(0));
    }

    #[test]
    fn a_page_missing_its_empty_cards_packs_up_tight() {
        let kinds = HashMap::new();
        let specs = |id: &str| spec(id, &kinds);
        let some: Vec<String> = ids(&[]).into_iter().filter(|i| !["notes", "split", "planning"].contains(&i.as_str())).collect();
        let lay = resolve(None, &some, grid::WIDE, &specs);
        assert_eq!(lay.len(), some.len());
        assert!(no_overlaps(&lay));
        let col_end = |x0: i32, x1: i32| lay.iter().filter(|c| c.x < x1 && c.x + c.w > x0).map(|c| c.y + c.h).max().unwrap_or(0);
        assert!((col_end(0, 8) - col_end(8, 12)).abs() <= 8, "no column runs far past the other: {lay:?}");
    }
}

#[cfg(test)]
mod ui_tests {
    use super::{PREF, Saved, UNDO};
    use crate::app::Page;
    use crate::backend::Backend;
    use crate::ui::grid;
    use gpui_kit::{TestAppContext, VisualTestContext, px, size};
    use serde_json::json;

    fn draw(cx: &mut VisualTestContext) {
        for _ in 0..2 {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            cx.run_until_parked();
        }
    }

    fn work(w: &gpui_kit::WindowHandle<crate::app::MainWindow>, cx: &mut VisualTestContext) -> Vec<grid::Card> {
        w.update(cx, |m, _, _| m.days.arrange.on.as_ref().unwrap().work.clone()).unwrap()
    }

    #[gpui_kit::test]
    fn arrange_resizes_and_moves_a_card_from_the_keyboard_saves_on_done_and_undoes(cx: &mut TestAppContext) {
        let (w, rec) = crate::parity::window(cx);
        rec.board().post("widgets", json!({"id": "prs", "title": "PRs I'm reviewing", "run": "echo 3", "every": "15m", "show": "count"})).unwrap();
        let _ = rec.board().post("widgets/prs/run", json!({}));
        w.update(cx, |m, _, cx| m.go(Page::Days, cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        cx.simulate_resize(size(px(1500.), px(3000.)));
        draw(cx);
        assert!(cx.debug_bounds("days-grid").is_some(), "the cards sit on the grid");

        cx.simulate_keystrokes(crate::app::ARRANGE_KEY.0);
        draw(cx);
        assert!(cx.debug_bounds("arrange-grid").is_some(), "Arrange shows the cards on the grid");
        let start = work(&w, cx);
        assert!(grid::find(&start, "w:prs").is_some(), "the widget is on the page");
        let week = grid::find(&start, "week").unwrap().clone();
        assert_eq!((week.x, week.y), (0, 0), "the first card in reading order");

        cx.simulate_keystrokes("shift-left");
        draw(cx);
        let sized = grid::find(&work(&w, cx), "week").unwrap().clone();
        assert_eq!((sized.w, sized.set), (week.w - 1, true), "⇧← makes the focused card a column narrower and keeps that size");

        cx.simulate_keystrokes("space down");
        draw(cx);
        let made = work(&w, cx);
        assert!(grid::find(&made, "week").unwrap().y > 0, "↓ moves the picked-up card down");
        assert!(cx.debug_bounds("arrange-msg").is_some(), "the bar says where the card is");

        cx.simulate_keystrokes(crate::app::ARRANGE_KEY.0);
        draw(cx);
        let (off, layout, saved) = w.update(cx, |m, _, _| (m.days.arrange.on.is_none(), m.days.layout.clone(), Saved::saved())).unwrap();
        assert!(off, "Done ends Arrange");
        let Some(Saved::Grid { wide, narrow: None }) = saved.clone() else { panic!("Done saves the grid: {saved:?}") };
        assert!(grid::same(&wide, &made));
        assert_eq!(layout, saved, "and the page uses it");

        let undone = w.update(cx, |m, _, cx| {
            assert!(m.toasts.iter().any(|t| t.undo.as_deref() == Some(UNDO)));
            m.undo_toast(None, cx);
            (m.days.layout.clone(), crate::prefs::get(PREF))
        }).unwrap();
        assert_eq!(undone, (None, None), "Undo puts the layout back as it was");
    }

    #[gpui_kit::test]
    fn esc_puts_a_picked_up_card_back_then_cancels_arrange_with_an_undo(cx: &mut TestAppContext) {
        let (w, _) = crate::parity::window(cx);
        w.update(cx, |m, _, cx| m.go(Page::Days, cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        cx.simulate_resize(size(px(1500.), px(3000.)));
        draw(cx);
        cx.simulate_keystrokes(crate::app::ARRANGE_KEY.0);
        draw(cx);
        let before = work(&w, cx);
        cx.simulate_keystrokes("space down");
        draw(cx);
        assert!(!grid::same(&work(&w, cx), &before), "↓ moves the picked-up card");
        cx.simulate_keystrokes("escape");
        draw(cx);
        assert!(grid::same(&work(&w, cx), &before), "Esc puts the card back and stays in Arrange");

        cx.simulate_keystrokes("space down space escape");
        draw(cx);
        let off = w.update(cx, |m, _, _| (m.days.arrange.on.is_none(), m.days.layout.clone(), crate::prefs::get(PREF))).unwrap();
        assert_eq!(off, (true, None, None), "Esc with nothing picked up cancels Arrange and saves nothing");
        let back = w.update(cx, |m, _, cx| {
            m.undo_toast(None, cx);
            m.days.arrange.on.as_ref().map(|a| a.work.clone())
        }).unwrap();
        assert!(back.is_some_and(|b| !grid::same(&b, &before)), "the toast's Undo picks Arrange up again where it was");
    }
}

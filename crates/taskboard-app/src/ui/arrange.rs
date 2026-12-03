//! Where the Days page's cards sit: two lists of card ids, the main column's and the side
//! column's, kept in the app's prefs. Arrange mode moves them by drag or by keyboard.
//!
//! A built-in card's id is its name (`week`, `waits`); a widget's is `w:<id>`. A widget the saved
//! layout doesn't name lands at the end of the side column (bottom right).
use crate::app::MainWindow;
use crate::theme::Theme;
use crate::ui::{focus, kit};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::{Value, json};
use std::collections::HashMap;

pub const PREF: &str = "taskboard.days.layout";
/// The built-in cards, in the order each column has them by default.
pub const MAIN: [&str; 4] = ["week", "timeline", "tasks", "finished"];
pub const RAIL: [&str; 7] = ["notes", "waits", "split", "saved", "done", "planning", "accuracy"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Col {
    Main,
    Rail,
}

impl Col {
    pub fn name(self) -> &'static str {
        match self {
            Col::Main => "main column",
            Col::Rail => "side column",
        }
    }
}

/// A keyboard move of a lifted card.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Up,
    Down,
    Left,
    Right,
}

impl Step {
    pub fn of_key(key: &str) -> Option<Step> {
        Some(match key {
            "up" => Step::Up,
            "down" => Step::Down,
            "left" => Step::Left,
            "right" => Step::Right,
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Layout {
    pub main: Vec<String>,
    pub rail: Vec<String>,
}

pub fn widget_id(id: &str) -> String {
    format!("w:{id}")
}

fn built_in(id: &str) -> Option<Col> {
    if MAIN.contains(&id) {
        Some(Col::Main)
    } else if RAIL.contains(&id) {
        Some(Col::Rail)
    } else {
        None
    }
}

impl Layout {
    /// The layout the owner saved, if any.
    pub fn saved() -> Option<Layout> {
        crate::prefs::get(PREF).and_then(|v| Layout::of_pref(&v))
    }

    pub fn save(&self) {
        crate::prefs::set(PREF, self.pref());
    }

    pub fn of_pref(v: &Value) -> Option<Layout> {
        let ids = |k: &str| v[k].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>());
        Some(Layout { main: ids("main")?, rail: ids("rail")? })
    }

    pub fn pref(&self) -> Value {
        json!({"main": self.main, "rail": self.rail})
    }

    /// Every built-in card once and each of `widgets` (as `w:<id>`) once: in the order `saved`
    /// has them; a built-in it doesn't name at the end of that card's own column, and a widget it
    /// doesn't name at the end of the side column. Widgets no longer there are left out; before
    /// the widgets are known (`None`), every widget `saved` names keeps its place.
    pub fn resolve(saved: Option<&Layout>, widgets: Option<&[String]>) -> Layout {
        let mut out = Layout::default();
        let mut seen = std::collections::HashSet::new();
        let known = |id: &str| built_in(id).is_some() || id.strip_prefix("w:").is_some_and(|w| widgets.is_none_or(|ws| ws.iter().any(|x| x == w)));
        if let Some(s) = saved {
            for (col, ids) in [(Col::Main, &s.main), (Col::Rail, &s.rail)] {
                for id in ids {
                    if known(id) && seen.insert(id.clone()) {
                        out.col_mut(col).push(id.clone());
                    }
                }
            }
        }
        for id in MAIN.iter().chain(RAIL.iter()) {
            if seen.insert(id.to_string()) {
                out.col_mut(built_in(id).unwrap()).push(id.to_string());
            }
        }
        for w in widgets.unwrap_or_default() {
            let id = widget_id(w);
            if seen.insert(id.clone()) {
                out.rail.push(id);
            }
        }
        out
    }

    pub fn col(&self, c: Col) -> &Vec<String> {
        match c {
            Col::Main => &self.main,
            Col::Rail => &self.rail,
        }
    }

    pub fn col_mut(&mut self, c: Col) -> &mut Vec<String> {
        match c {
            Col::Main => &mut self.main,
            Col::Rail => &mut self.rail,
        }
    }

    pub fn find(&self, id: &str) -> Option<(Col, usize)> {
        [Col::Main, Col::Rail].into_iter().find_map(|c| self.col(c).iter().position(|x| x == id).map(|i| (c, i)))
    }

    /// Takes `id` out and puts it in `col` at `at` (at most the column's end).
    pub fn put(&mut self, id: &str, col: Col, at: usize) {
        if let Some((c, i)) = self.find(id) {
            self.col_mut(c).remove(i);
        }
        let ids = self.col_mut(col);
        ids.insert(at.min(ids.len()), id.to_string());
    }

    /// A keyboard move: ↑ ↓ within the column, over the end of the main column into the top of
    /// the side column and back; ← → across, keeping the index. False when it can't go there.
    pub fn step(&mut self, id: &str, step: Step) -> bool {
        let Some((col, i)) = self.find(id) else { return false };
        let len = self.col(col).len();
        let to = match (step, col) {
            (Step::Up, _) if i > 0 => (col, i - 1),
            (Step::Up, Col::Rail) => (Col::Main, self.main.len()),
            (Step::Down, _) if i + 1 < len => (col, i + 1),
            (Step::Down, Col::Main) => (Col::Rail, 0),
            (Step::Left, Col::Rail) => (Col::Main, i),
            (Step::Right, Col::Main) => (Col::Rail, i),
            _ => return false,
        };
        self.put(id, to.0, to.1);
        true
    }

    /// Where `id` sits, as the bar reads it: "2 of 5 in side column".
    pub fn place(&self, id: &str) -> Option<String> {
        let (c, i) = self.find(id)?;
        Some(format!("{} of {} in {}", i + 1, self.col(c).len(), c.name()))
    }

    /// The index a card dropped at height `y` takes in a column whose cards (without the one
    /// being dragged) have these vertical midpoints: before the first one below the pointer.
    pub fn drop_at(mids: &[f32], y: f32) -> usize {
        mids.iter().position(|m| *m > y).unwrap_or(mids.len())
    }
}

// ------------------------------------------------------------------ Arrange mode

const MORE_MENU: &str = "days-more";
/// What the toast's Undo carries: it puts the layout back in the app, with no call to the board.
pub const UNDO: &str = "local:days-layout";
/// A drag moves the card once the pointer has gone this far.
const DRAG_START: f64 = 5.;
/// From this width the two columns sit side by side; narrower, one above the other.
const SIDE_BY_SIDE: f32 = 1400.;
const KEYS_HELP: &str = "Drag, or press Space and use ↑ ↓ ← →";

/// Arrange mode while it's on: the layout it began from (Cancel goes back to it), the layout
/// being made, the card lifted from the keyboard (with the layout from before it was lifted, for
/// Esc) and the card being dragged.
#[derive(Clone, Debug)]
pub struct Arranging {
    start: Layout,
    pub work: Layout,
    lifted: Option<(String, Layout)>,
    drag: Option<String>,
    press: Option<Point<Pixels>>,
}

impl Arranging {
    /// The card lifted or being dragged.
    pub fn moving(&self) -> Option<&str> {
        self.lifted.as_ref().map(|(id, _)| id.as_str()).or(self.drag.as_deref())
    }
}

#[derive(Clone, Debug, Default)]
pub struct State {
    pub on: Option<Arranging>,
    /// The saved layout from before the last Done, for its Undo.
    undo: Option<Option<Layout>>,
    handles: HashMap<String, FocusHandle>,
    more: Option<FocusHandle>,
}

/// What a dragged handle carries: its card's id.
pub struct Dragged(pub String);

/// The drag draws nothing at the pointer: the card itself moves in its column.
struct Ghost;

impl Render for Ghost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A card's name on its handle: a built-in card's title, a widget's own.
pub fn name(id: &str, widgets: &[(String, String)]) -> String {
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
        _ => return id.strip_prefix("w:").and_then(|w| widgets.iter().find(|(i, _)| i == w)).map(|(_, t)| t.clone()).unwrap_or_else(|| "Widget".into()),
    };
    n.to_string()
}

/// The page's layout now: what the owner saved, with today's widgets (bottom right when new).
pub fn layout(m: &mut MainWindow) -> (Layout, Vec<(String, String)>) {
    let w = crate::ui::widgets::listed(m);
    let ids = w.as_ref().map(|w| w.iter().map(|(i, _)| i.clone()).collect::<Vec<_>>());
    (Layout::resolve(m.days.layout.as_ref(), ids.as_deref()), w.unwrap_or_default())
}

fn handle(m: &mut MainWindow, id: &str, cx: &mut Context<MainWindow>) -> FocusHandle {
    m.days.arrange.handles.entry(id.to_string()).or_insert_with(|| cx.focus_handle()).clone()
}

fn more_focus(m: &mut MainWindow, cx: &mut Context<MainWindow>) -> FocusHandle {
    m.days.arrange.more.get_or_insert_with(|| cx.focus_handle()).clone()
}

pub fn start(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    if m.days.arrange.on.is_some() {
        return;
    }
    let (full, _) = layout(m);
    m.menu = None;
    let first = full.main.first().or(full.rail.first()).cloned();
    m.days.arrange.on = Some(Arranging { start: full.clone(), work: full, lifted: None, drag: None, press: None });
    if let Some(id) = first {
        let h = handle(m, &id, cx);
        window.focus(&h, cx);
    }
    cx.notify();
}

/// Done (`save`) keeps the layout made, with one Undo, when it changed; Cancel goes back to the
/// layout Arrange began from. Either way focus goes back to the page's ⋯.
pub fn finish(m: &mut MainWindow, save: bool, window: &mut Window, cx: &mut Context<MainWindow>) {
    let Some(a) = m.days.arrange.on.take() else { return };
    if save && a.work != a.start {
        m.days.arrange.undo = Some(m.days.layout.replace(a.work.clone()));
        a.work.save();
        m.toast_undo("Layout saved", UNDO, cx);
    }
    let f = more_focus(m, cx);
    window.focus(&f, cx);
    cx.notify();
}

/// ⌥⌘A: Arrange on, or Done when it's on.
pub fn toggle(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) {
    if m.days.arrange.on.is_some() { finish(m, true, window, cx) } else { start(m, window, cx) }
}

/// The toast's Undo: the layout saved before the last Done.
pub fn undo(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let Some(before) = m.days.arrange.undo.take() else { return };
    match &before {
        Some(l) => l.save(),
        None => crate::prefs::remove(PREF),
    }
    m.days.layout = before;
    m.toast("Undone: Arrange cards", false, cx);
}

/// Esc: a lifted card goes back where it was lifted from; with none lifted, Arrange is cancelled.
pub fn escape(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) -> bool {
    if m.page != crate::app::Page::Days {
        return false;
    }
    let Some(a) = m.days.arrange.on.as_mut() else { return false };
    if let Some((id, before)) = a.lifted.take() {
        a.work = before;
        let h = handle(m, &id, cx);
        window.focus(&h, cx);
        cx.notify();
        return true;
    }
    finish(m, false, window, cx);
    true
}

fn reset(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let w = crate::ui::widgets::listed(m);
    let ids = w.map(|w| w.into_iter().map(|(i, _)| i).collect::<Vec<_>>());
    if let Some(a) = m.days.arrange.on.as_mut() {
        a.work = Layout::resolve(None, ids.as_deref().or(Some(&[])));
        a.lifted = None;
        cx.notify();
    }
}

/// What the bar says while a card is moving: "PRs I'm reviewing · 2 of 6 in main column".
fn moving_msg(a: &Arranging, widgets: &[(String, String)]) -> Option<String> {
    let id = a.moving()?;
    Some(format!("{} · {}", name(id, widgets), a.work.place(id)?))
}

/// Space or Return (or a click): lift the card, or put down the one lifted.
fn lift(m: &mut MainWindow, id: &str, window: &mut Window, cx: &mut Context<MainWindow>) {
    let (_, widgets) = layout(m);
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    a.drag = None;
    if a.lifted.as_ref().is_some_and(|(l, _)| l == id) {
        a.lifted = None;
    } else {
        a.lifted = Some((id.to_string(), a.work.clone()));
        if let Some(msg) = moving_msg(a, &widgets) {
            crate::ui::status::announce(&msg);
        }
    }
    let h = handle(m, id, cx);
    window.focus(&h, cx);
    cx.notify();
}

fn key(m: &mut MainWindow, id: &str, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<MainWindow>) {
    if e.keystroke.modifiers.modified() || m.days.arrange.on.is_none() {
        return;
    }
    // Space or Return lifts or puts down on the press, not on the release as a click would.
    if matches!(e.keystroke.key.as_str(), "space" | "enter") {
        cx.stop_propagation();
        window.prevent_default();
        lift(m, id, window, cx);
        return;
    }
    let Some(step) = Step::of_key(&e.keystroke.key) else { return };
    let (_, widgets) = layout(m);
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    if a.lifted.as_ref().is_none_or(|(l, _)| l != id) {
        return;
    }
    cx.stop_propagation();
    if a.work.step(id, step) {
        if let Some(msg) = moving_msg(a, &widgets) {
            crate::ui::status::announce(&msg);
        }
        cx.notify();
    }
}

/// A drag over column `col`: past the first few pixels the card moves to where the pointer is,
/// before the first card whose middle is below it.
fn over(m: &mut MainWindow, col: Col, e: &DragMoveEvent<Dragged>, cx: &mut Context<MainWindow>) {
    let pos = e.event.position;
    if !e.bounds.contains(&pos) {
        return;
    }
    let id = e.drag(cx).0.clone();
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    if a.drag.is_none() {
        if a.press.is_some_and(|p| (pos - p).magnitude() < DRAG_START) {
            return;
        }
        a.drag = Some(id.clone());
        a.lifted = None;
    }
    let mids: Vec<f32> = a.work.col(col).iter().filter(|x| **x != id).filter_map(|x| kit::anchor_bounds(&anchor_key(x))).map(|b| b.center().y.as_f32()).collect();
    let at = Layout::drop_at(&mids, pos.y.as_f32());
    if a.work.find(&id) != Some((col, at)) {
        a.work.put(&id, col, at);
        cx.notify();
    }
}

/// The drop: the card stays where the drag left it and its handle takes focus.
pub fn dropped(m: &mut MainWindow, d: &Dragged, window: &mut Window, cx: &mut Context<MainWindow>) {
    let Some(a) = m.days.arrange.on.as_mut() else { return };
    a.drag = None;
    a.press = None;
    let h = handle(m, &d.0, cx);
    window.focus(&h, cx);
    cx.notify();
}

fn anchor_key(id: &str) -> String {
    format!("arrange-{id}")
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
    let item = kit::menu_item(t, "days-arrange", "Arrange cards", false)
        .child(div().flex_1())
        .child(div().font_family(t.mono_font.clone()).text_size(px(12.)).text_color(t.muted).child("⌥⌘A"))
        .on_click(cx.listener(|m, _, window, cx| start(m, window, cx)));
    let menu = kit::menu_box(t, 220.).id("days-more-menu").on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(item);
    Some(kit::menu_under(MORE_MENU, kit::Align::Right, at, menu))
}

/// The bar in place of the day's controls: what's moving, Reset layout, Cancel and Done.
pub fn bar(m: &mut MainWindow, t: &Theme, cx: &mut Context<MainWindow>) -> Div {
    let (_, widgets) = layout(m);
    let msg = m.days.arrange.on.as_ref().and_then(|a| moving_msg(a, &widgets));
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(8.))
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
        .children(msg.map(|s| div().min_w_0().truncate().text_color(t.text_2).debug_selector(|| "arrange-msg".into()).child(s)))
        .child(div().flex_1())
        .child(kit::button(t, "arrange-reset", "Reset layout", kit::Kind::Quiet, kit::Size::Regular).on_click(cx.listener(|m, _, _, cx| reset(m, cx))))
        .child(kit::btn(t, "arrange-cancel", "Cancel").tooltip(kit::tip("Cancel  Esc")).on_click(cx.listener(|m, _, window, cx| finish(m, false, window, cx))))
        .child(kit::btn_primary(t, "arrange-done", "Done").tooltip(kit::tip("Done  ⌥⌘A")).on_click(cx.listener(|m, _, window, cx| finish(m, true, window, cx))))
}

/// The two columns as lists of handles: side by side from [`SIDE_BY_SIDE`], else stacked.
pub fn columns(m: &mut MainWindow, t: &Theme, wide: bool, cx: &mut Context<MainWindow>) -> Div {
    let (_, widgets) = layout(m);
    // A drag that ended off the page leaves nothing moving.
    if let Some(a) = m.days.arrange.on.as_mut().filter(|a| a.drag.is_some()) {
        if !cx.has_active_drag() {
            a.drag = None;
        }
    }
    let Some(a) = m.days.arrange.on.clone() else { return div() };
    let mut col = |c: Col, cx: &mut Context<MainWindow>| {
        let handles: Vec<AnyElement> = a.work.col(c).iter().map(|id| {
            let f = handle(m, id, cx);
            handle_el(t, id, name(id, &widgets), a.moving() == Some(id.as_str()), f, cx)
        }).collect();
        let (label, key) = match c {
            Col::Main => ("Main column", "arrange-main"),
            Col::Rail => ("Side column", "arrange-side"),
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .when(c == Col::Main || !wide, |d| d.flex_1().min_w_0())
            .when(c == Col::Rail && wide, |d| d.w(px(300.)).flex_none())
            .child(div().ml(px(4.)).text_size(px(12.)).font_weight(FontWeight(650.)).text_color(t.text_2).child(label))
            .child(
                div()
                    .id(key)
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .p(px(8.))
                    .min_h(px(56.))
                    .rounded(px(12.))
                    .border_1()
                    .border_dashed()
                    .border_color(t.control_line)
                    .debug_selector(move || key.into())
                    .children(handles)
                    .on_drag_move::<Dragged>(cx.listener(move |m, e: &DragMoveEvent<Dragged>, _, cx| over(m, c, e, cx))),
            )
    };
    let main = col(Col::Main, cx);
    let side = col(Col::Rail, cx);
    if wide { div().flex().items_start().gap(px(32.)) } else { div().flex().flex_col().gap(px(24.)) }.child(main).child(side)
}

pub fn wide(room: Pixels) -> bool {
    room >= px(SIDE_BY_SIDE)
}

fn handle_el(t: &Theme, id: &str, label: String, moving: bool, f: FocusHandle, cx: &mut Context<MainWindow>) -> AnyElement {
    let spot = anchor_key(id);
    let strong = t.control_line;
    let (lift_id, key_id, sel) = (id.to_string(), id.to_string(), spot.clone());
    focus::stop(t, div().id(SharedString::from(spot.clone())).track_focus(&f))
        .relative()
        .flex()
        .items_center()
        .gap(px(8.))
        .min_h(px(40.))
        .pl(px(8.))
        .pr(px(12.))
        .rounded(px(8.))
        .bg(t.card)
        .border_1()
        .border_color(if moving { t.text } else { t.border })
        .when(!moving, |d| d.hover(move |s| s.border_color(strong)))
        .when(moving, |d| d.shadow(t.shadow_overlay()))
        .cursor(if moving { CursorStyle::ClosedHand } else { CursorStyle::OpenHand })
        .text_size(px(13.))
        .debug_selector(move || sel.clone())
        .child(grip(t.text_2))
        .child(div().flex_1().min_w_0().truncate().child(label))
        .child(kit::anchor(spot))
        .tooltip(kit::tip(KEYS_HELP))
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
        .on_drag(Dragged(id.to_string()), |_, _, _, cx| cx.new(|_| Ghost))
        .into_any_element()
}

/// Six dots, two across and three down, in a 16px square.
fn grip(color: Hsla) -> impl IntoElement {
    canvas(|_, _, _| {}, move |b, _, window, _| {
        for (x, y) in [(6., 4.), (10., 4.), (6., 8.), (10., 8.), (6., 12.), (10., 12.)] {
            let c = point(b.origin.x + px(x), b.origin.y + px(y));
            let r = px(0.9);
            window.paint_quad(fill(Bounds::new(point(c.x - r, c.y - r), size(r * 2., r * 2.)), color).corner_radii(r));
        }
    })
    .flex_none()
    .w(px(16.))
    .h(px(16.))
}

#[cfg(test)]
mod tests {
    use super::{Layout, MAIN, PREF, RAIL, Step};
    use serde_json::json;

    fn l(main: &[&str], rail: &[&str]) -> Layout {
        Layout { main: main.iter().map(|s| s.to_string()).collect(), rail: rail.iter().map(|s| s.to_string()).collect() }
    }

    #[test]
    fn with_nothing_saved_the_cards_sit_as_before_and_widgets_end_the_side_column() {
        let r = Layout::resolve(None, Some(&["prs".into(), "deploys".into()]));
        assert_eq!(r.main, MAIN.to_vec());
        assert_eq!(&r.rail[..RAIL.len()], &RAIL[..]);
        assert_eq!(&r.rail[RAIL.len()..], &["w:prs".to_string(), "w:deploys".to_string()]);
    }

    #[test]
    fn a_new_widget_lands_bottom_right_and_a_gone_one_drops_out() {
        let saved = l(&["w:prs", "week", "timeline", "tasks", "finished"], &["notes", "waits", "w:old", "split", "saved", "done", "planning", "accuracy"]);
        let r = Layout::resolve(Some(&saved), Some(&["prs".into(), "new".into()]));
        assert!(Layout::resolve(Some(&saved), None).find("w:old").is_some(), "before the widgets land, a saved one keeps its place");
        assert_eq!(r.main[0], "w:prs", "a moved widget stays where it was put");
        assert!(r.find("w:old").is_none());
        assert_eq!(r.rail.last().unwrap(), "w:new");
    }

    #[test]
    fn a_built_in_the_saved_layout_misses_ends_its_own_column() {
        let saved = l(&["timeline", "week"], &["waits"]);
        let r = Layout::resolve(Some(&saved), Some(&[]));
        assert_eq!(r.main, vec!["timeline", "week", "tasks", "finished"]);
        assert_eq!(r.rail[0], "waits");
        assert_eq!(r.rail.len(), RAIL.len());
    }

    #[test]
    fn the_layout_round_trips_through_its_pref() {
        let a = l(&["week", "w:prs"], &["waits"]);
        assert_eq!(Layout::of_pref(&a.pref()), Some(a.clone()));
        assert_eq!(Layout::of_pref(&json!({"main": ["week"]})), None, "half a layout is no layout");
        crate::prefs::set(PREF, a.pref());
        assert_eq!(Layout::saved(), Some(a));
    }

    #[test]
    fn arrows_move_within_and_across_columns_and_stop_at_the_ends() {
        let mut a = l(&["a", "b"], &["x", "y", "z"]);
        assert!(!a.step("a", Step::Up), "the top of the main column goes nowhere");
        assert!(a.step("b", Step::Down));
        assert_eq!(a, l(&["a"], &["b", "x", "y", "z"]), "down off the main column's end: the side column's top");
        assert!(a.step("b", Step::Up));
        assert_eq!(a, l(&["a", "b"], &["x", "y", "z"]), "up off the side column's top: the main column's end");
        assert!(a.step("z", Step::Left));
        assert_eq!(a, l(&["a", "b", "z"], &["x", "y"]), "left keeps the index, clamped");
        assert!(!a.step("z", Step::Left) && !a.step("x", Step::Right) && !a.step("y", Step::Down));
        assert!(a.step("a", Step::Right));
        assert_eq!(a, l(&["b", "z"], &["a", "x", "y"]));
        assert_eq!(a.place("x").as_deref(), Some("2 of 3 in side column"));
    }

    #[test]
    fn a_drop_goes_before_the_first_card_below_the_pointer() {
        assert_eq!(Layout::drop_at(&[20., 70., 120.], 5.), 0);
        assert_eq!(Layout::drop_at(&[20., 70., 120.], 90.), 2);
        assert_eq!(Layout::drop_at(&[20., 70., 120.], 500.), 3);
        assert_eq!(Layout::drop_at(&[], 5.), 0);
    }
}

#[cfg(test)]
mod ui_tests {
    use super::{Layout, PREF, UNDO};
    use crate::app::Page;
    use crate::backend::Backend;
    use gpui_kit::{px, size, TestAppContext, VisualTestContext};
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

    #[gpui_kit::test]
    fn arrange_moves_a_card_from_the_keyboard_saves_on_done_and_undoes(cx: &mut TestAppContext) {
        let (w, rec) = crate::parity::window(cx);
        rec.board().post("widgets", json!({"id": "prs", "title": "PRs I'm reviewing", "run": "echo 3", "every": "15m", "show": "count"})).unwrap();
        let _ = rec.board().post("widgets/prs/run", json!({}));
        w.update(cx, |m, _, cx| m.go(Page::Days, cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        cx.simulate_resize(size(px(1500.), px(3000.)));
        draw(cx);
        let (start, _) = w.update(cx, |m, _, _| super::layout(m)).unwrap();
        assert_eq!(start.rail.last().map(String::as_str), Some("w:prs"), "a new widget lands bottom right");

        cx.simulate_keystrokes("alt-cmd-a");
        draw(cx);
        assert!(cx.debug_bounds("arrange-main").is_some() && cx.debug_bounds("arrange-side").is_some(), "Arrange shows both columns");
        cx.simulate_keystrokes("space right");
        draw(cx);
        let work = w.update(cx, |m, _, _| m.days.arrange.on.as_ref().unwrap().work.clone()).unwrap();
        assert_eq!(work.rail.first().map(String::as_str), Some("week"), "→ takes the lifted card to the side column");
        assert!(cx.debug_bounds("arrange-msg").is_some(), "the bar says where the lifted card is");

        cx.simulate_keystrokes("alt-cmd-a");
        draw(cx);
        let saved = w.update(cx, |m, _, _| (m.days.arrange.on.is_none(), m.days.layout.clone(), Layout::saved())).unwrap();
        assert!(saved.0, "Done ends Arrange");
        assert_eq!(saved.1.as_ref(), Some(&work));
        assert_eq!(saved.2.as_ref(), Some(&work), "Done saves the layout in the app's prefs");
        assert!(cx.debug_bounds("arrange-main").is_none());

        let undone = w.update(cx, |m, _, cx| {
            assert!(m.toasts.iter().any(|t| t.undo.as_deref() == Some(UNDO)));
            m.undo_toast(None, cx);
            (m.days.layout.clone(), crate::prefs::get(PREF))
        }).unwrap();
        assert_eq!(undone, (None, None), "Undo puts the layout back as it was");
    }

    #[gpui_kit::test]
    fn esc_puts_a_lifted_card_back_then_cancels_arrange(cx: &mut TestAppContext) {
        let (w, _) = crate::parity::window(cx);
        w.update(cx, |m, _, cx| m.go(Page::Days, cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        cx.simulate_resize(size(px(1500.), px(3000.)));
        draw(cx);
        cx.simulate_keystrokes("alt-cmd-a");
        draw(cx);
        let before = w.update(cx, |m, _, _| m.days.arrange.on.as_ref().unwrap().work.clone()).unwrap();
        cx.simulate_keystrokes("space down");
        draw(cx);
        let moved = w.update(cx, |m, _, _| m.days.arrange.on.as_ref().unwrap().work.clone()).unwrap();
        assert_ne!(moved, before, "↓ moves the lifted card");
        cx.simulate_keystrokes("escape");
        draw(cx);
        let back = w.update(cx, |m, _, _| m.days.arrange.on.as_ref().map(|a| a.work.clone())).unwrap();
        assert_eq!(back, Some(before), "Esc puts the lifted card back and stays in Arrange");
        cx.simulate_keystrokes("escape");
        draw(cx);
        let off = w.update(cx, |m, _, _| (m.days.arrange.on.is_none(), m.days.layout.clone(), crate::prefs::get(PREF))).unwrap();
        assert_eq!(off, (true, None, None), "a second Esc cancels Arrange and saves nothing");
    }
}

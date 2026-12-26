//! The left panel on every page. Top to bottom: search beside the traffic lights, Needs you,
//! the goals in progress (the most room: those waiting on you first, then the rest, with a
//! project filter over them), the other pages as a strip of icons (or with their names), and one
//! status line: the board's health, work hours, usage and Settings. Its right edge drags to
//! resize it, and the width is remembered.
//!
//! Element names (`debug_selector`) follow the design's anchors, such as `active-goals.list.row`.
use crate::app::{MainWindow, Page};
use crate::fmt::{self, arr, i, s};
use crate::theme::{Theme, ThemeMode};
use crate::ui::a11y::Node;
use crate::ui::goal_card::{self, Standing, Tone};
use crate::ui::goals_page::{GoalGroup, goal_group, goal_projects};
use crate::ui::side_icon::{SideIcon, icon};
use crate::ui::stop::{self, Kind};
use crate::ui::{focus, kit};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::Value;

/// The narrowest and widest the panel drags to.
pub const MIN_W: f32 = 240.;
pub const MAX_W: f32 = 420.;
/// How far an arrow key moves the panel's edge.
const KEY_STEP: f32 = 8.;
const WIDTH_KEY: &str = "tb-left-panel-width";
const PAGES_KEY: &str = "tb-left-panel-pages-open";
const PROJECT_KEY: &str = "tb-left-panel-project";
/// The menus the panel opens, as [`MainWindow::menu`] keys.
pub const PROJECT_MENU: &str = "active-goals.project-filter";
const GOAL_MENU: &str = "active-goals.list.row:";
/// The height of a group's heading, which stays at the list's top while its goals scroll.
pub const HEAD_H: f32 = 28.;

/// What the panel remembers: the width it was dragged to, whether the pages show their names,
/// and the project its goals are narrowed to.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub chosen: Option<f32>,
    pub pages_open: bool,
    pub project: Option<String>,
}

impl State {
    pub fn load() -> Self {
        State {
            chosen: crate::prefs::get(WIDTH_KEY).and_then(|v| v.as_f64()).map(|w| (w as f32).clamp(MIN_W, MAX_W)),
            pages_open: crate::prefs::get(PAGES_KEY).and_then(|v| v.as_bool()).unwrap_or(false),
            project: crate::prefs::get_str(PROJECT_KEY).filter(|p| !p.is_empty()),
        }
    }

    /// A dragged width (kept between 240 and 420), or `None` for the default. `save` writes it
    /// down; a drag saves only where it ends.
    pub fn set_width(&mut self, w: Option<f32>, save: bool) {
        self.chosen = w.map(|w| w.round().clamp(MIN_W, MAX_W));
        if save {
            match self.chosen {
                Some(w) => crate::prefs::set(WIDTH_KEY, serde_json::json!(w)),
                None => crate::prefs::remove(WIDTH_KEY),
            }
        }
    }

    pub fn set_pages_open(&mut self, open: bool) {
        self.pages_open = open;
        crate::prefs::set(PAGES_KEY, Value::Bool(open));
    }

    pub fn set_project(&mut self, p: Option<String>) {
        self.project = p.filter(|p| !p.is_empty());
        match &self.project {
            Some(p) => crate::prefs::set(PROJECT_KEY, Value::String(p.clone())),
            None => crate::prefs::remove(PROJECT_KEY),
        }
    }
}

/// The panel's width when nobody dragged it: 280, 320 from a 1280 wide window, 360 from 1680.
pub fn default_width(window: f32) -> f32 {
    if window >= 1680. {
        360.
    } else if window >= 1280. {
        320.
    } else {
        280.
    }
}

/// The panel's width in a window `window` wide: the dragged width or the default, and never
/// more than 40 % of the window, so the page keeps the most room.
pub fn width(window: f32, chosen: Option<f32>) -> f32 {
    chosen.unwrap_or_else(|| default_width(window)).min((window * 0.4).floor())
}

/// The panel's width in this window, for pages that lay out for the room beside it.
pub fn width_in(m: &MainWindow, window: &Window) -> f32 {
    width(f32::from(window.viewport_size().width), m.sidebar.chosen)
}

/// The goals the search palette pins: in progress, then up next and paused, newest first in each.
pub fn pinned_goals(goals: &[Value]) -> Vec<&Value> {
    let mut v: Vec<&Value> = goals.iter().filter(|g| matches!(goal_group(g), GoalGroup::Active | GoalGroup::Next | GoalGroup::Paused)).collect();
    v.sort_by_key(|g| (goal_group(g) as u8, std::cmp::Reverse(i(g, "id"))));
    v
}

/// The goals in the panel: every one in progress, running or not. Those stopped for the owner
/// come first, the worst stop first; then the rest, newest first. Up next, paused and finished
/// ones are on the Goals page.
pub fn active_goals(goals: &[Value]) -> Vec<&Value> {
    let mut v: Vec<&Value> = goals.iter().filter(|g| goal_group(g) == GoalGroup::Active).collect();
    v.sort_by_key(|g| (stop::of(g).map_or(Kind::Missed as u8 + 1, |x| x.kind as u8), std::cmp::Reverse(i(g, "id"))));
    v
}

/// Minutes a goal can go without an update before it looks stuck: a running task should show
/// signs of life often, work in review or between waves less so.
const STALE_RUNNING_MINS: i64 = 30;
const STALE_WAITING_MINS: i64 = 120;

/// The goal hasn't moved for longer than its work should take to show something. A goal waiting
/// on you, or stopped with terminals you closed, is never stale: it's yours to move.
pub fn stale(g: &Value) -> bool {
    let Some(mins) = fmt::opt_s(g, "last_update").and_then(fmt::minutes_since) else { return false };
    if i(g, "needs") > 0 || i(g, "hand_closed") > 0 || stop::of(g).is_some() {
        return false;
    }
    mins > if i(g, "active") > 0 { STALE_RUNNING_MINS } else { STALE_WAITING_MINS }
}

/// A goal's projects, without an empty one.
fn projects(g: &Value) -> Vec<&str> {
    goal_projects(g).into_iter().filter(|p| !p.is_empty()).collect()
}

/// The projects with goals in progress and how many each has: most first, then by name.
pub fn projects_of(goals: &[&Value]) -> Vec<(String, usize)> {
    let mut out: Vec<(String, usize)> = Vec::new();
    for p in goals.iter().flat_map(|g| projects(g)) {
        match out.iter_mut().find(|(n, _)| n == p) {
            Some((_, c)) => *c += 1,
            None => out.push((p.to_string(), 1)),
        }
    }
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// The project the list is narrowed to: the remembered one, while it still has goals in progress.
pub fn filter_on<'a>(chosen: Option<&'a str>, projects: &[(String, usize)]) -> Option<&'a str> {
    chosen.filter(|p| projects.iter().any(|(n, _)| n == p))
}

/// The goals shown under a project filter: those in the project, plus every goal waiting on you
/// and the open goal, which always show.
pub fn narrowed<'a>(goals: &[&'a Value], project: Option<&str>, open: Option<&str>) -> Vec<&'a Value> {
    let Some(p) = project else { return goals.to_vec() };
    goals.iter().copied().filter(|g| stop::of(g).is_some() || open == Some(fmt::ref_of(g, "G").as_str()) || projects(g).contains(&p)).collect()
}

/// A goal row's words.
#[derive(Clone, Debug, PartialEq)]
pub struct RowView {
    pub r: String,
    pub name: String,
    /// The end of the row: how far along it is ("10/15") or, when something is wrong, what
    /// ("Failed", "Stuck 3d", "After G15"). Under a filter, another project's row says whose it is.
    pub end: Vec<(String, Tone)>,
    /// It waits on you, so its name stands out.
    pub stopped: bool,
    /// Its accessible name: "G341 Taskboard app fixes, taskboard, 2 of 7, Asks you, Which logo?, 8m ago".
    pub label: String,
}

/// A stop's short word in a row: a question is "Asks you".
fn stop_word(k: Kind) -> &'static str {
    if k == Kind::Answer { "Asks you" } else { k.word() }
}

/// `state` is the board's state, for the question or task the accessible name reads out.
pub fn row_view(g: &Value, filter: Option<&str>, state: &Value) -> RowView {
    let r = fmt::ref_of(g, "G");
    let ps = projects(g);
    let stop = stop::of(g).map(|st| st.kind);
    let v = Standing::of(g, state);
    let ago = fmt::opt_s(g, "last_update").map(fmt::ago).filter(|a| !a.is_empty());
    let wrong = match (stop, &v.after) {
        (Some(Kind::Failed), _) => Some(("Failed".to_string(), Tone::Bad)),
        (Some(Kind::Held), _) => Some(("Held".to_string(), Tone::Quiet)),
        _ if v.stuck => Some((format!("Stuck {}", crate::ui::home::short_ago(s(g, "last_update"))), Tone::Warn)),
        (None, Some(a)) => Some((format!("After {a}"), Tone::Quiet)),
        _ => None,
    };
    let other = filter.filter(|f| !ps.contains(f)).and_then(|_| ps.first()).map(|p| (p.to_string(), Tone::Quiet));
    let count = (other.is_none() && wrong.is_none()).then(|| (format!("{}/{}", v.done, v.total), Tone::Quiet));
    let what = match (stop, &v.after) {
        (Some(k), _) => stop_word(k).to_string(),
        _ if v.stuck => "looks stuck".to_string(),
        (None, Some(a)) => format!("Starts after {a}"),
        _ => {
            let parts: Vec<String> = [(v.working, "working"), (v.review, "in review")].iter().filter(|(n, _)| *n > 0).map(|(n, w)| format!("{n} {w}")).collect();
            if parts.is_empty() { "Running".to_string() } else { parts.join(" · ") }
        }
    };
    let mut label = vec![format!("{r} {}", s(g, "name"))];
    label.extend(Some(ps.join(" + ")).filter(|p| !p.is_empty()));
    label.extend([format!("{} of {}", v.done, v.total), what]);
    label.extend(v.text);
    label.extend(ago);
    RowView { r, name: s(g, "name").to_string(), end: [other, wrong, count].into_iter().flatten().collect(), stopped: stop.is_some(), label: label.join(", ") }
}

/// The panel's background: a step darker than the page in light, a step lighter in dark.
pub fn bg(t: &Theme) -> Hsla {
    if t.mode == ThemeMode::Dark { t.tint } else { t.col }
}

/// The current item: a card with an accent bar down its left edge and a thin ring.
fn current(t: &Theme) -> Vec<BoxShadow> {
    vec![
        BoxShadow { color: t.accent, offset: point(px(3.), px(0.)), blur_radius: px(0.), spread_radius: px(0.), inset: true },
        BoxShadow { color: t.border_2, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(1.), inset: false },
    ]
}

/// A thin ring, for a current icon or a set filter.
fn ring(t: &Theme) -> Vec<BoxShadow> {
    vec![BoxShadow { color: t.border_2, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(1.), inset: false }]
}

/// One of the other pages, as an icon in the strip and a row in the names list.
struct PageLink {
    id: &'static str,
    label: &'static str,
    icon: SideIcon,
    count: Option<i64>,
    loud: bool,
    /// Its number, pressed with ⌘ (Ctrl on Windows).
    key: &'static str,
    to: Page,
    on: bool,
}

impl PageLink {
    /// "Days · 5": the count, only for the page that calls for a look.
    fn tip(&self) -> String {
        match self.count.filter(|_| self.loud) {
            Some(n) => format!("{} · {n} {}", self.label, kit::shortcut(self.key)),
            None => format!("{} {}", self.label, kit::shortcut(self.key)),
        }
    }

    fn name(&self) -> String {
        match self.count.filter(|_| self.loud) {
            Some(n) => format!("{}, {n}", self.label),
            None => self.label.to_string(),
        }
    }
}

fn pages(m: &MainWindow, active: usize) -> Vec<PageLink> {
    let st = m.state_rc();
    let page = &m.page;
    let counts = &st["counts"];
    let n = |x: i64| (x > 0).then_some(x);
    let mut v = vec![
        PageLink { id: "projects", label: "Projects", icon: SideIcon::Projects, count: n(arr(&st, "projects").len() as i64), loud: false, key: "2", to: Page::Projects, on: *page == Page::Projects },
        PageLink { id: "goals", label: "Goals", icon: SideIcon::Goals, count: n(active as i64), loud: false, key: "3", to: Page::Goals, on: *page == Page::Goals },
        PageLink { id: "backlog", label: "Backlog", icon: SideIcon::Backlog, count: n(i(counts, "untriaged")), loud: false, key: "4", to: Page::Backlog, on: *page == Page::Backlog },
        PageLink { id: "ideas", label: "Ideas", icon: SideIcon::Ideas, count: None, loud: false, key: "5", to: Page::Ideas, on: matches!(page, Page::Ideas | Page::Idea(_)) },
        PageLink { id: "days", label: "Days", icon: SideIcon::Days, count: n(i(counts, "recaps_unseen")), loud: true, key: "6", to: Page::Days, on: matches!(page, Page::Days | Page::Review | Page::Recap) },
    ];
    if !crate::ui::releases::projects_on(&st).is_empty() {
        v.push(PageLink {
            id: "releases",
            label: "Releases",
            icon: SideIcon::Releases,
            count: None,
            loud: false,
            key: "7",
            to: Page::Releases,
            on: matches!(page, Page::Releases | Page::ReleasesOf(_) | Page::Line(_) | Page::Build(_)),
        });
    }
    v
}

pub fn render(m: &mut MainWindow, t: &Theme, window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let w = width_in(m, window);
    let all_goals = m.data.goals.clone();
    let goals = active_goals(&all_goals);
    let up_next = all_goals.iter().filter(|g| goal_group(g) == GoalGroup::Next).count();
    let links = pages(m, goals.len());
    div()
        .id("sidebar")
        .debug_selector(|| "panel".into())
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .w(px(w))
        .h_full()
        .bg(bg(t))
        .border_r_1()
        .border_color(t.border)
        .child(title_bar(t, cx))
        .child(needs_you(m, t, cx))
        .child(goal_section(m, t, &goals, up_next, window, cx))
        .child(pages_strip(m, t, links, cx))
        .child(crate::ui::health::footer(m, t, w, cx))
        .child(goal_card::watch(m, cx))
        .into_any_element()
}

/// The window's title bar: the traffic lights, then the search field in the rest of it. The
/// strip moves the window. Windows draws its own title bar above, so there it's only the search.
fn title_bar(t: &Theme, cx: &mut Context<MainWindow>) -> Div {
    let line = t.text_2;
    div()
        .debug_selector(|| "title-bar".into())
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .h(px(44.))
        .px(px(8.))
        .on_mouse_down(MouseButton::Left, crate::settings::drag_window)
        // The traffic lights: three 12px buttons 8px apart, from x = 16.
        .when(cfg!(target_os = "macos"), |d| d.pl(px(16.)).child(div().flex_none().w(px(52.))))
        .child(
            focus::stop(t, div().id("sidebar-search"))
                .debug_selector(|| "title-bar.search".into())
                .node(Role::SearchInput, "Search tasks, goals and refs")
                .aria_keyshortcuts(kit::aria_shortcut("K"))
                .flex()
                .flex_1()
                .min_w_0()
                .items_center()
                .gap(px(8.))
                .h(px(28.))
                .px(px(8.))
                .rounded(px(6.))
                .bg(t.card)
                .border_1()
                .border_color(t.control_line)
                .text_size(px(13.))
                .text_color(t.muted)
                .cursor_text()
                .hover(move |s| s.border_color(line))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .on_click(cx.listener(|m, _, window, cx| crate::ui::search::open(m, window, cx)))
                .child(kit::glyph(kit::Glyph::Search, 14., t.muted))
                .child(div().flex_1().min_w_0().truncate().child("Search"))
                .child(div().flex_none().text_size(px(11.)).child(kit::shortcut("K"))),
        )
}

/// Needs you: the one page that stays a full row, with how many tasks wait.
fn needs_you(m: &MainWindow, t: &Theme, cx: &mut Context<MainWindow>) -> Div {
    let needs = m.needs_count();
    let on = m.page == Page::Board;
    let hover = t.hover_overlay;
    let key = kit::shortcut("1");
    let tip = if needs > 0 { format!("Needs you · {needs} tasks {key}") } else { format!("Needs you {key}") };
    let name = if needs > 0 { format!("Needs you, {needs} tasks") } else { "Needs you, nothing".to_string() };
    div().flex_none().pt(px(4.)).px(px(8.)).pb(px(8.)).child(
        focus::stop(t, div().id("nav-needs"))
            .debug_selector(|| "needs-you.row".into())
            .node(Role::Link, name)
            .aria_keyshortcuts(kit::aria_shortcut("1"))
            .aria_selected(on)
            .flex()
            .items_center()
            .gap(px(8.))
            .w_full()
            .min_h(px(36.))
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(14.))
            .text_color(t.text)
            .cursor_pointer()
            .when(on, |d| d.bg(t.card).shadow(current(t)).font_weight(FontWeight::BOLD))
            .when(!on, |d| d.hover(move |s| s.bg(hover)))
            .tooltip(kit::tip(tip))
            .on_click(cx.listener(|m, _, _, cx| m.go(Page::Board, cx)))
            .child(icon(SideIcon::Needs, 16., if on { t.accent } else { t.muted }))
            .child(div().flex_1().min_w_0().truncate().child("Needs you"))
            .when(needs > 0, |d| {
                d.child(
                    div()
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .min_w(px(22.))
                        .h(px(20.))
                        .px(px(6.))
                        .rounded(px(10.))
                        .bg(t.warn)
                        .text_color(t.on_status)
                        .text_size(px(12.))
                        .font_weight(FontWeight::BOLD)
                        .child(needs.to_string()),
                )
            }),
    )
}

/// The goals in progress: the project filter, then those waiting on you, then the rest, and the
/// open hover card of one of them.
fn goal_section(m: &mut MainWindow, t: &Theme, goals: &[&Value], up_next: usize, window: &mut Window, cx: &mut Context<MainWindow>) -> Div {
    let open = match &m.page {
        Page::Goal(r) => Some(r.clone()),
        _ => None,
    };
    let projects = projects_of(goals);
    let filter = filter_on(m.sidebar.project.as_deref(), &projects).map(str::to_string);
    let shown = narrowed(goals, filter.as_deref(), open.as_deref());
    let mut col = div().debug_selector(|| "active-goals".into()).flex().flex_col().flex_1().min_h_0().border_t_1().border_color(t.border);
    if projects.len() > 1 || filter.is_some() {
        col = col.child(filter_bar(m, t, &projects, filter.as_deref(), goals.len(), cx));
    }
    if goals.is_empty() {
        goal_card::sync(m, vec![], window, cx);
        let hover = (t.hover_overlay, t.text);
        let words = if up_next > 0 { format!("No active goals · {up_next} up next") } else { "No active goals".to_string() };
        return col.child(
            focus::stop(t, div().id("goals-empty"))
                .debug_selector(|| "active-goals.empty".into())
                .node(Role::Link, words.clone())
                .flex()
                .items_center()
                .gap(px(8.))
                .m(px(8.))
                .min_h(px(28.))
                .px(px(8.))
                .rounded(px(6.))
                .text_size(px(12.))
                .text_color(t.muted)
                .cursor_pointer()
                .hover(move |s| s.bg(hover.0).text_color(hover.1))
                .tooltip(kit::tip(format!("Goals {}", kit::shortcut("3"))))
                .on_click(cx.listener(|m, _, _, cx| m.go(Page::Goals, cx)))
                .child(words)
                .child("›"),
        );
    }
    let (waiting, moving): (Vec<&Value>, Vec<&Value>) = shown.iter().partition(|g| stop::of(g).is_some());
    // Where each goal sits among the list's children: after its group's heading, and the second
    // group after the line too.
    let moving_head = if waiting.is_empty() { 0 } else { waiting.len() + 2 };
    let place = |from: usize, gs: &[&Value]| -> Vec<(String, usize)> { gs.iter().enumerate().map(|(n, g)| (fmt::ref_of(g, "G"), from + n)).collect() };
    let order = [place(1, &waiting), place(moving_head + 1, &moving)].concat();
    goal_card::sync(m, order, window, cx);
    let scroll = m.goal_card.scroll.clone();
    let mut list = div()
        .id("sidebar-goals")
        .node(Role::List, "Active goals")
        .debug_selector(|| "active-goals.list".into())
        .flex()
        .flex_col()
        .flex_1()
        .min_h_0()
        .overflow_y_scroll()
        .track_scroll(&scroll)
        .px(px(8.))
        .pb(px(8.));
    if !waiting.is_empty() {
        list = list.child(group_head(t, Group::Waiting));
        for g in &waiting {
            list = list.child(goal_row(m, t, g, filter.as_deref(), open.as_deref(), cx));
        }
    }
    let in_progress = !moving.is_empty() || filter.is_some();
    if in_progress {
        if !waiting.is_empty() {
            list = list.child(div().debug_selector(|| "active-goals.line".into()).flex_none().h(px(1.)).mt(px(8.)).mx(px(8.)).bg(t.border_2));
        }
        list = list.child(group_head(t, Group::Moving));
    }
    for g in &moving {
        list = list.child(goal_row(m, t, g, filter.as_deref(), open.as_deref(), cx));
    }
    if let Some(p) = filter.as_ref().filter(|_| moving.is_empty()) {
        list = list.child(div().px(px(8.)).pt(px(4.)).pb(px(8.)).text_size(px(12.)).text_color(t.muted).child(format!("Nothing in progress in {p}")));
    }
    let heads = match (waiting.is_empty(), in_progress) {
        (true, _) => (Group::Moving, None),
        (false, true) => (Group::Waiting, Some(moving_head)),
        (false, false) => (Group::Waiting, None),
    };
    let col = col.child(div().relative().flex().flex_col().flex_1().min_h_0().child(list).children(sticky_head(t, &scroll, heads)));
    let card = m.goal_card.shown().and_then(|r| shown.iter().find(|g| fmt::ref_of(g, "G") == r)).copied();
    let w = width_in(m, window);
    col.children(card.and_then(|g| goal_card::render(m, t, g, &self::projects(g), &format!("{GOAL_MENU}{}", fmt::ref_of(g, "G")), w, cx)))
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Group {
    Waiting,
    Moving,
}

fn group_head(t: &Theme, group: Group) -> Div {
    let (title, color) = match group {
        Group::Waiting => ("WAITING ON YOU", t.warn_fg),
        Group::Moving => ("IN PROGRESS", t.muted),
    };
    div().flex().flex_none().items_end().h(px(HEAD_H)).px(px(8.)).pb(px(2.)).text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(color).child(title)
}

/// Which heading stays at the list's top once it has scrolled by `scrolled`, and how far the next
/// one has pushed it up. `second` is the second heading's place in the list.
fn stuck_head(scrolled: f32, first: Group, second: Option<f32>) -> Option<(Group, f32)> {
    if scrolled <= 0. {
        return None;
    }
    Some(match second.map(|y| y - scrolled) {
        Some(y) if y <= 0. => (Group::Moving, 0.),
        Some(y) if y < HEAD_H => (first, y - HEAD_H),
        _ => (first, 0.),
    })
}

/// The heading of the group the list's top is inside, over the goals that scroll under it.
fn sticky_head(t: &Theme, scroll: &ScrollHandle, (first, second): (Group, Option<usize>)) -> Option<Div> {
    let top = scroll.bounds().top();
    let second = second.and_then(|ix| scroll.bounds_for_item(ix)).map(|b| f32::from(b.top() - top));
    let (group, push) = stuck_head(-f32::from(scroll.offset().y), first, second)?;
    let head = div().absolute().top(px(push)).left_0().right_0().px(px(8.)).bg(bg(t)).block_mouse_except_scroll().child(group_head(t, group));
    Some(div().absolute().top_0().left_0().right_0().h(px(HEAD_H)).overflow_hidden().child(head))
}

/// The project filter's button, and the clear button while a project is set.
fn filter_bar(m: &mut MainWindow, t: &Theme, projects: &[(String, usize)], filter: Option<&str>, all: usize, cx: &mut Context<MainWindow>) -> Div {
    let open = m.menu_open(PROJECT_MENU);
    let on = filter.is_some();
    let hover = (t.hover_overlay, t.text);
    let label = filter.map_or("All projects".to_string(), str::to_string);
    let button = focus::stop(t, div().id("project-filter"))
        .debug_selector(|| PROJECT_MENU.into())
        .node(Role::Button, format!("Project filter: {}", filter.unwrap_or("all projects")))
        .aria_expanded(open.is_some())
        .relative()
        .flex()
        .min_w_0()
        .items_center()
        .gap(px(6.))
        .min_h(px(28.))
        .px(px(8.))
        .rounded(px(6.))
        .text_size(px(12.))
        .text_color(if on { t.text } else { t.muted })
        .cursor_pointer()
        .when(on, |d| d.bg(t.card).font_weight(FontWeight::BOLD).shadow(ring(t)))
        .when(!on && open.is_some(), |d| d.bg(hover.0).text_color(hover.1))
        .when(!on, |d| d.hover(move |s| s.bg(hover.0).text_color(hover.1)))
        .tooltip(kit::tip("Show one project's goals"))
        .on_click(cx.listener(|m, e: &ClickEvent, _, cx| m.toggle_menu(PROJECT_MENU, e.position(), cx)))
        .child(kit::anchor(PROJECT_MENU))
        .child(icon(SideIcon::Filter, 14., if on { t.accent } else { t.muted }))
        .child(div().min_w_0().truncate().child(label))
        .child(div().flex_none().child(icon(SideIcon::ChevronDown, 12., t.muted)));
    let mut bar = div().flex().flex_none().items_center().gap(px(4.)).px(px(8.)).pt(px(4.)).child(button);
    if on {
        bar = bar.child(
            focus::stop(t, div().id("clear-filter"))
                .debug_selector(|| "active-goals.clear-filter".into())
                .node(Role::Button, "Show all projects")
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(px(28.))
                .rounded(px(6.))
                .cursor_pointer()
                .hover(move |s| s.bg(hover.0))
                .tooltip(kit::tip("Show all projects"))
                .on_click(cx.listener(|m, _, _, cx| choose_project(m, None, cx)))
                .child(icon(SideIcon::X, 14., t.muted)),
        );
    }
    if let Some(at) = open {
        bar = bar.child(project_menu(t, projects, filter, all, at, cx));
    }
    bar
}

fn choose_project(m: &mut MainWindow, p: Option<String>, cx: &mut Context<MainWindow>) {
    m.menu = None;
    let words = match &p {
        Some(p) => format!("Showing {p}'s goals"),
        None => "Showing every project".to_string(),
    };
    m.sidebar.set_project(p);
    m.toast(words, false, cx);
    cx.notify();
}

/// The projects with goals in progress, to narrow the list to one.
fn project_menu(t: &Theme, projects: &[(String, usize)], filter: Option<&str>, all: usize, at: Point<Pixels>, cx: &mut Context<MainWindow>) -> AnyElement {
    let item = |id: SharedString, label: String, count: usize, on: bool| {
        let h = t.panel_2;
        focus::stop(t, div().id(id))
            .node(Role::MenuItemRadio, label.clone())
            .aria_selected(on)
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(28.))
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(13.))
            .text_color(t.text)
            .cursor_pointer()
            .hover(move |s| s.bg(h))
            .child(div().flex_none().w(px(14.)).when(on, |d| d.child(icon(SideIcon::Check, 14., t.accent))))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(div().flex_none().text_size(px(12.)).text_color(t.muted).child(count.to_string()))
    };
    let mut menu = kit::menu_box(t, 220.)
        .id("project-menu")
        .node(Role::Menu, "Projects")
        .max_h(px(360.))
        .overflow_y_scroll()
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(item("project-all".into(), "All projects".into(), all, filter.is_none()).on_click(cx.listener(|m, _, _, cx| choose_project(m, None, cx))))
        .child(div().h(px(1.)).my(px(4.)).bg(t.border));
    for (n, (p, c)) in projects.iter().enumerate() {
        let pick = p.clone();
        menu = menu.child(item(SharedString::from(format!("project-{n}")), p.clone(), *c, filter == Some(p.as_str())).on_click(cx.listener(move |m, _, _, cx| choose_project(m, Some(pick.clone()), cx))));
    }
    kit::menu_under(PROJECT_MENU, kit::Align::Left, at, menu)
}

/// One goal on one line: its ref, its name and how far along it is. The rest is in its hover card.
fn goal_row(m: &mut MainWindow, t: &Theme, g: &Value, filter: Option<&str>, open: Option<&str>, cx: &mut Context<MainWindow>) -> AnyElement {
    let v = row_view(g, filter, &m.state_rc());
    let cur = open == Some(v.r.as_str());
    let (hover, text_2) = (t.hover_overlay, t.text_2);
    let key = format!("{GOAL_MENU}{}", v.r);
    let menu_at = m.menu_open(&key);
    let handle = m.goal_card.handle(&v.r, cx);
    let (go, menu_key, kb_key, kb_ref, pills) = (v.r.clone(), key.clone(), key.clone(), v.r.clone(), projects(g).len());
    let ends = v.end.iter().map(|(words, tone)| {
        div()
            .flex_none()
            .text_size(px(12.))
            .whitespace_nowrap()
            .when(*tone == Tone::Warn, |d| d.text_color(t.warn_fg))
            .when(*tone == Tone::Bad, |d| d.text_color(t.down))
            .child(words.clone())
    });
    let row = focus::stop(t, div().id(SharedString::from(format!("side-goal-{}", v.r))))
        .track_focus(&handle)
        .debug_selector(|| "active-goals.list.row".into())
        .node(Role::Link, v.label.clone())
        .aria_selected(cur)
        .aria_keyshortcuts("ArrowRight")
        .relative()
        .flex()
        .items_baseline()
        .gap(px(8.))
        .min_h(px(32.))
        .px(px(8.))
        .py(px(7.))
        .rounded(px(6.))
        .text_size(px(13.))
        .line_height(px(18.))
        .text_color(t.muted)
        .cursor_pointer()
        .when(cur, |d| d.bg(t.card).shadow(current(t)))
        .when(!cur, |d| d.hover(move |s| s.bg(hover).text_color(text_2)))
        .on_click(cx.listener(move |m, _, _, cx| crate::ui::goal::open(m, &go, false, cx)))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |m, e: &MouseDownEvent, _, cx| {
                cx.stop_propagation();
                m.menu = Some((menu_key.clone(), e.position));
                cx.notify();
            }),
        )
        .on_key_down(cx.listener(move |m, e: &KeyDownEvent, window, cx| {
            let k = &e.keystroke;
            if (k.key == "f10" && k.modifiers.shift) || k.key == "menu" {
                let at = kit::anchor_bounds(&kb_key).map_or(point(px(0.), px(0.)), |b| point(b.left() + px(8.), b.bottom()));
                m.menu = Some((kb_key.clone(), at));
                cx.stop_propagation();
                cx.notify();
            } else if goal_card::row_key(m, &kb_ref, pills, e, window, cx) {
                cx.stop_propagation();
            }
        }))
        .child(kit::anchor(key.clone()))
        .child(goal_card::spot(m, Some(v.r.clone())))
        // Four characters wide at least, so the names line up.
        .child(div().flex_none().min_w(px(29.)).text_size(px(12.)).font_family(t.mono_font.clone()).child(v.r.clone()))
        .child(div().flex_1().min_w_0().truncate().when(cur || v.stopped, |d| d.text_color(t.text)).child(v.name.clone()))
        .children(ends);
    let mut out = div().flex_none().child(row);
    if let Some(at) = menu_at {
        out = out.child(goal_menu(m, t, g, filter, at, cx));
    }
    out.into_any_element()
}

/// A goal's menu (right-click, Shift-F10 or the Menu key).
fn goal_menu(m: &MainWindow, t: &Theme, g: &Value, filter: Option<&str>, at: Point<Pixels>, cx: &mut Context<MainWindow>) -> AnyElement {
    let r = fmt::ref_of(g, "G");
    let id = i(g, "id");
    let item = |key: &'static str, label: String, hint: &str| {
        let h = t.panel_2;
        focus::stop(t, div().id(key))
            .node(Role::MenuItem, label.clone())
            .flex()
            .items_center()
            .gap(px(8.))
            .min_h(px(28.))
            .px(px(8.))
            .rounded(px(6.))
            .text_size(px(13.))
            .text_color(t.text)
            .cursor_pointer()
            .hover(move |s| s.bg(h))
            .child(div().flex_1().min_w_0().truncate().child(label))
            .child(div().flex_none().text_size(px(12.)).text_color(t.muted).child(hint.to_string()))
    };
    let (open_r, copy_r) = (r.clone(), r.clone());
    let mut menu = kit::menu_box(t, 220.)
        .id("goal-menu")
        .node(Role::Menu, format!("Goal {r}"))
        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(item("goal-menu-open", "Open goal".into(), "↩").on_click(cx.listener(move |m, _, _, cx| {
            m.menu = None;
            crate::ui::goal::open(m, &open_r, false, cx)
        })))
        .child(item("goal-menu-next", "Open its next task".into(), "").on_click(cx.listener(move |m, _, _, cx| {
            m.menu = None;
            open_next_task(m, id, cx)
        })));
    for (n, p) in projects(g).into_iter().enumerate() {
        let (label, pick) = if filter == Some(p) { ("Show all projects".to_string(), None) } else { (format!("Show only {p}"), Some(p.to_string())) };
        menu = menu.child(item(["goal-menu-only-0", "goal-menu-only-1", "goal-menu-only-2", "goal-menu-only-3"][n.min(3)], label, "").on_click(cx.listener(move |m, _, _, cx| choose_project(m, pick.clone(), cx))));
    }
    let _ = m;
    let line = || div().h(px(1.)).my(px(4.)).bg(t.border);
    if !projects(g).is_empty() {
        menu = menu.child(line());
    }
    for (n, p) in projects(g).into_iter().enumerate() {
        let to = p.to_string();
        menu = menu.child(item(["goal-menu-project-0", "goal-menu-project-1", "goal-menu-project-2", "goal-menu-project-3"][n.min(3)], format!("Open project {p}"), "").on_click(cx.listener(move |m, _, _, cx| {
            m.menu = None;
            crate::ui::projects::open_for(m, &to, cx)
        })));
    }
    menu = menu.child(line()).child(item("goal-menu-copy", "Copy ref".into(), &kit::shortcut("C")).on_click(cx.listener(move |m, _, _, cx| {
        m.menu = None;
        crate::app::copy_text(m, &copy_r, cx)
    })));
    kit::popover(at, menu)
}

/// The goal's task most worth opening: one waiting on you, else one running, else the next
/// queued or planned. Its tasks come from the goal itself.
pub fn next_task(goal: &Value) -> Option<String> {
    let tasks = arr(goal, "tasks");
    ["needs", "working", "queued", "planned"].iter().find_map(|st| tasks.iter().find(|t| s(t, "status") == *st).map(|t| fmt::ref_of(t, "T")))
}

fn open_next_task(m: &mut MainWindow, id: i64, cx: &mut Context<MainWindow>) {
    let backend = m.backend.clone();
    let path = format!("goals/G{id}");
    cx.spawn(async move |this, cx| {
        let v = cx.background_executor().spawn(async move { backend.get(&path, &[]).ok() }).await;
        let _ = this.update(cx, |m, cx| match v.as_ref().and_then(next_task) {
            Some(t) => m.open_task(t, cx),
            None => m.toast("No task to open in this goal", false, cx),
        });
    })
    .detach();
}

/// The other pages: a strip of icons, or a list with their names. The chevron swaps them.
fn pages_strip(m: &MainWindow, t: &Theme, links: Vec<PageLink>, cx: &mut Context<MainWindow>) -> Div {
    let open = m.sidebar.pages_open;
    let side = bg(t);
    let hover = (t.hover_overlay, t.text);
    let fold = focus::stop(t, div().id("page-names"))
        .debug_selector(|| "pages.page-names".into())
        .node(Role::Button, "Page names")
        .aria_expanded(open)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .w(px(24.))
        .h(px(if open { 28. } else { 32. }))
        .ml(px(4.))
        .rounded(px(6.))
        .cursor_pointer()
        .hover(move |s| s.bg(hover.0))
        .tooltip(kit::tip(if open { "Hide page names" } else { "Show page names" }))
        .on_click(cx.listener(move |m, _, _, cx| {
            m.sidebar.set_pages_open(!open);
            cx.notify();
        }))
        .child(icon(if open { SideIcon::ChevronDown } else { SideIcon::Chevron }, 16., t.muted));
    let mut body = div().flex().flex_1().min_w_0();
    if open {
        let mut list = div().debug_selector(|| "pages.names".into()).flex().flex_col().flex_1().min_w_0();
        for p in links {
            let to = p.to.clone();
            let loud = p.loud && p.count.is_some();
            list = list.child(
                focus::stop(t, div().id(SharedString::from(format!("page-name-{}", p.id))))
                    .debug_selector(|| "pages.names.row".into())
                    .node(Role::Link, p.name())
                    .aria_selected(p.on)
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .h(px(28.))
                    .px(px(8.))
                    .rounded(px(6.))
                    .text_size(px(13.))
                    .text_color(if p.on { t.text } else { t.text_2 })
                    .cursor_pointer()
                    .when(p.on, |d| d.bg(t.card).shadow(current(t)).font_weight(FontWeight::BOLD))
                    .when(!p.on, |d| d.hover(move |s| s.bg(hover.0).text_color(hover.1)))
                    .tooltip(kit::tip(p.tip()))
                    .on_click(cx.listener(move |m, _, _, cx| m.go(to.clone(), cx)))
                    .child(icon(p.icon, 16., if p.on { t.accent } else { t.muted }))
                    .child(div().flex_1().min_w_0().truncate().child(p.label))
                    .children(p.count.map(|n| {
                        div().flex_none().text_size(px(12.)).text_color(if loud { t.warn_fg } else { t.muted }).when(loud, |d| d.font_weight(FontWeight::BOLD)).child(n.to_string())
                    })),
            );
        }
        body = body.child(list);
    } else {
        let mut strip = div().debug_selector(|| "pages.icons".into()).flex().flex_1().min_w_0().justify_between();
        for p in links {
            let to = p.to.clone();
            let badge = p.count.filter(|_| p.loud);
            strip = strip.child(
                focus::stop(t, div().id(SharedString::from(format!("page-icon-{}", p.id))))
                    .debug_selector(|| "pages.icons.row".into())
                    .node(Role::Link, p.name())
                    .aria_selected(p.on)
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(px(32.))
                    .rounded(px(6.))
                    .cursor_pointer()
                    .when(p.on, |d| d.bg(t.card).shadow(ring(t)))
                    .when(!p.on, |d| d.hover(move |s| s.bg(hover.0)))
                    .tooltip(kit::tip(p.tip()))
                    .on_click(cx.listener(move |m, _, _, cx| m.go(to.clone(), cx)))
                    .child(icon(p.icon, 16., if p.on { t.accent } else { t.muted }))
                    .children(badge.map(|n| {
                        div()
                            .absolute()
                            .top(px(-2.))
                            .right(px(-4.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .min_w(px(16.))
                            .h(px(16.))
                            .px(px(4.))
                            .rounded(px(8.))
                            .bg(t.warn)
                            .shadow(vec![BoxShadow { color: side, offset: point(px(0.), px(0.)), blur_radius: px(0.), spread_radius: px(2.), inset: false }])
                            .text_color(t.on_status)
                            .text_size(px(11.))
                            .font_weight(FontWeight::BOLD)
                            .child(n.to_string())
                    })),
            );
        }
        body = body.child(strip);
    }
    div().debug_selector(|| "pages".into()).flex().flex_none().items_start().border_t_1().border_color(t.border).px(px(8.)).py(px(4.)).child(body).child(fold)
}

/// What a drag of the panel's edge carries.
pub struct PanelDrag;

struct NoGhost;

impl Render for NoGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// The panel's right edge: drag it (240 to 420 px), double-click or Return to go back to the
/// default, arrow keys to nudge it, Home and End for the narrowest and widest. Drawn over the
/// page's margin, so the shell places it after the page.
pub fn divider(m: &MainWindow, t: &Theme, window: &Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let w = width_in(m, window);
    let (accent, ring) = (t.accent, t.focus_ring);
    let shown = w.round().to_string();
    focus::stop(t, div().id("panel-divider"))
        .debug_selector(|| "panel.divider".into())
        .node(Role::Splitter, "Panel width")
        .aria_orientation(Orientation::Vertical)
        .aria_value(shown)
        .aria_min_numeric_value(MIN_W as f64)
        .aria_max_numeric_value(MAX_W as f64)
        .aria_numeric_value(w.round() as f64)
        .group("panel-divider")
        .absolute()
        .top_0()
        .bottom_0()
        .left(px(w - 8.))
        .w(px(24.))
        .cursor(CursorStyle::ResizeLeftRight)
        .focus_visible(move |s| s.shadow(Vec::new()).border_color(ring))
        .tooltip(kit::tip("Drag to resize · double-click to reset"))
        .on_click(cx.listener(|m, e: &ClickEvent, _, cx| {
            if e.click_count() == 2 || matches!(e, ClickEvent::Keyboard(_)) {
                m.sidebar.set_width(None, true);
                cx.notify();
            }
        }))
        .on_key_down(cx.listener(move |m, e: &KeyDownEvent, window, cx| {
            let now = width_in(m, window);
            let to = match e.keystroke.key.as_str() {
                "left" => now - KEY_STEP,
                "right" => now + KEY_STEP,
                "home" => MIN_W,
                "end" => MAX_W,
                _ => return,
            };
            m.sidebar.set_width(Some(to), true);
            cx.stop_propagation();
            cx.notify();
        }))
        .on_drag(PanelDrag, |_, _, _, cx| cx.new(|_| NoGhost))
        .child(div().absolute().top_0().bottom_0().left(px(7.)).w(px(2.)).group_hover("panel-divider", move |s| s.bg(accent)))
        .into_any_element()
}

/// The panel's width while its edge is dragged: where the pointer is, as the panel starts at
/// the window's left edge.
pub fn dragged(m: &mut MainWindow, e: &DragMoveEvent<PanelDrag>, cx: &mut Context<MainWindow>) {
    let to = f32::from(e.event.position.x).clamp(MIN_W, MAX_W);
    if m.sidebar.chosen != Some(to.round()) {
        m.sidebar.set_width(Some(to), false);
        cx.notify();
    }
}

/// The drag ended: keep the width.
pub fn dropped(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let w = m.sidebar.chosen;
    m.sidebar.set_width(w, true);
    cx.notify();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::fmt::i;
    use serde_json::{Value, json};

    fn ago(mins: i64) -> String {
        (crate::fmt::now() - chrono::Duration::minutes(mins)).to_rfc3339()
    }

    fn end(g: &Value, filter: Option<&str>) -> Vec<(String, Tone)> {
        row_view(g, filter, &Value::Null).end
    }

    #[::core::prelude::v1::test]
    fn every_goal_in_progress_is_listed_running_or_not() {
        let goals = vec![
            json!({"id": 1, "done": 2, "total": 6, "active": 1, "needs": 0}),
            json!({"id": 2, "done": 0, "total": 2, "active": 0, "needs": 0}),
            json!({"id": 3, "done": 0, "total": 4, "active": 1, "needs": 1}),
            json!({"id": 4, "done": 4, "total": 9, "active": 2, "needs": 0}),
            json!({"id": 5, "done": 1, "total": 3, "active": 1, "needs": 0, "paused": true}),
            json!({"id": 6, "done": 3, "total": 8, "active": 0, "needs": 0, "prs_open": [12]}),
        ];
        let ids: Vec<i64> = active_goals(&goals).iter().map(|g| i(g, "id")).collect();
        // G3 waits on an answer: it comes first.
        assert_eq!(ids, vec![3, 6, 4, 1]);
    }

    #[::core::prelude::v1::test]
    fn stopped_goals_stay_first_and_say_what_stopped_them() {
        let goals = vec![
            json!({"id": 1, "done": 2, "total": 6, "active": 1, "needs": 0}),
            json!({"id": 2, "done": 2, "total": 6, "active": 0, "needs": 0, "stop": {"kind": "held", "wave": 2}}),
            json!({"id": 3, "done": 1, "total": 4, "active": 1, "needs": 0, "stop": {"kind": "failed", "wave": 1, "tasks": ["T4"]}}),
            json!({"id": 4, "done": 0, "total": 3, "active": 0, "needs": 0, "after": ["G1"], "after_blocker": "Its goal runs after G1 (One), which isn't finished yet"}),
        ];
        let list = active_goals(&goals);
        assert_eq!(list.iter().map(|g| i(g, "id")).collect::<Vec<_>>(), vec![3, 2, 1]);
        assert_eq!(list.iter().filter(|g| stop::of(g).is_some()).count(), 2);
        assert_eq!(end(&goals[1], None), [("Held".to_string(), Tone::Quiet)]);
        assert_eq!(end(&goals[2], None), [("Failed".to_string(), Tone::Bad)]);
        assert_eq!(end(&goals[3], None), [("After G1".to_string(), Tone::Quiet)]);
        assert!(!stale(&json!({"active": 0, "needs": 0, "last_update": ago(600), "stop": {"kind": "held", "wave": 1}})));
    }

    #[::core::prelude::v1::test]
    fn a_running_goal_goes_stale_sooner_than_one_in_review() {
        let goal = |active: i64, mins: i64| -> Value { json!({"active": active, "needs": 0, "last_update": ago(mins)}) };
        assert!(!stale(&goal(1, 20)));
        assert!(stale(&goal(1, 45)));
        assert!(!stale(&goal(0, 45)));
        assert!(stale(&goal(0, 180)));
    }

    #[::core::prelude::v1::test]
    fn a_goal_waiting_on_you_or_with_no_update_is_never_stale() {
        assert!(!stale(&json!({"active": 1, "needs": 1, "last_update": ago(600)})));
        assert!(!stale(&json!({"active": 1, "needs": 0})));
        assert!(!stale(&json!({"active": 0, "needs": 0, "hand_closed": 1, "last_update": ago(600)})), "closed terminals are yours to restart");
    }

    #[::core::prelude::v1::test]
    fn the_panel_grows_with_the_window_but_never_past_two_fifths_of_it() {
        assert_eq!(width(900., None), 280.);
        assert_eq!(width(1279., None), 280.);
        assert_eq!(width(1280., None), 320.);
        assert_eq!(width(1440., None), 320.);
        assert_eq!(width(1680., None), 360.);
        assert_eq!(width(600., None), 240., "40 % of a narrow window");
        assert_eq!(width(1440., Some(400.)), 400., "a dragged width wins");
        assert_eq!(width(900., Some(420.)), 360., "but still leaves the page the most room");
    }

    #[::core::prelude::v1::test]
    fn a_dragged_width_stays_between_240_and_420_and_is_remembered() {
        crate::prefs::reset();
        let mut st = State::default();
        st.set_width(Some(100.), true);
        assert_eq!(st.chosen, Some(MIN_W));
        st.set_width(Some(999.), true);
        assert_eq!(st.chosen, Some(MAX_W));
        st.set_width(Some(301.4), true);
        assert_eq!(State::load().chosen, Some(301.));
        st.set_width(None, true);
        assert_eq!(State::load().chosen, None, "reset forgets it");
    }

    #[::core::prelude::v1::test]
    fn the_filter_lists_projects_by_how_many_goals_they_have() {
        let goals = [
            json!({"id": 1, "project": "purah"}),
            json!({"id": 2, "projects": ["addison", "purah"]}),
            json!({"id": 3, "project": "sip"}),
            json!({"id": 4, "project": "addison"}),
            json!({"id": 5, "project": ""}),
        ];
        let refs: Vec<&Value> = goals.iter().collect();
        assert_eq!(projects_of(&refs), vec![("addison".to_string(), 2), ("purah".to_string(), 2), ("sip".to_string(), 1)]);
        assert_eq!(filter_on(Some("sip"), &projects_of(&refs)), Some("sip"));
        assert_eq!(filter_on(Some("gone"), &projects_of(&refs)), None, "a project with nothing in progress shows everything");
    }

    #[::core::prelude::v1::test]
    fn a_filter_keeps_goals_waiting_on_you_and_the_open_goal() {
        let goals = [
            json!({"id": 1, "project": "purah"}),
            json!({"id": 2, "project": "sip", "stop": {"kind": "held", "wave": 1}}),
            json!({"id": 3, "project": "sip"}),
            json!({"id": 4, "project": "zonai"}),
        ];
        let refs: Vec<&Value> = goals.iter().collect();
        let ids = |v: Vec<&Value>| v.iter().map(|g| i(g, "id")).collect::<Vec<_>>();
        assert_eq!(ids(narrowed(&refs, None, None)), vec![1, 2, 3, 4]);
        assert_eq!(ids(narrowed(&refs, Some("purah"), None)), vec![1, 2]);
        assert_eq!(ids(narrowed(&refs, Some("purah"), Some("G4"))), vec![1, 2, 4]);
    }

    #[::core::prelude::v1::test]
    fn a_row_ends_with_its_count_and_its_name_for_screen_readers_says_the_rest() {
        let g = json!({"id": 338, "name": "Get it measured", "projects": ["addison", "purah"], "done": 19, "total": 20, "active": 1, "prs_open": [4], "last_update": ago(3)});
        let v = row_view(&g, None, &Value::Null);
        assert_eq!(v.end, [("19/20".to_string(), Tone::Quiet)]);
        assert!(!v.stopped);
        assert_eq!(v.label, "G338 Get it measured, addison + purah, 19 of 20, 1 in review, 3m ago");
        let asks = json!({"id": 341, "name": "App fixes", "project": "taskboard", "done": 2, "total": 7, "needs": 1, "stop": {"kind": "answer", "wave": 1, "tasks": ["T5"]}});
        let state = json!({"columns": {"needs": [{"goal": {"ref": "G341"}, "status": "needs", "needs_reason": "question", "question": "Which logo?"}]}});
        let v = row_view(&asks, None, &state);
        assert!(v.stopped, "its name stands out");
        assert_eq!(v.end, [("2/7".to_string(), Tone::Quiet)]);
        assert_eq!(v.label, "G341 App fixes, taskboard, 2 of 7, Asks you, Which logo?");
        let stuck = row_view(&json!({"id": 9, "name": "N", "project": "p", "done": 0, "total": 1, "active": 1, "last_update": ago(48)}), None, &Value::Null);
        assert_eq!(stuck.end, [("Stuck 48m".to_string(), Tone::Warn)]);
        assert_eq!(stuck.label, "G9 N, p, 0 of 1, looks stuck, 48m ago");
    }

    #[::core::prelude::v1::test]
    fn under_a_filter_a_row_from_another_project_names_it_instead_of_the_count() {
        let asks = json!({"id": 1, "projects": ["sip", "purah"], "done": 2, "total": 7, "needs": 1});
        assert_eq!(end(&asks, Some("purah")), [("2/7".to_string(), Tone::Quiet)]);
        assert_eq!(end(&asks, Some("zonai")), [("sip".to_string(), Tone::Quiet)]);
        let failed = json!({"id": 2, "project": "sip", "done": 1, "total": 4, "stop": {"kind": "failed", "wave": 1, "tasks": ["T4"]}});
        assert_eq!(end(&failed, Some("zonai")), [("sip".to_string(), Tone::Quiet), ("Failed".to_string(), Tone::Bad)]);
    }

    #[::core::prelude::v1::test]
    fn the_heading_at_the_top_is_the_group_the_list_is_inside() {
        assert_eq!(stuck_head(0., Group::Waiting, Some(100.)), None, "nothing scrolled");
        assert_eq!(stuck_head(40., Group::Waiting, Some(100.)), Some((Group::Waiting, 0.)));
        assert_eq!(stuck_head(90., Group::Waiting, Some(100.)), Some((Group::Waiting, 10. - HEAD_H)), "the next heading pushes it up");
        assert_eq!(stuck_head(100., Group::Waiting, Some(100.)), Some((Group::Moving, 0.)));
        assert_eq!(stuck_head(40., Group::Moving, None), Some((Group::Moving, 0.)));
    }

    #[::core::prelude::v1::test]
    fn the_next_task_is_the_one_waiting_on_you_then_the_running_one() {
        let g = json!({"tasks": [
            {"id": 1, "status": "done"}, {"id": 2, "status": "planned"}, {"id": 3, "status": "working"}, {"id": 4, "status": "needs"}]});
        assert_eq!(next_task(&g).as_deref(), Some("T4"));
        assert_eq!(next_task(&json!({"tasks": [{"id": 2, "status": "planned"}, {"id": 3, "status": "working"}]})).as_deref(), Some("T3"));
        assert_eq!(next_task(&json!({"tasks": [{"id": 1, "status": "done"}]})), None);
    }
}

/// The panel in a window (kept apart: the kit's `test` would shadow the built-in one).
#[cfg(test)]
mod in_window {
    use super::State;

    /// The panel's width follows the window, the status line stays on screen at the shortest
    /// window, and Settings is a 28px icon at its end.
    #[gpui_kit::test]
    fn the_panel_follows_the_window_and_settings_is_an_icon(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{VisualTestContext, px, size};
        let (w, _rec) = crate::parity::window(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        let draw = |cx: &mut VisualTestContext, wide: f32, high: f32| {
            cx.simulate_resize(size(px(wide), px(high)));
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            (cx.debug_bounds("panel").expect("the panel"), cx.debug_bounds("status.settings").expect("the Settings icon"))
        };
        let (panel, gear) = draw(cx, 1440., 900.);
        assert_eq!(panel.size.width, px(320.));
        assert_eq!((gear.size.width, gear.size.height), (px(28.), px(28.)), "a square icon button, not a word");
        assert!(gear.right() <= panel.right() && gear.bottom() <= px(900.));
        let (panel, gear) = draw(cx, 900., 560.);
        assert_eq!(panel.size.width, px(280.));
        assert!(gear.bottom() <= px(560.), "the status line stays on screen in a short window");
        for name in ["title-bar.search", "needs-you.row", "pages.icons", "pages.page-names", "status.health", "panel.divider"] {
            assert!(cx.debug_bounds(name).is_some(), "{name} shows");
        }

        w.update(cx, |m, _, _| m.sidebar.set_width(Some(400.), false)).unwrap();
        assert_eq!(draw(cx, 1440., 900.).0.size.width, px(400.), "a dragged width");
        assert_eq!(draw(cx, 900., 560.).0.size.width, px(360.), "never past 40 % of the window");
        w.update(cx, |m, _, _| m.sidebar.set_width(None, false)).unwrap();
        assert_eq!(draw(cx, 1440., 900.).0.size.width, px(320.), "reset to the default");
    }

    /// The fold swaps the icon strip for the pages with their names, and stays as it was left.
    #[gpui_kit::test]
    fn the_pages_show_their_names_when_unfolded(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{VisualTestContext, px, size};
        let (w, _rec) = crate::parity::window(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        cx.simulate_resize(size(px(1440.), px(900.)));
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            (cx.debug_bounds("pages.icons").is_some(), cx.debug_bounds("pages.names").is_some())
        };
        assert_eq!(draw(cx), (true, false));
        w.update(cx, |m, _, _| m.sidebar.set_pages_open(true)).unwrap();
        assert_eq!(draw(cx), (false, true));
        assert!(State::load().pages_open, "remembered");
    }
}

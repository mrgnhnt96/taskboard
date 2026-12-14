//! The Goal page body as two lists that draw only what's in view: the wave cards, one item per
//! card head and task row, and the aside, one item per section piece, note and open issue. Below
//! `STACK_BELOW` wide the two make one list, the aside under the waves, so the work keeps its width.
//!
//! The goal carries its newest page of notes and their total; older pages are fetched by cursor
//! as the aside nears its end, the same way the task panel's Full log pages.

use super::*;

/// How many older notes one fetch asks for (the goal itself carries the newest `NOTE_PAGE`).
const NOTE_PAGE: usize = 100;
/// Fetch the next page once the aside is scrolled within this many items of the notes' end.
const NOTE_AHEAD: usize = 20;
/// Narrower than this, the aside stacks under the waves.
const STACK_BELOW: f32 = 1180.;
/// The body's side padding and, side by side, the gap and the aside beside the waves.
const BODY_X: f32 = 36.;
const ASIDE_W: f32 = 330.;
const ASIDE_GAP: f32 = 16.;

#[derive(Default)]
pub struct Lists {
    waves: Option<Body>,
    aside: Option<Body>,
    /// The waves then the aside, as one list for a narrow window.
    stack: Option<Body>,
    /// The window was narrower than `STACK_BELOW` when the lists last drew.
    narrow: bool,
    /// The waves column was narrower than `waves::ROWS_STACK_BELOW`: task rows take two lines.
    pub stack_rows: bool,
    cards: Rc<Vec<waves::Card>>,
    /// What the waves list says when nothing is left under the chip or the search.
    empty: SharedString,
    /// The chips over the waves, when the goal is big enough for them.
    pub bar: Option<Bar>,
    wave_items: Rc<Vec<WItem>>,
    aside_items: Rc<Vec<AItem>>,
    issues: Rc<Vec<Issue>>,
    attached: Rc<attached::Rollup>,
    notes: Notes,
    cache: NoteCache,
    /// The goal answer and the view the items were built from: the same again draws them as
    /// they are.
    built: Option<(Rc<Value>, View)>,
}

/// The chips over the waves: each one's count, the one picked, and the first wave not done
/// (its number and its head's item) when it sits under other cards.
#[derive(Clone, Debug, PartialEq)]
pub struct Bar {
    pub counts: [usize; 6],
    pub show: waves::Show,
    pub jump: Option<(i64, usize)>,
}

/// What, besides the goal answer, decides the items.
#[derive(Clone, PartialEq)]
struct View {
    notes_open: bool,
    note_filter: Option<&'static str>,
    devices_open: bool,
    backlog_view: bool,
    att_filter: attached::Filter,
    att_wave: HashMap<String, String>,
    notes_rev: u64,
    show: Option<waves::Show>,
    folds: HashMap<String, bool>,
    backlog_open: bool,
    q: String,
}

impl View {
    fn of(m: &MainWindow) -> View {
        let p = &m.goal_page;
        View { notes_open: p.notes_open, note_filter: p.note_filter, devices_open: p.devices_open, backlog_view: p.backlog_view, att_filter: p.att_filter, att_wave: p.att_wave.clone(), notes_rev: p.lists.cache.rev, show: p.show.get(&p.for_goal).copied(), folds: p.folds.clone(), backlog_open: p.backlog_open, q: p.q.clone() }
    }
}

struct Body {
    state: ListState,
    keys: Vec<String>,
}

impl Body {
    /// Keep the list's items in step with `keys`: what changed between the common start and end
    /// is spliced, so the place scrolled to stays put.
    fn sync(slot: &mut Option<Body>, keys: Vec<String>) {
        let Some(b) = slot else {
            *slot = Some(Body { state: ListState::new(keys.len(), ListAlignment::Top, px(800.)), keys });
            return;
        };
        if b.keys == keys {
            return;
        }
        let head = b.keys.iter().zip(&keys).take_while(|(a, c)| a == c).count();
        let room = b.keys.len().min(keys.len()) - head;
        let tail = b.keys.iter().rev().zip(keys.iter().rev()).take(room).take_while(|(a, c)| a == c).count();
        b.state.splice(head..b.keys.len() - tail, keys.len() - head - tail);
        b.keys = keys;
    }
}

/// The notes as the aside shows them: those fetched so far under the kind filter.
#[derive(Default)]
pub struct Notes {
    /// Every note the goal has, fetched or not.
    pub total: usize,
    /// The kinds among the notes fetched so far.
    pub groups: Vec<&'static str>,
    pub filter: Option<&'static str>,
    pub shown: Rc<Vec<NoteItem>>,
    /// Older notes are still to come.
    pub more: bool,
}

#[derive(Default)]
struct NoteCache {
    goal: String,
    /// The goal's page last merged in, so an unchanged one isn't merged again.
    seen: Value,
    rows: Vec<Value>,
    /// The board has nothing older.
    done: bool,
    loading: bool,
    /// Counts each change to `rows`.
    rev: u64,
}

impl NoteCache {
    /// Take in the goal's newest page: the whole list when it holds every note, else merged into
    /// the older pages fetched before it.
    fn take(&mut self, page: &[Value], total: usize) {
        if total <= page.len() {
            self.rows = page.to_vec();
            self.rows.sort_by(note_order);
            self.done = true;
            self.rev += 1;
        } else {
            self.add(page.iter().cloned());
        }
    }

    /// Add notes, a newer copy replacing the one held, keeping the board's order.
    fn add(&mut self, new: impl IntoIterator<Item = Value>) {
        for n in new {
            match self.rows.iter_mut().find(|o| o["id"] == n["id"]) {
                Some(o) => *o = n,
                None => self.rows.push(n),
            }
        }
        self.rows.sort_by(note_order);
        self.rev += 1;
    }
}

#[derive(Clone, Copy)]
enum WItem {
    /// The page's top: breadcrumb, header, bands and plan review.
    Top,
    /// The chips and search over the cards.
    Chips,
    /// Piece `k` of card `c`.
    Piece(usize, usize),
    /// Nothing left under the chip picked or the search.
    Empty,
    /// The space under the last card.
    End,
}

#[derive(Clone, Copy)]
enum AItem {
    How,
    NotesHead,
    Note(usize),
    NotesMore,
    Att(usize),
    Devices,
    Bits,
    BacklogHead(usize, usize),
    /// The `k`th issue shown, and whether it's the section's last piece.
    Issue(usize, bool),
    BacklogMore(usize),
    /// The space under the aside.
    End,
}

/// Bring the lists, the notes and their items up to date with goal `g`, and fetch older notes
/// when the aside nears their end. The items are built again only for a new answer or view.
pub fn sync(m: &mut MainWindow, g: &Rc<Value>, cx: &mut Context<MainWindow>) {
    let l = &mut m.goal_page.lists;
    let total = notes_total(g);
    if !l.built.as_ref().is_some_and(|(b, _)| Rc::ptr_eq(b, g)) {
        let gr = fmt::ref_of(g, "G");
        if l.cache.goal != gr {
            l.cache = NoteCache { goal: gr, ..Default::default() };
        }
        let seen = json!([g["notes"], total]);
        if l.cache.seen != seen {
            l.cache.take(arr(g, "notes"), total);
            l.cache.seen = seen;
        }
    }
    reveal_wave(m, g);
    let view = View::of(m);
    let l = &m.goal_page.lists;
    if !l.built.as_ref().is_some_and(|(b, v)| Rc::ptr_eq(b, g) && *v == view) {
        build(m, g, total, view);
    }
    scroll_to_wave(m);
    load_older_notes(m, cx);
}

/// The page was opened at a wave a fold or the chip hides: open its fold (and its run's) for now,
/// and go to All when the chip leaves it out, so the scroll below finds its card.
fn reveal_wave(m: &mut MainWindow, g: &Value) {
    let Some(w) = m.goal_page.at_wave else { return };
    let p = &mut m.goal_page;
    let raw = waves::cards(g);
    let show = p.show.get(&p.for_goal).copied().unwrap_or_else(|| waves::default_show(&waves::counts(&raw)));
    let (keys, all) = waves::reveal(&raw, show, w);
    for k in keys {
        p.folds.insert(k, true);
    }
    if all {
        p.show.insert(p.for_goal.clone(), waves::Show::All);
    }
}

/// Scroll the waves (and the stacked list, whose first items are the same) to item `ix`.
pub fn scroll_waves_to(m: &mut MainWindow, ix: usize) {
    let l = &m.goal_page.lists;
    for b in [&l.waves, &l.stack].into_iter().flatten() {
        b.state.scroll_to(ListOffset { item_ix: ix, offset_in_item: px(0.) });
    }
}

/// The page was opened at a wave: put that wave's card at the top of the waves list, and of the
/// stacked list too (its first items are the same wave pieces), then forget the ask. A wave the
/// goal doesn't have leaves the lists at the top.
fn scroll_to_wave(m: &mut MainWindow) {
    let Some(w) = m.goal_page.at_wave.take() else { return };
    let l = &m.goal_page.lists;
    let key = format!("w{w}");
    let Some(c) = l.cards.iter().position(|c| c.key == key) else { return };
    let Some(ix) = l.wave_items.iter().position(|x| matches!(x, WItem::Piece(cc, 0) if *cc == c)) else { return };
    scroll_waves_to(m, ix);
}

fn notes_total(g: &Value) -> usize {
    g["notes_total"].as_u64().map_or(arr(g, "notes").len(), |n| n as usize)
}

fn build(m: &mut MainWindow, g: &Rc<Value>, total: usize, view: View) {
    let l = &mut m.goal_page.lists;
    // The rows are already in the board's order, so each lines up with its item.
    let items = note_items(&l.cache.rows);
    let groups = note_groups(&items);
    let filter = m.goal_page.note_filter.filter(|k| groups.contains(k));
    let (ids, shown): (Vec<String>, Vec<NoteItem>) = l.cache.rows.iter().zip(items).filter(|(_, x)| filter.is_none_or(|k| x.group == k)).map(|(n, x)| (format!("{}:{}", n["id"], s(n, "text").len()), x)).unzip();
    l.notes = Notes { total, groups, filter, shown: Rc::new(shown), more: total > l.cache.rows.len() && !l.cache.done };

    // The wave cards, under the chip picked and the search, with done waves folded unless searching.
    let raw = waves::cards(g);
    let all = waves::counts(&raw);
    let picked = view.show;
    let show = picked.unwrap_or_else(|| if view.q.is_empty() { waves::default_show(&all) } else { waves::Show::All });
    let found = waves::search(raw, &view.q);
    let counts = waves::counts(&found);
    let cards = waves::shape(found, show, &view.folds, view.q.is_empty());
    let chips = all[5] >= waves::CHIPS_FROM || picked.is_some_and(|p| p != waves::Show::All) || !view.q.is_empty();
    let mut wi = vec![WItem::Top];
    let mut wk = vec!["top".to_string()];
    if chips {
        wi.push(WItem::Chips);
        wk.push("chips".into());
    }
    for (c, card) in cards.iter().enumerate() {
        let head = (card.head.is_some() || card.gate.is_some()) as usize;
        for k in 0..waves::pieces(card) {
            wi.push(WItem::Piece(c, k));
            wk.push(match k.checked_sub(head) {
                Some(r) => format!("w:{}:{}", card.key, card.rows[r].r),
                None => format!("w:{}:head:{:?}", card.key, card.fold.as_ref().map(|f| f.1)),
            });
        }
    }
    let empty: SharedString = if !view.q.is_empty() { format!("No task matches “{}”.", view.q).into() } else { show.empty().into() };
    if cards.is_empty() && (show != waves::Show::All || !view.q.is_empty()) {
        wk.push(format!("empty:{empty}"));
        wi.push(WItem::Empty);
    }
    let live = cards.iter().position(|c| c.wave.is_some_and(|w| !w.1)).filter(|c| *c > 0);
    let jump = live.and_then(|c| Some((cards[c].wave?.0, wi.iter().position(|x| matches!(x, WItem::Piece(cc, 0) if *cc == c))?)));
    let bar = chips.then_some(Bar { counts, show, jump });
    wi.push(WItem::End);
    wk.push("end".into());

    // The aside's sections, top to bottom.
    let mut ai = vec![AItem::How];
    let mut ak = vec!["how".to_string()];
    if total > 0 {
        ai.push(AItem::NotesHead);
        ak.push(format!("notes:{}", m.goal_page.notes_open));
        if m.goal_page.notes_open {
            for (k, id) in ids.into_iter().enumerate() {
                ai.push(AItem::Note(k));
                ak.push(format!("note:{id}"));
            }
            if l.notes.more {
                ai.push(AItem::NotesMore);
                ak.push("notes-more".into());
            }
        }
    }
    let rollup = attached::rollup(g, m.goal_page.att_filter, m.goal_page.att_wave.get(s(g, "ref")).map(String::as_str));
    let att = attached::parts(&rollup);
    // The choices are in the keys so a new choice measures the pieces again.
    let choice = format!("{}:{:?}", rollup.wave.as_deref().unwrap_or(attached::ALL_WAVES), rollup.filter);
    for k in 0..att {
        ai.push(AItem::Att(k));
        ak.push(format!("att:{k}:{att}:{choice}"));
    }
    if g["devices"].is_object() {
        ai.push(AItem::Devices);
        ak.push(format!("devices:{}", m.goal_page.devices_open));
    }
    if !pool::bit_rows(g).is_empty() {
        ai.push(AItem::Bits);
        ak.push("bits".into());
    }
    // The backlog: folded until opened, narrowed by the search, which lists its matches.
    let every = open_issues(g);
    let total = every.len();
    let issues: Vec<Issue> = every.into_iter().filter(|x| issue_matches(x, &view.q)).collect();
    if total > 0 {
        let searching = !view.q.is_empty();
        ai.push(AItem::BacklogHead(issues.len(), total));
        ak.push(format!("backlog:{}:{total}:{}:{}", issues.len(), view.backlog_open, view.q));
        let open = view.backlog_open || searching;
        let shown = if !open { 0 } else if m.goal_page.backlog_view || searching { issues.len() } else { issues.len().min(BACKLOG_SHOWN) };
        let more = issues.len() - shown;
        for (k, Issue { r, .. }) in issues.iter().take(shown).enumerate() {
            ai.push(AItem::Issue(k, k + 1 == shown && more == 0));
            ak.push(format!("issue:{r}"));
        }
        if open && more > 0 {
            ai.push(AItem::BacklogMore(more));
            ak.push("backlog-more".into());
        }
    }
    ai.push(AItem::End);
    ak.push("end".into());

    let l = &mut m.goal_page.lists;
    l.cards = Rc::new(cards);
    l.empty = empty;
    l.bar = bar;
    l.wave_items = Rc::new(wi);
    l.aside_items = Rc::new(ai);
    l.issues = Rc::new(issues);
    l.attached = Rc::new(rollup);
    l.built = Some((g.clone(), view));
    let sk = wk[..wk.len() - 1].iter().chain(&ak).cloned().collect();
    Body::sync(&mut l.waves, wk);
    Body::sync(&mut l.aside, ak);
    Body::sync(&mut l.stack, sk);
}

/// How many of the stacked list's items are wave pieces: every wave item but the space under them.
fn wave_pieces(l: &Lists) -> usize {
    l.wave_items.len().saturating_sub(1)
}

/// The aside's item at the top of whichever list shows it.
fn aside_top(l: &Lists) -> Option<usize> {
    if l.narrow {
        let top = l.stack.as_ref()?.state.logical_scroll_top().item_ix;
        Some(top.saturating_sub(wave_pieces(l)))
    } else {
        Some(l.aside.as_ref()?.state.logical_scroll_top().item_ix)
    }
}

/// Fetch the next older page of notes when the aside is scrolled near their end.
fn load_older_notes(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    let l = &mut m.goal_page.lists;
    let Some(top) = aside_top(l) else { return };
    if !m.goal_page.notes_open || !l.notes.more || l.cache.loading {
        return;
    }
    let end = l.aside_items.iter().position(|x| matches!(x, AItem::NotesMore)).unwrap_or(0);
    if end > top + NOTE_AHEAD {
        return;
    }
    l.cache.loading = true;
    let gr = l.cache.goal.clone();
    let mut query = vec![("limit", NOTE_PAGE.to_string())];
    if let Some(id) = l.cache.rows.last().and_then(|n| n["id"].as_i64()) {
        query.push(("before", id.to_string()));
    }
    let (backend, path) = (m.backend.clone(), format!("goals/{gr}/notes"));
    cx.spawn(async move |this, cx| {
        let got = cx.background_executor().spawn(async move { backend.get(&path, &query) }).await;
        let _ = this.update(cx, |m, cx| {
            let c = &mut m.goal_page.lists.cache;
            // Another goal since: its cache started over and isn't waiting on this.
            if c.goal != gr {
                return;
            }
            c.loading = false;
            match got {
                Ok(v) => {
                    c.done = !v["more"].as_bool().unwrap_or(false);
                    c.add(arr(&v, "notes").iter().cloned());
                }
                // Stop asking; the notes already here stay.
                Err(_) => c.done = true,
            }
            cx.notify();
        });
    })
    .detach();
}

/// The two lists side by side under the header, or the one stacked list in a narrow window.
pub fn body(m: &mut MainWindow, window: &Window, cx: &mut Context<MainWindow>) -> Div {
    measure(m, window);
    let l = &m.goal_page.lists;
    let mut out = div().flex_1().min_h_0().flex().gap(px(ASIDE_GAP)).pt(px(20.)).px(px(BODY_X));
    out = if l.narrow { out.debug_selector(|| "goal-body-stacked".into()) } else { out.debug_selector(|| "goal-body-beside".into()) };
    waves::ensure_search(m, cx);
    let l = &m.goal_page.lists;
    let column = |body: List| div().debug_selector(|| "goal-waves-column".into()).flex_1().min_w_0().h_full().flex().flex_col().child(body.flex_1().min_h_0().w_full());
    if l.narrow {
        if let Some(st) = &l.stack {
            out = out.child(column(list(st.state.clone(), cx.processor(stack_item))));
        }
    } else if let (Some(w), Some(a)) = (&l.waves, &l.aside) {
        out = out.child(column(list(w.state.clone(), cx.processor(wave_item)))).child(list(a.state.clone(), cx.processor(aside_item)).flex_none().w(px(ASIDE_W)).h_full());
    }
    out
}

/// How wide the waves column is in a page `room` wide: past the left panel (`side` wide) and the
/// body's padding, and the aside beside it when the window is wide enough for one.
pub fn waves_width(room: f32, side: f32) -> f32 {
    let w = room - side - 2. * BODY_X;
    if room < STACK_BELOW { w } else { w - ASIDE_GAP - ASIDE_W }
}

/// Lay the body out for the page's room before it draws, so the first frame after a resize or a
/// docked panel opening or closing is already right: crossing `STACK_BELOW` stacks the lists, and
/// the task rows' stacking follows the waves column's width. That width changes with the room, so
/// the list measures its rows again under the new flag.
fn measure(m: &mut MainWindow, window: &Window) {
    let room = f32::from(crate::app::room(m, window));
    let side = crate::ui::sidebar::width_in(m, window);
    let l = &mut m.goal_page.lists;
    l.narrow = room < STACK_BELOW;
    l.stack_rows = waves_width(room, side) < waves::ROWS_STACK_BELOW;
}

fn stack_item(m: &mut MainWindow, ix: usize, window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let waves = wave_pieces(&m.goal_page.lists);
    let el = if ix < waves { wave_el(m, ix, window, cx) } else { aside_el(m, ix - waves, cx) };
    // The aside's card sits apart from the last wave card, as the cards do from each other.
    div().w_full().when(ix == waves, |d| d.pt(px(16.))).child(el).into_any_element()
}

/// Wrapped like `stack_item`'s: a list lays each item out as a root, and only a block root takes
/// the list's width. A flex one (the header's top) takes its content's, and a long line in it
/// pushed the header, the count line and the plan review past the column's edge.
fn wave_item(m: &mut MainWindow, ix: usize, window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    div().w_full().child(wave_el(m, ix, window, cx)).into_any_element()
}

fn aside_item(m: &mut MainWindow, ix: usize, _: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    aside_el(m, ix, cx)
}

fn wave_el(m: &mut MainWindow, ix: usize, window: &Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = cx.global::<Theme>().clone();
    let l = &m.goal_page.lists;
    let (items, cards) = (l.wave_items.clone(), l.cards.clone());
    let gr = l.cache.goal.clone();
    match items.get(ix) {
        Some(WItem::Top) => match l.built.as_ref().map(|(g, _)| g.clone()) {
            Some(g) => top(m, &t, &g, true, cx).pb(px(16.)).into_any_element(),
            None => div().into_any_element(),
        },
        Some(WItem::Chips) => waves::chips(m, &t, window, cx).unwrap_or_else(div).into_any_element(),
        Some(WItem::Piece(c, k)) => waves::piece(m, &t, &gr, &cards, *c, *k, cx),
        Some(WItem::Empty) => div().px(px(18.)).py(px(14.)).rounded(px(12.)).border_1().border_color(t.border).bg(t.card).text_size(px(13.)).text_color(t.muted).child(l.empty.clone()).into_any_element(),
        _ => div().h(px(48.)).into_any_element(),
    }
}

fn aside_el(m: &mut MainWindow, ix: usize, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = cx.global::<Theme>().clone();
    let l = &m.goal_page.lists;
    let Some(g) = l.built.as_ref().map(|(g, _)| g.clone()) else { return div().into_any_element() };
    let items = l.aside_items.clone();
    let Some(&item) = items.get(ix) else { return div().into_any_element() };
    let body = match item {
        AItem::How => how_runs_el(m, &t, &g, cx),
        AItem::NotesHead => notes_head(m, &t, &l.notes, cx),
        AItem::Note(k) => {
            let shown = l.notes.shown.clone();
            let last = k + 1 == shown.len() && !l.notes.more;
            note_piece(&t, &shown[k], k, last)
        }
        AItem::NotesMore => notes_more(&t, !l.notes.shown.is_empty()),
        AItem::Att(k) => attached::attached_piece(&t, &l.attached.clone(), k, cx),
        AItem::Devices => pool::devices_aside(m, &t, &g, cx).unwrap_or_else(div),
        AItem::Bits => pool::bits_aside(&t, &g).unwrap_or_else(div),
        AItem::BacklogHead(shown, total) => backlog_head(m, &t, shown, total, cx),
        AItem::Issue(k, last) => {
            let issues = l.issues.clone();
            issue_piece(&t, issues[k].clone(), k, last, cx)
        }
        AItem::BacklogMore(n) => backlog_more(&t, n, cx),
        AItem::End => return div().h(px(48.)).into_any_element(),
    };
    // The aside's card, drawn a slice per item: its sides on each, its top and bottom on the ends.
    let last = ix + 2 == items.len();
    div()
        .w_full()
        .flex()
        .flex_col()
        .bg(t.card)
        .border_l_1()
        .border_r_1()
        .border_color(t.border)
        .overflow_hidden()
        .when(ix == 0, |d| d.border_t_1().rounded_t(px(10.)))
        .when(last, |d| d.border_b_1().rounded_b(px(10.)))
        .child(body)
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::backend::Backend;
    use ::core::prelude::v1::test;

    /// A redraw draws the items built for the answer it has; a new view or answer builds them again.
    #[gpui_kit::test]
    fn the_items_are_built_once_per_answer_and_view(cx: &mut gpui_kit::TestAppContext) {
        let (w, _rec) = crate::parity::window(cx);
        let draw = |cx: &mut gpui_kit::TestAppContext| {
            let _ = cx.update_window(w.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            crate::parity::settle(cx);
        };
        w.update(cx, |m, _, cx| m.go(Page::Goal("G1".into()), cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        let built = |cx: &mut gpui_kit::TestAppContext| w.update(cx, |m, _, _| (m.goal_page.lists.cards.clone(), m.goal_page.lists.aside_items.clone())).unwrap();
        let (cards, aside) = built(cx);
        draw(cx);
        let (again, aside_again) = built(cx);
        assert!(Rc::ptr_eq(&cards, &again) && Rc::ptr_eq(&aside, &aside_again), "a redraw keeps what was built");

        w.update(cx, |m, _, cx| {
            m.goal_page.notes_open = true;
            cx.notify();
        })
        .unwrap();
        draw(cx);
        let (_, opened) = built(cx);
        assert!(!Rc::ptr_eq(&aside, &opened), "opening the notes builds the aside again");

        w.update(cx, |m, _, cx| m.refresh(cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        let (fresh, _) = built(cx);
        assert!(!Rc::ptr_eq(&cards, &fresh), "a new answer builds the cards again");
    }

    #[gpui_kit::test]
    fn a_narrow_window_stacks_the_aside_under_the_waves(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{VisualTestContext, size};
        let (w, _rec) = crate::parity::window(cx);
        w.update(cx, |m, _, cx| m.go(Page::Goal("G1".into()), cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        let draw = |cx: &mut VisualTestContext| {
            for _ in 0..2 {
                cx.update(|window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                });
                cx.run_until_parked();
            }
        };
        let narrow = |cx: &mut VisualTestContext| w.update(cx, |m, _, _| m.goal_page.lists.narrow).unwrap();
        cx.simulate_resize(size(px(1400.), px(900.)));
        draw(cx);
        assert!(!narrow(cx), "wide, the aside sits beside the waves");

        cx.simulate_resize(size(px(900.), px(900.)));
        draw(cx);
        assert!(narrow(cx), "narrow, the lists stack");
        let (stack, waves, aside) = w
            .update(cx, |m, _, _| {
                let l = &m.goal_page.lists;
                (l.stack.as_ref().unwrap().keys.clone(), l.waves.as_ref().unwrap().keys.clone(), l.aside.as_ref().unwrap().keys.clone())
            })
            .unwrap();
        let want: Vec<String> = waves[..waves.len() - 1].iter().chain(&aside).cloned().collect();
        assert_eq!(stack, want, "every wave piece, then the aside, in one list");

        cx.simulate_resize(size(px(1400.), px(900.)));
        draw(cx);
        assert!(!narrow(cx), "wide again, side by side again");
    }

    /// A big goal opens on Not done with its done waves out of the way; All folds waves 1–3 into
    /// one row with a jump to wave 4; a fold opened by hand stays open next time; opened at a
    /// folded wave, its fold opens and the chip goes to All.
    #[gpui_kit::test]
    fn a_big_goal_folds_its_done_waves_and_opens_on_not_done(cx: &mut gpui_kit::TestAppContext) {
        let (w, rec) = crate::parity::window(cx);
        for wave in 1..=5 {
            for k in 0..8 {
                let body = json!({"title": format!("Wave {wave} work {k}"), "detail": "Sample.", "project": "webapp", "goal_id": 1, "wave": wave, "pickup": {"mode": "manual"}});
                let t = rec.board().post("tasks", body).unwrap();
                if wave <= 3 {
                    taskboardd::board::update_task(rec.board().app(), t["id"].as_i64().unwrap(), taskboardd::fields!["status" => "done", "summary" => "Done."]).unwrap();
                }
            }
        }
        let draw = |cx: &mut gpui_kit::TestAppContext| {
            let _ = cx.update_window(w.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            crate::parity::settle(cx);
        };
        let keys = |cx: &mut gpui_kit::TestAppContext| w.update(cx, |m, _, _| m.goal_page.lists.cards.iter().map(|c| c.key.clone()).collect::<Vec<_>>()).unwrap();
        let bar = |cx: &mut gpui_kit::TestAppContext| w.update(cx, |m, _, _| m.goal_page.lists.bar.clone().unwrap()).unwrap();
        w.update(cx, |m, _, cx| crate::ui::goal::open(m, "G1", false, cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        assert_eq!(bar(cx).show, waves::Show::NotDone);
        assert!(!keys(cx).iter().any(|k| ["w1", "w2", "w3", "fold:w1"].contains(&k.as_str())), "done waves are left out: {:?}", keys(cx));
        let n = bar(cx).counts;
        assert!(n[4] >= 24 && n[0] + n[4] == n[5], "Done counts the finished tasks, Not done the rest: {n:?}");

        w.update(cx, |m, _, cx| {
            m.goal_page.show.insert("G1".into(), waves::Show::All);
            cx.notify();
        })
        .unwrap();
        draw(cx);
        let ks = keys(cx);
        let at = ks.iter().position(|k| k == "fold:w1").expect("waves 1–3 fold into one row");
        assert_eq!(ks.get(at + 1).map(String::as_str), Some("w4"));
        assert_eq!(bar(cx).jump.map(|j| j.0), Some(4), "All offers a jump to wave 4");

        w.update(cx, |m, _, cx| waves::toggle(m, "fold:w1", cx)).unwrap();
        draw(cx);
        assert!(keys(cx).contains(&"w2".to_string()), "the opened run lists its waves");
        w.update(cx, |m, _, cx| crate::ui::goal::open(m, "G1", false, cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        assert!(keys(cx).contains(&"w2".to_string()), "the fold stays open the next time the goal opens");

        w.update(cx, |m, _, cx| waves::toggle(m, "fold:w1", cx)).unwrap();
        w.update(cx, |m, _, cx| {
            m.goal_page.show.insert("G1".into(), waves::Show::NotDone);
            crate::ui::goal::open_at(m, "G1", 2, cx);
        })
        .unwrap();
        crate::parity::settle(cx);
        draw(cx);
        assert_eq!(bar(cx).show, waves::Show::All, "opened at a done wave, the chip goes to All");
        let ks = keys(cx);
        assert!(ks.contains(&"w2".to_string()), "wave 2's fold opens: {ks:?}");
        let top = w.update(cx, |m, _, _| m.goal_page.lists.waves.as_ref().unwrap().state.logical_scroll_top().item_ix).unwrap();
        let head = w.update(cx, |m, _, _| { let l = &m.goal_page.lists; l.wave_items.iter().position(|x| matches!(x, WItem::Piece(c, 0) if l.cards[*c].key == "w2")).unwrap() }).unwrap();
        assert_eq!(top, head, "and the list starts at it");
    }

    /// The Backlog is folded to its head until opened (or opened from a backlog link); a search
    /// lists its matches and narrows the waves to matching tasks, with no fold or default chip
    /// (Not done, at 30+ tasks) hiding them.
    #[gpui_kit::test]
    fn the_backlog_folds_and_a_search_narrows_it_and_the_tasks(cx: &mut gpui_kit::TestAppContext) {
        let (w, rec) = crate::parity::window(cx);
        for wave in 1..=8 {
            for k in 0..4 {
                let title = if wave == 1 && k == 2 { "Tablet header".to_string() } else { format!("Wave {wave} work {k}") };
                let body = json!({"title": title, "detail": "Sample.", "project": "webapp", "goal_id": 1, "wave": wave, "pickup": {"mode": "manual"}});
                let t = rec.board().post("tasks", body).unwrap();
                if wave <= 7 {
                    taskboardd::board::update_task(rec.board().app(), t["id"].as_i64().unwrap(), taskboardd::fields!["status" => "done", "summary" => "Done."]).unwrap();
                }
            }
        }
        for title in ["Tablet rotation glitch", "Slow sync"] {
            rec.board().post("backlog", json!({"title": title, "project": "webapp", "goal_id": 1})).unwrap();
        }
        let draw = |cx: &mut gpui_kit::TestAppContext| {
            let _ = cx.update_window(w.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            crate::parity::settle(cx);
        };
        let issues = |cx: &mut gpui_kit::TestAppContext| {
            w.update(cx, |m, _, _| {
                let l = &m.goal_page.lists;
                let head = l.aside_items.iter().find_map(|x| if let AItem::BacklogHead(n, t) = x { Some((*n, *t)) } else { None });
                let listed: Vec<String> = l.aside_items.iter().filter_map(|x| if let AItem::Issue(k, _) = x { Some(l.issues[*k].title.clone()) } else { None }).collect();
                (head, listed)
            })
            .unwrap()
        };
        w.update(cx, |m, _, cx| crate::ui::goal::open(m, "G1", false, cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        let (head, listed) = issues(cx);
        let total = head.expect("the Backlog head shows").1;
        assert!(total >= 2 && listed.is_empty(), "folded, the Backlog lists nothing: {listed:?}");

        w.update(cx, |m, _, cx| {
            m.goal_page.backlog_open = true;
            cx.notify();
        })
        .unwrap();
        draw(cx);
        assert!(issues(cx).1.contains(&"Slow sync".to_string()), "opened, it lists its issues");
        w.update(cx, |m, _, cx| {
            m.goal_page.backlog_open = false;
            m.goal_page.search.as_ref().unwrap().set_text("tablet", cx);
        })
        .unwrap();
        draw(cx);
        assert_eq!(w.update(cx, |m, _, _| m.goal_page.q.clone()).unwrap(), "tablet", "typing sets the search");
        let (head, listed) = issues(cx);
        assert_eq!((head, listed), (Some((1, total)), vec!["Tablet rotation glitch".to_string()]), "the search lists the matching issues, folded or not");
        let rows = w.update(cx, |m, _, _| m.goal_page.lists.cards.iter().flat_map(|c| c.rows.iter().map(|r| r.title.clone())).collect::<Vec<_>>()).unwrap();
        assert_eq!(rows, ["Tablet header"], "and the waves only the matching task, out of its done wave's fold and past the Not done default");

        w.update(cx, |m, _, cx| m.goal_page.search.as_ref().unwrap().set_text("zzz", cx)).unwrap();
        draw(cx);
        let empty = w.update(cx, |m, _, _| (m.goal_page.lists.wave_items.iter().any(|x| matches!(x, WItem::Empty)), m.goal_page.lists.empty.to_string())).unwrap();
        assert_eq!(empty, (true, "No task matches “zzz”.".to_string()));
    }

    /// Opened at a wave (the panel's goal chip, `?wave=`), the waves list starts at that wave's
    /// card; opened plainly, at the top.
    #[gpui_kit::test]
    fn the_page_opens_scrolled_to_the_wave_asked_for(cx: &mut gpui_kit::TestAppContext) {
        let (w, rec) = crate::parity::window(cx);
        for wave in 1..=14 {
            for k in 0..4 {
                let body = json!({"title": format!("Wave {wave} work {k}"), "detail": "Sample.", "project": "webapp", "goal_id": 1, "wave": wave, "pickup": {"mode": "manual"}});
                rec.board().post("tasks", body).unwrap();
            }
        }
        let draw = |cx: &mut gpui_kit::TestAppContext| {
            let _ = cx.update_window(w.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            crate::parity::settle(cx);
        };
        let top = |cx: &mut gpui_kit::TestAppContext| {
            w.update(cx, |m, _, _| {
                let l = &m.goal_page.lists;
                let ix = l.waves.as_ref().unwrap().state.logical_scroll_top().item_ix;
                let head = l.wave_items.iter().position(|x| matches!(x, WItem::Piece(c, 0) if l.cards[*c].key == "w6")).unwrap();
                (ix, head, m.goal_page.at_wave)
            })
            .unwrap()
        };
        w.update(cx, |m, _, cx| crate::ui::goal::open_at(m, "G1", 6, cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        let (ix, head, ask) = top(cx);
        assert!(head > 0, "wave 6 isn't the first card");
        assert_eq!((ix, ask), (head, None), "the list starts at wave 6's card, and the ask is used up");

        w.update(cx, |m, _, cx| m.refresh(cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        assert_eq!(top(cx).0, head, "a new answer keeps the place");

        w.update(cx, |m, _, cx| crate::ui::goal::open(m, "G1", false, cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        assert_eq!(top(cx).0, 0, "opened plainly, the page starts at the top");
    }

    /// The header is the first item of the waves list and of the stacked one, so the whole page
    /// scrolls as one: scrolled down, the header goes off the top with the cards.
    #[gpui_kit::test]
    fn the_header_scrolls_with_the_cards(cx: &mut gpui_kit::TestAppContext) {
        let (w, rec) = crate::parity::window(cx);
        for wave in 1..=6 {
            for k in 0..4 {
                let body = json!({"title": format!("Wave {wave} work {k}"), "detail": "Sample.", "project": "webapp", "goal_id": 1, "wave": wave, "pickup": {"mode": "manual"}});
                rec.board().post("tasks", body).unwrap();
            }
        }
        w.update(cx, |m, _, cx| crate::ui::goal::open(m, "G1", false, cx)).unwrap();
        crate::parity::settle(cx);
        let draw = |cx: &mut gpui_kit::TestAppContext| {
            let _ = cx.update_window(w.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            crate::parity::settle(cx);
        };
        draw(cx);
        let firsts = w.update(cx, |m, _, _| {
            let l = &m.goal_page.lists;
            (matches!(l.wave_items.first(), Some(WItem::Top)), l.waves.as_ref().unwrap().keys[0].clone(), l.stack.as_ref().unwrap().keys[0].clone())
        });
        assert_eq!(firsts.unwrap(), (true, "top".to_string(), "top".to_string()));
        w.update(cx, |m, _, _| scroll_waves_to(m, 5)).unwrap();
        draw(cx);
        let ix = w.update(cx, |m, _, _| m.goal_page.lists.waves.as_ref().unwrap().state.logical_scroll_top().item_ix).unwrap();
        assert_eq!(ix, 5, "scrolled past the header");
    }

    #[test]
    fn the_waves_column_leaves_room_for_the_sidebar_and_the_aside() {
        assert_eq!(waves_width(1000., 280.), 1000. - 280. - 72.);
        assert_eq!(waves_width(1600., 320.), 1600. - 320. - 72. - 346.);
    }

    #[gpui_kit::test]
    fn task_rows_take_two_lines_when_the_waves_column_is_narrow(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{VisualTestContext, size};
        let (w, _rec) = crate::parity::window(cx);
        w.update(cx, |m, _, cx| m.go(Page::Goal("G1".into()), cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        let at = |width: f32, cx: &mut VisualTestContext| {
            cx.simulate_resize(size(px(width), px(900.)));
            for _ in 0..2 {
                cx.update(|window, cx| {
                    window.refresh();
                    window.draw(cx).clear(cx);
                });
                cx.run_until_parked();
            }
            w.update(cx, |m, _, _| m.goal_page.lists.stack_rows).unwrap()
        };
        assert!(!at(1800., cx), "a wide waves column keeps each row on one line");
        assert!(at(960., cx), "at 960 the rows stack so titles keep their room");
        assert!(at(1300., cx), "beside the aside the column is narrow too");
        assert!(!at(1800., cx), "wide again, one line again");
    }

    /// At the default 1360 window a docked task panel leaves the page 880 wide: the aside goes
    /// under the waves and the task rows take two lines, so titles keep their room. The first
    /// frame after the panel opens or closes is already laid out that way (one draw, no catch-up).
    #[gpui_kit::test]
    fn a_docked_task_panel_stacks_the_lists_and_the_rows(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{VisualTestContext, size};
        let (w, _rec) = crate::parity::window(cx);
        w.update(cx, |m, _, cx| m.go(Page::Goal("G1".into()), cx)).unwrap();
        crate::parity::settle(cx);
        let cx = &mut VisualTestContext::from_window(w.into(), cx);
        // One frame: what it drew, and whether its task rows took two lines.
        let draw = |cx: &mut VisualTestContext| {
            cx.update(|window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            let stacked = cx.debug_bounds("goal-body-stacked").is_some();
            assert_ne!(stacked, cx.debug_bounds("goal-body-beside").is_some(), "one body or the other");
            (stacked, w.update(cx, |m, _, _| m.goal_page.lists.stack_rows).unwrap())
        };
        cx.simulate_resize(size(px(1360.), px(860.)));
        assert_eq!(draw(cx), (false, true), "no panel: the aside sits beside the waves");

        w.update(cx, |m, _, cx| m.open_task("T2", cx)).unwrap();
        crate::parity::settle(cx);
        assert_eq!(draw(cx), (true, true), "the docked panel stacks the aside and the rows");

        w.update(cx, |m, _, _| m.panel = None).unwrap();
        assert_eq!(draw(cx), (false, true), "closed, the aside comes back beside the waves");
    }

    #[gpui_kit::test]
    fn a_goal_with_hundreds_of_notes_pages_them_in_as_the_aside_scrolls(cx: &mut gpui_kit::TestAppContext) {
        let (w, rec) = crate::parity::window(cx);
        for k in 0..300 {
            let kind = if k % 3 == 0 { "decision" } else { "finding" };
            rec.board().post("goals/G1/notes", json!({"kind": kind, "text": format!("Paged note {k}")})).unwrap();
        }
        let draw = |cx: &mut gpui_kit::TestAppContext| {
            let _ = cx.update_window(w.into(), |_, window, cx| {
                window.refresh();
                window.draw(cx).clear(cx);
            });
            crate::parity::settle(cx);
        };
        w.update(cx, |m, _, cx| m.go(Page::Goal("G1".into()), cx)).unwrap();
        crate::parity::settle(cx);
        draw(cx);
        let held = |cx: &mut gpui_kit::TestAppContext| w.update(cx, |m, _, _| (m.goal_page.lists.cache.rows.len(), m.goal_page.lists.notes.more, m.goal_page.lists.notes.total)).unwrap();
        let (n, more, total) = held(cx);
        assert!(total >= 300, "the head counts every note: {total}");
        assert_eq!((n, more), (NOTE_PAGE, true), "only the goal's newest page until the notes are shown");

        w.update(cx, |m, _, cx| {
            m.goal_page.notes_open = true;
            cx.notify();
        })
        .unwrap();
        for _ in 0..6 {
            draw(cx);
            w.update(cx, |m, _, _| {
                let l = &m.goal_page.lists;
                l.aside.as_ref().unwrap().state.scroll_to(ListOffset { item_ix: l.aside_items.len(), offset_in_item: px(0.) });
            })
            .unwrap();
        }
        draw(cx);
        assert_eq!(held(cx), (total, false, total), "scrolling to the end pages back through the rest");
        let ids: HashSet<i64> = w.update(cx, |m, _, _| m.goal_page.lists.cache.rows.iter().map(|n| n["id"].as_i64().unwrap()).collect()).unwrap();
        assert_eq!(ids.len(), total, "each note once");
        let order = w.update(cx, |m, _, _| m.goal_page.lists.cache.rows.windows(2).all(|p| note_order(&p[0], &p[1]).is_le())).unwrap();
        assert!(order, "pinned first, then newest, across pages");
    }
}

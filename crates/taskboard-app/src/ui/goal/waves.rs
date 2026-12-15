//! The goal page's tasks: one card per wave (its state, when it ran or what it waits for, and the
//! review stop after it), the tasks with no wave, then tasks of other goals that also finish this
//! one, a card for each goal they came from. A wave the goal stopped at, held or failed offers its
//! one signal: let the goal go on.
use super::*;
use crate::ui::a11y::Node;
use crate::ui::status::{self, St};
use crate::ui::stop::Kind;

/// A wave card's header.
#[derive(Clone, Debug, PartialEq)]
pub struct Head {
    pub title: String,
    /// "Done Tuesday 10:45 AM", "Now", "After wave 2 and your review".
    pub meta: String,
    /// The dot: done, now, failed or held, later.
    pub dot: St,
    /// "Review stop after this wave".
    pub stop: bool,
}

/// What a stopped, held or failed wave says, and its button.
#[derive(Clone, Debug, PartialEq)]
pub struct Gate {
    /// Held, failed or ready for review, said as the goal's stop says it.
    pub kind: Kind,
    pub bad: bool,
    pub text: String,
    pub button: String,
    pub wave: i64,
}

/// One row: the status row plus its ref, title and PR.
#[derive(Clone, Debug, PartialEq)]
pub struct WRow {
    pub r: String,
    pub title: String,
    pub design: bool,
    pub research: bool,
    pub row: status::Row,
    pub pr: String,
    /// Its start failed, or waits on a retry timer: the row offers to try it again now.
    pub retry: bool,
}

/// A card: its header (none when the goal has no waves), the gate under it, its rows.
#[derive(Clone)]
pub struct Card {
    pub key: String,
    pub head: Option<Head>,
    pub gate: Option<Gate>,
    pub rows: Vec<WRow>,
    /// A wave card's wave and whether the wave is done.
    pub wave: Option<(i64, bool)>,
    /// A card that folds (a done wave, or a run of them as one row): its fold key and whether it's open.
    pub fold: Option<(String, bool)>,
}

/// Which tasks the list shows: the chips over the waves.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Show {
    NotDone,
    Working,
    Queued,
    Review,
    Done,
    #[default]
    All,
}

impl Show {
    pub const ALL: [Show; 6] = [Show::NotDone, Show::Working, Show::Queued, Show::Review, Show::Done, Show::All];

    pub fn label(self) -> &'static str {
        match self {
            Show::NotDone => "Not done",
            Show::Working => "Working",
            Show::Queued => "Queued / blocked",
            Show::Review => "In review",
            Show::Done => "Done",
            Show::All => "All",
        }
    }

    /// Its `show=` value in a goal link: `#/goals/G5?show=not-done`.
    pub fn param(self) -> &'static str {
        match self {
            Show::NotDone => "not-done",
            Show::Working => "working",
            Show::Queued => "queued",
            Show::Review => "review",
            Show::Done => "done",
            Show::All => "all",
        }
    }

    pub fn from_param(p: &str) -> Option<Show> {
        Show::ALL.into_iter().find(|x| x.param() == p)
    }

    /// Whether a task in status `st` is listed.
    pub fn keeps(self, st: St) -> bool {
        match self {
            Show::NotDone => st != St::Done,
            Show::Working => matches!(st, St::Working | St::Waiting),
            Show::Queued => matches!(st, St::Queued | St::Stopped | St::Planned | St::Needs | St::Failed),
            Show::Review => matches!(st, St::Review | St::Pending),
            Show::Done => st == St::Done,
            Show::All => true,
        }
    }

    /// What the list says when nothing is left under this choice.
    pub fn empty(self) -> &'static str {
        match self {
            Show::NotDone => "Every task is done.",
            Show::Working => "Nothing is working.",
            Show::Queued => "Nothing is queued or blocked.",
            Show::Review => "Nothing is in review.",
            Show::Done => "Nothing is done yet.",
            Show::All => "",
        }
    }
}

/// A goal with at least this many tasks shows the chips.
pub const CHIPS_FROM: usize = 12;
/// A goal with at least this many tasks lists only what isn't done until another chip is picked.
pub const NOT_DONE_FROM: usize = 30;
/// A goal with at least this many done waves folds them: each to one row, a run of them to one.
pub const FOLD_FROM: usize = 3;

/// How many tasks each chip lists, in `Show::ALL` order.
pub fn counts(cards: &[Card]) -> [usize; 6] {
    let mut n = [0; 6];
    for r in cards.iter().flat_map(|c| &c.rows) {
        for (k, sh) in Show::ALL.into_iter().enumerate() {
            n[k] += sh.keeps(r.row.st) as usize;
        }
    }
    n
}

/// The chip a goal opens on: Not done for a big goal with work left, else All.
pub fn default_show(counts: &[usize; 6]) -> Show {
    if counts[5] >= NOT_DONE_FROM && counts[0] > 0 { Show::NotDone } else { Show::All }
}

/// A done wave whose every task is done too (a done wave with a PR still in review isn't).
fn folds(c: &Card) -> bool {
    c.wave.is_some_and(|(_, done)| done) && c.gate.is_none() && c.rows.iter().all(|r| r.row.st == St::Done)
}

/// The key a run of folded waves goes by: its first wave's, so it holds while later waves finish.
fn run_key(first: &Card) -> String {
    format!("fold:{}", first.key)
}

/// Whether the goal's done waves fold.
pub fn folding(cards: &[Card]) -> bool {
    cards.iter().filter(|c| folds(c)).count() >= FOLD_FROM
}

/// Whether a row matches a search: its title, its T-number or its PR (`#1212`, `1212`), any case.
pub fn matches(r: &WRow, q: &str) -> bool {
    let q = q.to_lowercase();
    [&r.title, &r.r, &r.pr].iter().any(|x| x.to_lowercase().contains(&q))
}

/// The cards with only the rows matching `q`; a card left with none goes. An empty `q` keeps all.
pub fn search(cards: Vec<Card>, q: &str) -> Vec<Card> {
    if q.is_empty() {
        return cards;
    }
    cards
        .into_iter()
        .filter_map(|c| {
            let rows: Vec<WRow> = c.rows.into_iter().filter(|r| matches(r, q)).collect();
            (!rows.is_empty()).then_some(Card { rows, ..c })
        })
        .collect()
}

/// The cards as the list shows them under `show`, folding done waves when there are enough of
/// them (and `fold`, off while searching so a match is never folded away): a lone done wave is
/// one row, a run of them is one row that opens to its waves' rows. `open` has the folds opened
/// (or shut) by hand; a fold is shut until opened. A card left with no rows is dropped unless it
/// asks for something (its gate).
pub fn shape(cards: Vec<Card>, show: Show, open: &HashMap<String, bool>, fold: bool) -> Vec<Card> {
    let fold = fold && folding(&cards);
    let is_open = |k: &str| open.get(k).copied().unwrap_or(false);
    let mut out = vec![];
    let mut it = cards.into_iter().peekable();
    while let Some(c) = it.next() {
        if !(fold && folds(&c)) {
            let rows: Vec<WRow> = c.rows.into_iter().filter(|r| show.keeps(r.row.st)).collect();
            if !rows.is_empty() || c.gate.is_some() {
                out.push(Card { rows, ..c });
            }
            continue;
        }
        let mut run = vec![c];
        while let Some(n) = it.next_if(|n| folds(n)) {
            run.push(n);
        }
        if !show.keeps(St::Done) {
            continue;
        }
        let one = |c: Card| {
            let k = c.key.clone();
            let on = is_open(&k);
            let head = c.head.map(|h| Head { meta: format!("{} · {}", fmt::plural(c.rows.len() as i64, "task", "tasks"), h.meta), ..h });
            Card { head, rows: if on { c.rows } else { vec![] }, fold: Some((k, on)), ..c }
        };
        if run.len() == 1 {
            out.extend(run.into_iter().map(one));
            continue;
        }
        let key = run_key(&run[0]);
        let on = is_open(&key);
        let (a, b) = (run[0].wave.map_or(0, |w| w.0), run[run.len() - 1].wave.map_or(0, |w| w.0));
        let tasks: usize = run.iter().map(|c| c.rows.len()).sum();
        out.push(Card {
            key: key.clone(),
            head: Some(Head { title: format!("Waves {a}–{b}"), meta: format!("All done · {}", fmt::plural(tasks as i64, "task", "tasks")), dot: St::Done, stop: false }),
            gate: None,
            rows: vec![],
            wave: None,
            fold: Some((key, on)),
        });
        if on {
            out.extend(run.into_iter().map(one));
        }
    }
    out
}

/// What to open so wave `w`'s card shows under `show`: its fold, the run it folds into, and
/// whether the chip must go to All. Nothing when it shows already or the goal has no such wave.
pub fn reveal(cards: &[Card], show: Show, w: i64) -> (Vec<String>, bool) {
    let Some(at) = cards.iter().position(|c| c.wave.is_some_and(|x| x.0 == w)) else { return (vec![], false) };
    let c = &cards[at];
    if !(folding(cards) && folds(c)) {
        let hidden = c.gate.is_none() && !c.rows.iter().any(|r| show.keeps(r.row.st));
        return (vec![], hidden && !c.rows.is_empty());
    }
    let first = (0..=at).rev().take_while(|k| folds(&cards[*k])).last().unwrap_or(at);
    let run = first < at || cards.get(at + 1).is_some_and(folds);
    let mut keys = vec![c.key.clone()];
    if run {
        keys.push(run_key(&cards[first]));
    }
    (keys, !show.keeps(St::Done))
}

fn stopping(w: &Value) -> bool {
    b(w, "stop_after") && fmt::opt_s(w, "released_at").is_none()
}

/// "Done Tuesday 10:45 AM"; the day left out today.
fn done_at(iso: &str) -> String {
    let Some(t) = fmt::parse(iso) else { return "Done".into() };
    let l = fmt::local(t);
    let today = fmt::local(fmt::now()).date_naive();
    let day = match (today - l.date_naive()).num_days() {
        0 => String::new(),
        1 => "yesterday ".into(),
        2..=6 => format!("{} ", l.format("%A")),
        _ => format!("{} ", l.format("%b %-d")),
    };
    format!("Done {day}{}", l.format("%-I:%M %p"))
}

pub fn head(w: &Value, prev: Option<&Value>, tasks: &[&Value]) -> Head {
    let n = i(w, "wave");
    let title = match fmt::opt_s(w, "name") {
        Some(name) => format!("Wave {n} · {name}"),
        None => format!("Wave {n}"),
    };
    let (meta, dot) = match s(w, "state") {
        "done" => {
            let last = tasks.iter().filter_map(|t| fmt::opt_s(t, "finished_at").or(fmt::opt_s(t, "when"))).filter(|x| fmt::parse(x).is_some()).max_by_key(|x| fmt::parse(x));
            (last.map(done_at).unwrap_or_else(|| "Done".into()), St::Done)
        }
        "stopped" => (format!("{} Done · ready for review", Kind::Review.glyph()), St::Needs),
        "failed" => (Kind::Failed.label(), St::Failed),
        "held" => (Kind::Held.label(), St::Needs),
        "running" => ("Now".into(), St::Working),
        _ => match prev {
            Some(p) if stopping(p) || s(p, "state") == "stopped" => (format!("After wave {} and your review", i(p, "wave")), St::Queued),
            Some(p) => (format!("After wave {}", i(p, "wave")), St::Queued),
            None => ("Next".into(), St::Queued),
        },
    };
    Head { title, meta, dot, stop: stopping(w) && !matches!(s(w, "state"), "stopped" | "done") }
}

/// The gate under a wave the goal stopped at, that's held, or that a task failed in. A failed wave
/// the goal already went on past (`passed`) stays `failed` but has nothing left to ask.
pub fn gate(w: &Value, next: Option<&Value>) -> Option<Gate> {
    let wave = i(w, "wave");
    let on = next.map(|n| format!("wave {}", i(n, "wave"))).unwrap_or_else(|| "the rest of the goal".into());
    let failed: Vec<&str> = arr(w, "failed").iter().filter_map(|x| x.as_str()).collect();
    if s(w, "state") == "held" || (b(w, "held") && s(w, "state") == "running") {
        return Some(Gate { kind: Kind::Held, bad: false, text: format!("Wave {wave} is held."), button: format!("Let wave {wave} start"), wave });
    }
    if s(w, "state") == "stopped" {
        return Some(Gate { kind: Kind::Review, bad: false, text: format!("Wave {wave} is done. Look it over, then let {on} start."), button: format!("Continue to {on}"), wave });
    }
    if (s(w, "state") == "failed" || !failed.is_empty()) && !b(w, "passed") {
        return Some(Gate { kind: Kind::Failed, bad: true, text: format!("{} failed. {} waits.", failed.join(", "), fmt::cap(&on)), button: "Continue anyway".into(), wave });
    }
    None
}

/// The PR column: "PR #398 merged", "PR #401 · In review", the branch, "Ships one PR", "No PR".
pub fn pr_cell(t: &Value) -> String {
    if has_pr(t) {
        let n = num_text(&t["pr"]["num"]);
        if s(&t["pr"], "state") == "MERGED" {
            return format!("PR #{n} merged");
        }
        return match fmt::opt_s(&t["pr"]["stage"], "label") {
            Some(l) => format!("PR #{n} · {l}"),
            None => format!("PR #{n}"),
        };
    }
    if let Some(why) = fmt::opt_s(t, "no_pr") {
        return format!("No PR: {why}");
    }
    if let Some(br) = fmt::opt_s(t, "branch") {
        return br.to_string();
    }
    if let Some(n) = t["same_pr"].as_i64() {
        return format!("Shares T{n}'s PR");
    }
    match t["ships_pr"].as_bool() {
        Some(true) if s(t, "status") != "done" => "Ships one PR".into(),
        Some(false) => "No PR".into(),
        _ => String::new(),
    }
}

pub fn wrow(t: &Value) -> WRow {
    WRow {
        r: fmt::ref_of(t, "T"),
        title: s(t, "title").to_string(),
        design: kit::is_design(t),
        research: kit::is_research(t),
        row: status::row(t),
        pr: pr_cell(t),
        retry: start_failed(t),
    }
}

/// The line of a build task held by a design that waits for your approval.
pub const WAITS_APPROVAL: &str = "Waits for your design approval";

/// The goal's design tasks waiting for your approval, by ref.
fn approvals(tasks: &[Value]) -> Vec<String> {
    tasks.iter().filter(|t| crate::ui::task_panel::awaits_approval(t).is_some()).map(|t| fmt::ref_of(t, "T")).collect()
}

/// `wrow`, saying "Waits for your design approval" on a queued task held by one of `designs`
/// (the goal's designs waiting for your approval).
pub fn wrow_in(t: &Value, designs: &[String]) -> WRow {
    let mut w = wrow(t);
    let held = s(t, "status") == "queued" && arr(t, "waits_for_state").iter().any(|x| !b(x, "done") && designs.iter().any(|d| d == s(x, "ref")));
    if held {
        w.row.line = WAITS_APPROVAL.to_string();
        w.row.lead = 0;
    }
    w
}

/// A task whose start gave up, or one queued to try its start again later.
fn start_failed(t: &Value) -> bool {
    (s(t, "status") == "needs" && s(t, "needs_reason") == "start_failed") || crate::ui::task_panel::start_retry_at(t).is_some()
}

/// Run a failed start again now.
pub fn try_again(m: &mut MainWindow, r: &str, cx: &mut Context<MainWindow>) {
    run(m, format!("task-start:{r}"), None, true, format!("tasks/{r}/start"), json!({"mode": "new"}), cx, |_, _, _| "Starting".into());
}

/// The goal's cards, in wave order.
pub fn cards(g: &Value) -> Vec<Card> {
    let tasks = arr(g, "tasks");
    let ws = arr(g, "waves");
    let designs = approvals(tasks);
    let wrow = |t: &Value| wrow_in(t, &designs);
    let mut out = vec![];
    for (k, w) in ws.iter().enumerate() {
        let mine: Vec<&Value> = tasks.iter().filter(|t| t["wave"] == w["wave"]).collect();
        out.push(Card {
            key: format!("w{}", i(w, "wave")),
            head: Some(head(w, k.checked_sub(1).map(|p| &ws[p]), &mine)),
            gate: gate(w, ws.get(k + 1)),
            rows: mine.into_iter().map(|t| wrow(t)).collect(),
            wave: Some((i(w, "wave"), s(w, "state") == "done")),
            fold: None,
        });
    }
    let loose: Vec<WRow> = tasks.iter().filter(|t| ws.is_empty() || t["wave"].is_null()).map(|t| wrow(t)).collect();
    if !loose.is_empty() {
        let head = (!ws.is_empty()).then(|| Head { title: "No wave".into(), meta: String::new(), dot: St::Queued, stop: false });
        out.push(Card { key: "loose".into(), head, gate: None, rows: loose, wave: None, fold: None });
    }
    // Shared tasks, a card for each goal they came from: "From G6 Import from CSV".
    for (from, rows) in crate::ui::projects::shared_by_goal(g) {
        let title = format!("From {} {}", fmt::ref_of(from, "G"), s(from, "name")).trim_end().to_string();
        out.push(Card {
            key: format!("shared:{}", fmt::ref_of(from, "G")),
            head: Some(Head { title, meta: String::new(), dot: St::Queued, stop: false }),
            gate: None,
            rows: rows.into_iter().map(|t| wrow(t)).collect(),
            wave: None,
            fold: None,
        });
    }
    out
}

// ------------------------------------------------------------------ render

fn head_el(t: &Theme, h: Head, fold: Option<bool>) -> Div {
    let (_, _, dot) = h.dot.colors(t);
    div()
        .flex()
        .when_some(fold, |d, on| d.child(div().flex_none().w(px(12.)).text_size(px(12.)).text_color(t.muted).child(if on { "▾" } else { "▸" })))
        .items_center()
        .gap(px(8.))
        .px(px(18.))
        .py(px(10.))
        .bg(t.panel_2)
        .border_b_1()
        .border_color(t.divider)
        .text_size(px(13.))
        .font_weight(FontWeight::BOLD)
        .child(div().flex_none().size(px(8.)).rounded(px(4.)).bg(if h.dot == St::Queued { t.border_2 } else { dot }))
        .child(h.title)
        .when(!h.meta.is_empty(), |d| d.child(div().font_weight(FontWeight::NORMAL).text_color(t.muted).child(h.meta)))
        .when(h.stop, |d| {
            d.child(div().ml_auto().px(px(8.)).py(px(2.)).rounded(px(9.)).bg(t.goal_soft).text_color(t.goal).text_size(px(11.)).child("Review stop after this wave"))
        })
}

fn gate_el(m: &MainWindow, t: &Theme, gr: &str, g: Gate, cx: &mut Context<MainWindow>) -> Div {
    let busy = m.goal_page.busy.contains(&format!("wave-continue:{gr}:{}", g.wave));
    let id = SharedString::from(format!("wave-continue-{}", g.wave));
    let (gr2, n) = (gr.to_string(), g.wave);
    let btn = if busy { kit::disabled(kit::btn_primary(t, id, "Continuing…")) } else { kit::btn_primary(t, id, g.button).on_click(cx.listener(move |m, _, _, cx| continue_wave(m, &gr2, n, cx))) };
    let (fg, soft, _) = g.kind.colors(t);
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .px(px(18.))
        .py(px(10.))
        .bg(soft)
        .border_b_1()
        .border_color(t.divider)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(12.))
                .text_size(px(13.))
                .text_color(t.text)
                .child(div().flex_none().text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(fg).child(g.kind.label().to_uppercase()))
                .child(div().flex_1().min_w_0().child(g.text))
                .child(div().flex_none().child(btn)),
        )
        .children(inline_note(m, t, &format!("wgate:{gr}")))
}

/// A waves column narrower than this stacks each task row onto two lines (status and ref beside
/// the title, then its latest, PR and time under the title), so titles and status words keep
/// their room.
pub const ROWS_STACK_BELOW: f32 = 760.;
/// The chip's width; it borrows 6px of the gap after it.
const CHIP_W: f32 = 92.;
const REF_W: f32 = 44.;
const ROW_GAP: f32 = 12.;
/// Where a stacked row's second line starts: under the title, past the chip and ref.
const STACK_INDENT: f32 = CHIP_W - 6. + ROW_GAP + REF_W + ROW_GAP;

fn row_el(m: &MainWindow, t: &Theme, x: WRow, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let stacked = m.goal_page.lists.stack_rows;
    let (loud, _, _) = x.row.st.colors(t);
    let (o1, o2) = (x.r.clone(), x.r.clone());
    let (hover, link) = (t.panel_2, t.accent);
    let cell = |d: Div, grow: f32| {
        let mut d = d.min_w_0();
        d.style().flex_grow = Some(grow);
        d.style().flex_shrink = Some(1.);
        d.style().flex_basis = Some(relative(0.).into());
        d
    };
    // Just words: a click here opens the task like the rest of the row; its panel links the PR.
    let pr = div().flex_none().w(px(120.)).min_w_0().truncate().text_size(px(12.)).text_color(t.muted).child(kit::clipped(SharedString::from(format!("goal-task-pr-{}", x.r)), x.pr.clone()));
    // A tighter chip than the board's, borrowing 6px of the gap so the ref and title stay put.
    let chip = div().flex_none().w(px(CHIP_W)).mr(px(-6.)).child(status::chip(t, x.row.st).w(px(CHIP_W)).px(px(5.)).text_size(px(11.)));
    let r = div().flex_none().w(px(REF_W)).whitespace_nowrap().text_size(px(11.)).font_family(t.mono_font.clone()).text_color(t.muted).child(x.r.clone());
    let label = format!("{} {}", x.r, x.title);
    let words = div()
        .id(SharedString::from(format!("goal-task-title-{o2}")))
        .min_w_0()
        .font_weight(FontWeight::MEDIUM)
        .hover(move |s| s.text_color(link).underline())
        .child(kit::clipped(SharedString::from(format!("goal-task-title-text-{}", x.r)), x.title));
    let title = cell(
        div()
            .flex()
            .child(if stacked { words.line_clamp(2) } else { words.truncate() })
            .items_center()
            .gap(px(8.))
            .when(x.design, |d| d.child(kit::design_pill(t)))
            .when(x.research, |d| d.child(kit::research_pill(t))),
        1.,
    );
    let line = |grow| cell(div().truncate().text_size(px(12.)).text_color(if x.row.loud { loud } else { t.muted }).child(status::line_text(t, SharedString::from(format!("goal-task-line-{}", x.r)), &x.row, &x.row.line)), grow);
    let age = div().flex_none().w(px(44.)).whitespace_nowrap().text_size(px(12.)).text_color(t.muted).text_right().child(x.row.age.clone());
    let retry = x.retry.then(|| retry_btn(m, t, &x.r, cx));
    // The task open in the panel: a soft accent fill and a 2px accent edge on its left.
    let on = crate::app::open_ref(m) == Some(x.r.as_str());
    let base = focus::stop(t, div().id(SharedString::from(format!("goal-task-{}", x.r))))
        .node(Role::ListItem, label)
        .aria_selected(on)
        .relative()
        .when(on, |d| d.bg(t.accent_soft).child(div().absolute().left_0().top_0().bottom_0().w(px(2.)).bg(t.accent)))
        .px(px(18.))
        .border_b_1()
        .border_color(t.divider)
        .text_size(px(13.))
        .when(!on, |d| d.hover(move |s| s.bg(hover)))
        .cursor_pointer()
        .on_click(cx.listener(move |m, _, _, cx| m.open_task(o1.clone(), cx)));
    if stacked {
        return base
            .flex()
            .flex_col()
            .gap(px(4.))
            .py(px(8.))
            .child(div().flex().items_center().gap(px(ROW_GAP)).child(chip).child(r).child(title))
            .child(div().flex().items_center().gap(px(ROW_GAP)).pl(px(STACK_INDENT)).child(line(1.)).children(retry).child(pr).child(age));
    }
    base.flex().items_center().gap(px(ROW_GAP)).h(px(36.)).child(chip).child(r).child(title).child(line(1.1)).children(retry).child(pr).child(age)
}

fn retry_btn(m: &MainWindow, t: &Theme, r: &str, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let id = SharedString::from(format!("goal-task-retry-{r}"));
    if m.goal_page.busy.contains(&format!("task-start:{r}")) {
        return kit::disabled(kit::btn_small(t, id, "Starting…")).flex_none();
    }
    let r = r.to_string();
    kit::btn_small(t, id, "Try again").flex_none().on_click(cx.listener(move |m, _, _, cx| {
        cx.stop_propagation();
        try_again(m, &r, cx);
    }))
}

/// How many list items card `c` takes: its header (with its gate) when it has one, then each row.
pub fn pieces(c: &Card) -> usize {
    (c.head.is_some() || c.gate.is_some()) as usize + c.rows.len()
}

/// Piece `k` of card `c` (`pieces`) as a list item: the card's border down its sides, its top edge
/// and corners on the first piece, its bottom ones on the last, and 12px above every card but the first.
pub fn piece(m: &MainWindow, t: &Theme, gr: &str, cards: &[Card], c: usize, k: usize, cx: &mut Context<MainWindow>) -> AnyElement {
    let card = &cards[c];
    let head = (card.head.is_some() || card.gate.is_some()) as usize;
    let (top, bottom) = (k == 0, k + 1 == pieces(card));
    let body = match k.checked_sub(head) {
        Some(r) => row_el(m, t, card.rows[r].clone(), cx).into_any_element(),
        None => {
            let fold = card.fold.clone();
            let head = card.head.clone().map(|h| head_el(t, h, fold.as_ref().map(|f| f.1)));
            let head = match (head, fold) {
                (Some(h), Some((key, _))) => {
                    let hover = t.panel_2;
                    let id = SharedString::from(format!("goal-fold-{key}"));
                    Some(focus::stop(t, div().id(id)).node(Role::Button, format!("Fold {key}")).cursor_pointer().hover(move |s| s.bg(hover)).child(h).on_click(cx.listener(move |m, _, _, cx| toggle(m, &key, cx))).into_any_element())
                }
                (h, _) => h.map(IntoElement::into_any_element),
            };
            div().flex().flex_col().children(head).children(card.gate.clone().map(|g| gate_el(m, t, gr, g, cx))).into_any_element()
        }
    };
    let edge = div()
        .flex()
        .flex_col()
        .border_l_1()
        .border_r_1()
        .border_color(t.border)
        .bg(t.card)
        .overflow_hidden()
        .when(top, |d| d.border_t_1().rounded_t(px(12.)))
        .when(bottom, |d| d.border_b_1().rounded_b(px(12.)))
        .child(body);
    let edge = if top { edge.id(SharedString::from(format!("goal-wave-{}", card.key))).into_any_element() } else { edge.into_any_element() };
    div().when(top && c > 0, |d| d.pt(px(12.))).child(edge).into_any_element()
}

/// Open or shut a done wave's fold (or a run's), and keep the choice for this goal across launches.
pub fn toggle(m: &mut MainWindow, key: &str, cx: &mut Context<MainWindow>) {
    let p = &mut m.goal_page;
    let on = !p.folds.get(key).copied().unwrap_or(false);
    p.folds.insert(key.to_string(), on);
    let pref = fold_pref(&p.for_goal);
    let mut kept = crate::prefs::get(&pref).filter(Value::is_object).unwrap_or_else(|| json!({}));
    kept[key] = json!(on);
    crate::prefs::set(&pref, kept);
    cx.notify();
}

/// Where a goal's opened and shut folds are kept: `tb.goal.folds.G5`.
pub fn fold_pref(goal: &str) -> String {
    format!("tb.goal.folds.{goal}")
}

/// The folds kept for goal `goal`.
pub fn kept_folds(goal: &str) -> HashMap<String, bool> {
    let v = crate::prefs::get(&fold_pref(goal)).unwrap_or_default();
    v.as_object().map(|o| o.iter().filter_map(|(k, b)| Some((k.clone(), b.as_bool()?))).collect()).unwrap_or_default()
}

/// The chips over the waves, each with its count, and "Jump to wave N" when the first wave
/// still running or to come sits under others.
pub fn chips(m: &MainWindow, t: &Theme, window: &Window, cx: &mut Context<MainWindow>) -> Option<Div> {
    let l = &m.goal_page.lists;
    let bar = l.bar.as_ref()?;
    let labels: Vec<String> = Show::ALL.iter().zip(bar.counts).map(|(sh, n)| if *sh == Show::All { format!("All {n}") } else { format!("{} {n}", sh.label()) }).collect();
    let refs: Vec<&str> = labels.iter().map(String::as_str).collect();
    let on = Show::ALL.iter().position(|x| *x == bar.show).unwrap_or(5);
    let seg = kit::seg(t, "goal-show", &refs, on, |i, item| {
        item.on_click(cx.listener(move |m, _, _, cx| {
            let g = m.goal_page.for_goal.clone();
            m.goal_page.show.insert(g, Show::ALL[i]);
            cx.notify();
        }))
    });
    let jump = bar.jump.map(|(w, ix)| kit::btn_small(t, "goal-jump-live", format!("Jump to wave {w}")).flex_none().on_click(cx.listener(move |m, _, _, cx| {
        super::lists::scroll_waves_to(m, ix);
        cx.notify();
    })));
    let search = m.goal_page.search.as_ref().map(|i| {
        i.render(t, "goal-search", window, cx).flex_1().min_w(px(160.)).on_key_down(cx.listener(|m, ev: &KeyDownEvent, _, cx| {
            let Some(i) = m.goal_page.search.as_ref() else { return };
            if matches!(i.on_key(ev, cx), kit::KeyOutcome::Cancel) {
                i.clear(cx);
                cx.stop_propagation();
            }
        }))
    });
    Some(div().flex().flex_wrap().items_center().gap(px(12.)).pb(px(12.)).child(seg).children(jump).children(search))
}

/// The search field over the goal's tasks and backlog, made once per goal: what's typed narrows
/// both as it changes.
pub fn ensure_search(m: &mut MainWindow, cx: &mut Context<MainWindow>) {
    if m.goal_page.search.is_some() {
        return;
    }
    let input = kit::Input::new(cx, "Search tasks", false);
    cx.subscribe(&input.field, |m: &mut MainWindow, field, _: &crate::ui::text_input::FieldChanged, cx| {
        // A field from a goal left behind says nothing about this one.
        if m.goal_page.search.as_ref().is_none_or(|i| i.field != field) {
            return;
        }
        let q = field.read(cx).text().trim().to_string();
        if q != m.goal_page.q {
            m.goal_page.q = q;
            cx.notify();
        }
    })
    .detach();
    m.goal_page.search = Some(input);
}

/// "Continue to wave 2": `POST goals/:g/waves/:n/continue`; "The goal goes on" under the gate.
pub fn continue_wave(m: &mut MainWindow, gr: &str, n: i64, cx: &mut Context<MainWindow>) {
    run(m, format!("wave-continue:{gr}:{n}"), Some(format!("wgate:{gr}")), false, format!("goals/{gr}/waves/{n}/continue"), json!({}), cx, move |_, v, _| {
        if v["let_start"] == true { format!("Wave {n} can start") } else { "The goal goes on".into() }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use ::core::prelude::v1::test;

    #[test]
    fn waves_say_when_they_ran_and_what_they_wait_for() {
        let w1 = json!({"wave": 1, "name": "Foundation", "state": "done"});
        let w2 = json!({"wave": 2, "state": "running", "stop_after": true});
        let w3 = json!({"wave": 3, "state": "waiting"});
        let h = head(&w2, Some(&w1), &[]);
        assert_eq!((h.title.as_str(), h.meta.as_str(), h.dot, h.stop), ("Wave 2", "Now", St::Working, true));
        assert_eq!(head(&w3, Some(&w2), &[]).meta, "After wave 2 and your review");
        assert_eq!(head(&w1, None, &[]).title, "Wave 1 · Foundation");
        let stopped = json!({"wave": 1, "state": "stopped"});
        assert_eq!(gate(&stopped, Some(&w2)).unwrap().button, "Continue to wave 2");
        assert_eq!(gate(&stopped, Some(&w2)).unwrap().kind, Kind::Review);
        assert_eq!(head(&stopped, None, &[]).meta, "◐ Done · ready for review");
        assert_eq!(head(&json!({"wave": 2, "state": "held"}), Some(&w1), &[]).meta, "‖ Held");
        assert_eq!(gate(&w1, Some(&w2)), None);
    }

    #[test]
    fn a_design_task_row_carries_the_design_pill() {
        assert!(wrow(&json!({"ref": "T1", "title": "Concepts", "kind": "design"})).design);
        assert!(!wrow(&json!({"ref": "T2", "title": "Build it", "kind": "agent"})).design);
        assert!(kit::is_design(&json!({"kind": "design"})) && !kit::is_design(&json!({"kind": "human"})));
        assert!(wrow(&json!({"ref": "T3", "title": "Compare queues", "kind": "research"})).research);
    }

    #[test]
    fn a_build_task_held_by_a_design_awaiting_approval_says_so() {
        let design = json!({"ref": "T1", "id": 1, "kind": "design", "status": "needs", "needs_reason": "approval", "wave": 1, "design_approval": {"state": "waiting", "round": 1}});
        let build = json!({"ref": "T2", "id": 2, "status": "queued", "wave": 2, "waiting": "Waits for T1", "waits_for_state": [{"ref": "T1", "done": false}]});
        let free = json!({"ref": "T3", "id": 3, "status": "queued", "wave": 2, "waiting": "Waits for T9", "waits_for_state": [{"ref": "T9", "done": false}]});
        let g = json!({"tasks": [design, build, free], "waves": [{"wave": 1, "state": "running"}, {"wave": 2, "state": "waiting"}]});
        let lines: Vec<(String, String)> = cards(&g).iter().flat_map(|c| c.rows.iter().map(|w| (w.r.clone(), w.row.line.clone()))).collect();
        assert!(lines.contains(&("T2".into(), WAITS_APPROVAL.into())), "{lines:?}");
        assert!(!lines.iter().any(|(r, l)| r == "T3" && l == WAITS_APPROVAL), "{lines:?}");
        // Approved: the build task's line is its own again.
        let approved = json!({"ref": "T1", "kind": "design", "status": "working", "design_approval": {"state": "approved"}});
        assert_ne!(wrow_in(&build, &approvals(&[approved])).row.line, WAITS_APPROVAL);
    }

    #[test]
    fn a_task_whose_start_failed_offers_to_try_again() {
        assert!(wrow(&json!({"ref": "T1", "status": "needs", "needs_reason": "start_failed"})).retry);
        assert!(wrow(&json!({"ref": "T2", "status": "queued", "start_retry_at": "2026-11-02T15:05:00Z"})).retry);
        assert!(!wrow(&json!({"ref": "T3", "status": "queued", "start_retry_at": "2026-11-02T15:05:00Z", "starting": true})).retry);
        assert!(!wrow(&json!({"ref": "T4", "status": "queued"})).retry);
        assert!(!wrow(&json!({"ref": "T5", "status": "needs", "needs_reason": "question"})).retry);
    }

    #[test]
    fn a_failed_wave_stops_asking_once_the_goal_went_on() {
        let w6 = json!({"wave": 6, "state": "running"});
        let holding = json!({"wave": 5, "state": "failed", "failed": ["T36"], "passed": false});
        assert_eq!(gate(&holding, Some(&w6)).unwrap().text, "T36 failed. Wave 6 waits.");
        let released = json!({"wave": 5, "state": "failed", "failed": ["T36"], "passed": true});
        assert_eq!(gate(&released, Some(&w6)), None);
        assert_eq!(gate(&released, None), None);
    }

    #[test]
    fn the_pr_column_says_where_the_work_lands() {
        assert_eq!(pr_cell(&json!({"pr": {"num": 398, "state": "MERGED"}})), "PR #398 merged");
        assert_eq!(pr_cell(&json!({"pr": {"num": 4, "state": "OPEN", "stage": {"label": "In review"}}})), "PR #4 · In review");
        assert_eq!(pr_cell(&json!({"status": "queued", "ships_pr": true})), "Ships one PR");
        assert_eq!(pr_cell(&json!({"status": "queued", "ships_pr": true, "same_pr": 1666})), "Shares T1666's PR");
        assert_eq!(pr_cell(&json!({"status": "queued", "ships_pr": true, "same_pr": null})), "Ships one PR");
        assert_eq!(pr_cell(&json!({"status": "done", "ships_pr": true, "no_pr": "not needed"})), "No PR: not needed");
    }

    #[test]
    fn shared_tasks_sit_under_the_goal_they_came_from() {
        let g6 = json!({"id": 6, "ref": "G6", "name": "Import from CSV"});
        let g2 = json!({"id": 2, "ref": "G2", "name": "Search filters"});
        let g = json!({"ref": "G1", "tasks": [{"ref": "T1", "status": "queued"}], "shared": [
            {"id": 9, "ref": "T9", "status": "queued", "goal": g6},
            {"id": 4, "ref": "T4", "status": "done", "goal": g2},
            {"id": 7, "ref": "T7", "status": "queued", "goal": g6},
        ]});
        let cs = cards(&g);
        let shared: Vec<(&str, String, Vec<&str>)> = cs[1..].iter().map(|c| (c.key.as_str(), c.head.as_ref().unwrap().title.clone(), c.rows.iter().map(|r| r.r.as_str()).collect())).collect();
        assert_eq!(
            shared,
            vec![("shared:G2", "From G2 Search filters".to_string(), vec!["T4"]), ("shared:G6", "From G6 Import from CSV".to_string(), vec!["T7", "T9"])],
            "a card per source goal, lowest ref first, each in id order"
        );
    }

    /// Waves 1–4 done, wave 5 running with one task working and one queued, wave 6 to come.
    fn big() -> Value {
        let mut tasks = vec![];
        let mut waves = vec![];
        for w in 1..=6 {
            let state = match w { 1..=4 => "done", 5 => "running", _ => "waiting" };
            waves.push(json!({"wave": w, "state": state}));
            for k in 0..3 {
                let status = match (w, k) { (1..=4, _) => "done", (5, 0) => "working", _ => "queued" };
                tasks.push(json!({"ref": format!("T{w}{k}"), "title": "Work", "status": status, "wave": w}));
            }
        }
        json!({"ref": "G5", "tasks": tasks, "waves": waves})
    }

    fn heads(cs: &[Card]) -> Vec<(String, usize, Option<bool>)> {
        cs.iter().map(|c| (c.head.as_ref().map(|h| h.title.clone()).unwrap_or_default(), c.rows.len(), c.fold.as_ref().map(|f| f.1))).collect()
    }

    #[test]
    fn a_run_of_done_waves_folds_into_one_row() {
        let cs = shape(cards(&big()), Show::All, &HashMap::new(), true);
        assert_eq!(heads(&cs), vec![("Waves 1–4".into(), 0, Some(false)), ("Wave 5".into(), 3, None), ("Wave 6".into(), 3, None)]);
        assert_eq!(cs[0].head.as_ref().unwrap().meta, "All done · 12 tasks");

        let open = HashMap::from([("fold:w1".to_string(), true)]);
        let cs = shape(cards(&big()), Show::All, &open, true);
        assert_eq!(heads(&cs)[..3], [("Waves 1–4".into(), 0, Some(true)), ("Wave 1".into(), 0, Some(false)), ("Wave 2".into(), 0, Some(false))], "opened, the run lists its waves, each one row");
        assert!(cs[1].head.as_ref().unwrap().meta.starts_with("3 tasks · Done"));

        let open = HashMap::from([("fold:w1".to_string(), true), ("w2".to_string(), true)]);
        assert_eq!(heads(&shape(cards(&big()), Show::All, &open, true))[2], ("Wave 2".into(), 3, Some(true)), "an opened wave lists its tasks");
    }

    #[test]
    fn a_few_done_waves_stay_as_they_are() {
        let mut g = big();
        for w in g["waves"].as_array_mut().unwrap().iter_mut().take(2) {
            w["state"] = json!("running");
        }
        let cs = shape(cards(&g), Show::All, &HashMap::new(), true);
        assert!(cs.iter().all(|c| c.fold.is_none()), "two done waves don't fold");
        assert_eq!(cs.len(), 6);
    }

    #[test]
    fn a_done_wave_with_a_task_not_done_never_folds() {
        let mut g = big();
        g["tasks"][4]["status"] = json!("queued");
        let cs = shape(cards(&g), Show::All, &HashMap::new(), true);
        assert_eq!(heads(&cs)[..3], [("Wave 1".into(), 0, Some(false)), ("Wave 2".into(), 3, None), ("Waves 3–4".into(), 0, Some(false))]);
    }

    #[test]
    fn the_chips_count_and_narrow_the_rows() {
        let raw = cards(&big());
        assert_eq!(counts(&raw), [6, 1, 5, 0, 12, 18]);
        let cs = shape(raw.clone(), Show::NotDone, &HashMap::new(), true);
        assert_eq!(heads(&cs), vec![("Wave 5".into(), 3, None), ("Wave 6".into(), 3, None)], "Not done drops the done waves");
        let cs = shape(raw.clone(), Show::Working, &HashMap::new(), true);
        assert_eq!(heads(&cs), vec![("Wave 5".into(), 1, None)], "a wave with nothing left under the chip goes");
        assert!(shape(raw, Show::Review, &HashMap::new(), true).is_empty());
    }

    #[test]
    fn a_search_matches_title_ref_or_pr_and_never_folds_a_match() {
        let mut g = big();
        g["tasks"][3]["title"] = json!("Tablet header");
        g["tasks"][16]["pr"] = json!({"num": 1212, "state": "OPEN"});
        let found = |q: &str| search(cards(&g), q).iter().flat_map(|c| c.rows.iter().map(|r| r.r.clone())).collect::<Vec<_>>();
        assert_eq!(found("tablet HEAD"), ["T20"], "the title, any case");
        assert_eq!(found("t52"), ["T52"], "the T-number");
        assert_eq!(found("#1212"), ["T61"], "the PR number");
        assert_eq!(found("1212"), ["T61"]);
        assert!(found("nothing like it").is_empty());
        assert_eq!(search(cards(&g), "").len(), cards(&g).len(), "no search keeps every card");

        let cs = shape(search(cards(&g), "tablet"), Show::All, &HashMap::new(), false);
        assert_eq!(heads(&cs), vec![("Wave 2".into(), 1, None)], "a match in a done wave shows, unfolded");
    }

    #[test]
    fn a_big_goal_opens_on_not_done() {
        assert_eq!(default_show(&[6, 1, 5, 0, 12, 18]), Show::All, "small goals show every task");
        assert_eq!(default_show(&[6, 1, 5, 0, 30, 36]), Show::NotDone);
        assert_eq!(default_show(&[0, 0, 0, 0, 36, 36]), Show::All, "with every task done, All");
        assert_eq!(Show::from_param("not-done"), Some(Show::NotDone));
        assert_eq!(Show::from_param("bogus"), None);
    }

    #[test]
    fn opening_at_a_folded_wave_opens_its_fold_and_run() {
        let raw = cards(&big());
        assert_eq!(reveal(&raw, Show::All, 3), (vec!["w3".to_string(), "fold:w1".to_string()], false));
        assert_eq!(reveal(&raw, Show::NotDone, 3).1, true, "the chip goes to All to show a done wave");
        assert_eq!(reveal(&raw, Show::NotDone, 5), (vec![], false));
        assert_eq!(reveal(&raw, Show::Review, 5), (vec![], true));
        assert_eq!(reveal(&raw, Show::All, 9), (vec![], false));
    }

    #[test]
    fn a_goal_without_waves_is_one_card_without_a_header() {
        let g = json!({"ref": "G1", "tasks": [{"ref": "T1", "status": "queued"}, {"ref": "T2", "status": "done"}]});
        let cs = cards(&g);
        assert_eq!(cs.len(), 1);
        assert!(cs[0].head.is_none());
        assert_eq!(cs[0].rows.len(), 2);
    }
}

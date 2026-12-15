//! Release lines (`GET /releases/lines`): the Releases overview's table of lines, once a project has
//! any; a line's page; and a build's page. A line's page shows what is merged but in no build yet,
//! then its builds: the newest few of each channel side by side, or one channel's every build by
//! month. Its Your work view lists the line's tasks with the first build each reached in each
//! channel, then others' changes to the files those tasks touched. A build's page (`GET
//! /releases/:ref`) says where it came from and holds its tasks by goal; a failed one says why and
//! what it held. The long lists are one virtual list, paged from the board. Read-only: lines are set
//! up with `tb release line`, and the board's sweeps find the builds.
use crate::app::{MainWindow, Page};
use crate::fmt::{self, arr, i, opt_s, s};
use crate::theme::Theme;
use crate::ui::text_input::FieldChanged;
use crate::ui::{goal, kit, releases};
use gpui_kit::prelude::*;
use gpui_kit::*;
use serde_json::Value;
use std::collections::HashMap;

/// A line's channels, earliest stage first.
pub const CHANNELS: [&str; 3] = ["nightly", "early_access", "official"];
const PAGE_X: f32 = 28.;
const MAX_W: f32 = 960.;
/// The builds a channel's column shows beside the others.
pub const FEW: usize = 5;
/// How many builds or tasks a list asks for at first, and how many more each Show more asks for.
pub const PAGE: usize = 50;
/// The windows Others' changes looks back over, in days.
pub const DAYS: [u32; 4] = [7, 14, 30, 90];
const DEFAULT_DAYS: u32 = 14;
/// The tasks in no build yet a line asks for; past it the count says "100+".
const MERGED: usize = 100;

pub fn channel_label(c: &str) -> &'static str {
    match c {
        "nightly" => "Nightly beta",
        "early_access" => "Early access",
        "official" => "Official",
        _ => "No build yet",
    }
}

/// What a line's page shows: its builds (every channel, or one), or the owner's work on it.
#[derive(Clone, Debug, PartialEq)]
pub enum View {
    Builds(Option<String>),
    Work,
}

/// A line's page: the project, the line's name and the view.
#[derive(Clone, Debug, PartialEq)]
pub struct LineAt {
    pub project: String,
    pub line: String,
    pub view: View,
}

impl LineAt {
    pub fn new(project: impl Into<String>, line: impl Into<String>) -> LineAt {
        LineAt { project: project.into(), line: line.into(), view: View::Builds(None) }
    }

    fn with(&self, view: View) -> LineAt {
        LineAt { view, ..self.clone() }
    }
}

/// One GET the open page needs, under the key its answer is kept by. The key leaves out the paging,
/// so a page asking for more keeps showing what it has until the bigger answer comes.
#[derive(Clone, Debug, PartialEq, Hash)]
pub struct Fetch {
    pub key: String,
    pub path: String,
    pub q: Vec<(&'static str, String)>,
}

#[derive(Default)]
pub struct State {
    /// The board's answers, by [`Fetch::key`].
    pub got: HashMap<String, Value>,
    /// Why the last ask failed, by key, until one comes back.
    pub errs: HashMap<String, String>,
    /// How many builds a one-channel list asks for, by its key (at least [`PAGE`]).
    pub limits: HashMap<String, usize>,
    /// How many tasks Your work asks for (at least [`PAGE`]).
    pub work_limit: usize,
    /// How far back Others' changes looks, in days (0: [`DEFAULT_DAYS`]).
    pub days: u32,
    /// The in-no-build-yet bar, opened to its tasks.
    pub merged_open: bool,
    /// The build page's filter over its tasks.
    pub filter: Option<kit::Input>,
    pub q: String,
    list: Option<VList>,
}

impl State {
    pub fn days(&self) -> u32 {
        if self.days == 0 { DEFAULT_DAYS } else { self.days }
    }

    fn limit(&self, key: &str) -> usize {
        self.limits.get(key).copied().unwrap_or(0).max(PAGE)
    }

    fn work_limit(&self) -> usize {
        self.work_limit.max(PAGE)
    }
}

// ------------------------------------------------------------------ fetching

fn lines_key(p: &str) -> String {
    format!("lines/{p}")
}
fn merged_key(p: &str, l: &str) -> String {
    format!("merged/{p}/{l}")
}
fn chan_key(p: &str, l: &str, c: &str) -> String {
    format!("chan/{p}/{l}/{c}")
}
fn work_key(p: &str, l: &str) -> String {
    format!("work/{p}/{l}")
}
fn related_key(p: &str, l: &str) -> String {
    format!("related/{p}/{l}")
}
fn build_key(r: &str) -> String {
    format!("build/{r}")
}
fn older_key(r: &str) -> String {
    format!("older/{r}")
}

fn lines_fetch(p: &str) -> Fetch {
    Fetch { key: lines_key(p), path: "releases/lines".into(), q: vec![("project", p.into())] }
}
fn merged_fetch(p: &str, l: &str) -> Fetch {
    Fetch { key: merged_key(p, l), path: format!("releases/lines/{l}/tasks"), q: vec![("project", p.into()), ("stage", "merged".into()), ("limit", MERGED.to_string())] }
}
fn chan_fetch(p: &str, l: &str, c: &str, limit: usize) -> Fetch {
    Fetch { key: chan_key(p, l, c), path: "releases".into(), q: vec![("project", p.into()), ("line", l.into()), ("channel", c.into()), ("limit", limit.to_string())] }
}

/// What the open page fetches: the overview, each project's lines and what waits in each; a line's
/// page, its builds or its work; a build's page, the build and its neighbours in its channel.
pub fn wanted(m: &MainWindow) -> Vec<Fetch> {
    let st = &m.lines;
    let mut out = vec![];
    match &m.page {
        Page::Releases => {
            for p in releases::projects_on(m.state()) {
                out.push(lines_fetch(&p));
                for l in lines_of(st, &p) {
                    out.push(merged_fetch(&p, s(l, "name")));
                }
            }
        }
        Page::Line(at) => {
            let (p, l) = (at.project.as_str(), at.line.as_str());
            out.push(lines_fetch(p));
            match &at.view {
                View::Builds(None) => {
                    out.push(merged_fetch(p, l));
                    for c in line_of(st, p, l).map(used).unwrap_or_default() {
                        out.push(chan_fetch(p, l, c, FEW));
                    }
                }
                View::Builds(Some(c)) => {
                    out.push(merged_fetch(p, l));
                    out.push(chan_fetch(p, l, c, st.limit(&chan_key(p, l, c))));
                }
                View::Work => {
                    out.push(Fetch { key: work_key(p, l), path: format!("releases/lines/{l}/tasks"), q: vec![("project", p.into()), ("limit", st.work_limit().to_string())] });
                    out.push(Fetch { key: related_key(p, l), path: format!("releases/lines/{l}/related"), q: vec![("project", p.into()), ("days", st.days().to_string())] });
                }
            }
        }
        Page::Build(r) => {
            out.push(Fetch { key: build_key(r), path: format!("releases/{r}"), q: vec![] });
            if let Some(b) = st.got.get(&build_key(r)) {
                if let Some(l) = opt_s(b, "line") {
                    let (p, c) = (s(b, "project"), s(b, "channel"));
                    out.push(chan_fetch(p, l, c, PAGE));
                    let mut older = chan_fetch(p, l, c, 1);
                    older.key = older_key(r);
                    older.q.push(("before", r.clone()));
                    out.push(older);
                }
            }
        }
        _ => {}
    }
    out
}

/// The answers that came: each one replaces what was there; a failed one is kept as an error beside
/// the older answer, so the page says it can't load rather than Loading for ever.
pub fn land(st: &mut State, got: Vec<(String, Result<Value, String>)>) {
    for (k, v) in got {
        match v {
            Ok(v) => {
                st.errs.remove(&k);
                st.got.insert(k, v);
            }
            Err(e) => {
                st.errs.insert(k, e);
            }
        }
    }
}

/// A project's lines, as last fetched.
pub fn lines_of<'a>(st: &'a State, p: &str) -> &'a [Value] {
    st.got.get(&lines_key(p)).map(|v| arr(v, "lines")).unwrap_or(&[])
}

fn line_of<'a>(st: &'a State, p: &str, l: &str) -> Option<&'a Value> {
    lines_of(st, p).iter().find(|x| s(x, "name").eq_ignore_ascii_case(l))
}

/// The channels a line builds on: official always; nightly and early access once set up or built.
pub fn used(line: &Value) -> Vec<&'static str> {
    CHANNELS.into_iter().filter(|c| *c == "official" || i(&line["channels"][*c], "releases") > 0 || opt_s(line, c).is_some_and(|x| !x.trim().is_empty())).collect()
}

/// "3 channels" or "Official only".
pub fn channels_text(line: &Value) -> String {
    match used(line).len() {
        1 => "Official only".into(),
        n => format!("{n} channels"),
    }
}

/// "375 tags still to read", while a line's older tags are being filled in.
fn backfill_text(line: &Value) -> Option<String> {
    let n = i(line, "waiting_tags");
    (n > 0).then(|| format!("{n} {} still to read", if n == 1 { "tag" } else { "tags" }))
}

/// How many tasks wait in no build yet: "3", "100+" when there are more than it asked for.
fn merged_count(v: &Value) -> (usize, String) {
    let n = arr(v, "tasks").len();
    (n, if v["more"] == true { format!("{n}+") } else { n.to_string() })
}

/// A build's date: "Today, 2:04 AM", "Dec 2, 4:10 PM".
fn when(r: &Value) -> String {
    opt_s(r, "made_at").or(opt_s(r, "cut_at")).and_then(fmt::parse).map(|t| releases::cut_at(t, fmt::now())).unwrap_or_default()
}

/// A build's line under its name: when, and how many of the owner's tasks it first brought.
pub fn build_meta(r: &Value) -> String {
    let n = i(r, "tasks");
    [when(r), if n > 0 { format!("{n} of yours") } else { String::new() }].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")
}

/// The builds of a one-channel list, as items: a heading for each month, then its builds.
fn by_month(builds: &[Value]) -> Vec<Item> {
    let mut out = vec![];
    let mut last = String::new();
    for (ix, r) in builds.iter().enumerate() {
        let month = opt_s(r, "made_at").or(opt_s(r, "cut_at")).and_then(fmt::parse).map(|t| fmt::local(t).format("%B %Y").to_string()).unwrap_or_default();
        if month != last {
            out.push(Item::Month(month.clone()));
            last = month;
        }
        out.push(Item::Build(ix));
    }
    out
}

/// The build page's neighbours in its channel: (newer, older), each `(ref, name)`. Newer is only
/// known while the channel's newest page reaches back to this build.
pub fn neighbours(st: &State, r: &str) -> (Option<(String, String)>, Option<(String, String)>) {
    let pick = |v: &Value| (s(v, "ref").to_string(), s(v, "name").to_string());
    let older = st.got.get(&older_key(r)).and_then(|v| arr(v, "releases").first()).map(pick);
    let Some(b) = st.got.get(&build_key(r)) else { return (None, older) };
    let Some(l) = opt_s(b, "line") else { return (None, older) };
    let list = st.got.get(&chan_key(s(b, "project"), l, s(b, "channel"))).map(|v| arr(v, "releases")).unwrap_or(&[]);
    let id = i(b, "id");
    let newer = list.iter().filter(|x| i(x, "id") > id).last().filter(|_| list.iter().any(|x| i(x, "id") <= id) || list.len() < PAGE).map(pick);
    (newer, older)
}

/// A build's tasks by goal, keeping the tasks the filter matches (by ref or title) and the goals
/// left with any.
pub fn filtered(groups: &[Value], q: &str) -> Vec<(Value, Vec<Value>)> {
    let q = q.trim().to_lowercase();
    groups
        .iter()
        .filter_map(|g| {
            let tasks: Vec<Value> = arr(g, "tasks").iter().filter(|t| q.is_empty() || s(t, "ref").to_lowercase() == q || s(t, "title").to_lowercase().contains(&q) || opt_s(g, "name").is_some_and(|n| n.to_lowercase().contains(&q))).cloned().collect();
            (!tasks.is_empty()).then(|| (g.clone(), tasks))
        })
        .collect()
}

// ------------------------------------------------------------------ the list

#[derive(Clone, Debug, PartialEq)]
enum Item {
    Merged,
    MergedTask(usize),
    Columns,
    Month(String),
    Build(usize),
    Earlier,
    YourHead,
    Task(usize),
    Older,
    OthersHead,
    Change(usize),
    /// Loading, empty, or why it can't load, for the key's answer.
    Note(String, String),
    Facts,
    TasksHead,
    /// A goal heading of the build's tasks (`false`) or of what a failed build held (`true`).
    Goal(bool, usize),
    Row(bool, usize, usize),
    HeldHead,
    End,
}

/// The open page's list: what it holds, and how each item looked.
struct VList {
    key: String,
    state: ListState,
    items: Vec<Item>,
    sigs: Vec<String>,
}

fn sync(st: &mut State, key: &str, items: Vec<Item>, sigs: Vec<String>) {
    let h = match &mut st.list {
        Some(h) if h.key == key => h,
        slot => slot.insert(VList { key: key.to_string(), state: ListState::new(items.len(), ListAlignment::Top, px(800.)), items: items.clone(), sigs: sigs.clone() }),
    };
    if h.items != items {
        let keep = h.items.len().saturating_sub(1);
        if items.len() > keep && items[..keep] == h.items[..keep] {
            h.state.splice(keep..h.items.len(), items.len() - keep);
        } else {
            h.state.reset(items.len());
        }
        h.sigs = vec![String::new(); items.len()];
        h.items = items;
    }
    for (ix, s) in sigs.iter().enumerate() {
        if h.sigs.get(ix) != Some(s) {
            h.state.remeasure_items(ix..ix + 1);
        }
    }
    h.sigs = sigs;
}

/// A note for an answer not here yet: Loading, or why it can't load.
fn note(st: &State, key: &str, what: &str) -> Item {
    match st.errs.get(key) {
        Some(_) => Item::Note(key.into(), format!("Can't load {what}.")),
        None => Item::Note(key.into(), "Loading…".into()),
    }
}

fn line_items(st: &State, at: &LineAt) -> Vec<Item> {
    let (p, l) = (at.project.as_str(), at.line.as_str());
    let mut out = vec![];
    if let View::Builds(_) = at.view {
        match st.got.get(&merged_key(p, l)) {
            Some(v) => {
                out.push(Item::Merged);
                if st.merged_open {
                    out.extend((0..arr(v, "tasks").len()).map(Item::MergedTask));
                }
            }
            None => out.push(note(st, &merged_key(p, l), "what's in no build yet")),
        }
    }
    match &at.view {
        View::Builds(None) => out.push(Item::Columns),
        View::Builds(Some(c)) => match st.got.get(&chan_key(p, l, c)) {
            Some(v) if arr(v, "releases").is_empty() => out.push(Item::Note(String::new(), format!("No {} builds yet.", channel_label(c).to_lowercase()))),
            Some(v) => {
                out.extend(by_month(arr(v, "releases")));
                if v["more"] == true {
                    out.push(Item::Earlier);
                }
            }
            None => out.push(note(st, &chan_key(p, l, c), "the builds")),
        },
        View::Work => {
            out.push(Item::YourHead);
            match st.got.get(&work_key(p, l)) {
                Some(v) => {
                    out.extend((0..arr(v, "tasks").len()).map(Item::Task));
                    if v["more"] == true {
                        out.push(Item::Older);
                    }
                }
                None => out.push(note(st, &work_key(p, l), "your tasks")),
            }
            out.push(Item::OthersHead);
            match st.got.get(&related_key(p, l)) {
                Some(v) => out.extend((0..arr(v, "changes").len()).map(Item::Change)),
                None => out.push(note(st, &related_key(p, l), "others' changes")),
            }
        }
    }
    out.push(Item::End);
    out
}

fn build_items(st: &State, r: &str) -> Vec<Item> {
    let Some(b) = st.got.get(&build_key(r)) else { return vec![note(st, &build_key(r), "this build"), Item::End] };
    let mut out = vec![Item::Facts, Item::TasksHead];
    let gs = filtered(arr(b, "groups"), &st.q);
    for (gi, (g, tasks)) in gs.iter().enumerate() {
        if opt_s(g, "goal").is_some() {
            out.push(Item::Goal(false, gi));
        }
        out.extend((0..tasks.len()).map(|ti| Item::Row(false, gi, ti)));
    }
    if gs.is_empty() {
        out.push(Item::Note(String::new(), if st.q.trim().is_empty() { "None of your tasks are in it.".into() } else { "No task matches.".into() }));
    }
    let held = arr(b, "held");
    if !held.is_empty() {
        out.push(Item::HeldHead);
        for (gi, g) in held.iter().enumerate() {
            if opt_s(g, "goal").is_some() {
                out.push(Item::Goal(true, gi));
            }
            out.extend((0..arr(g, "tasks").len()).map(|ti| Item::Row(true, gi, ti)));
        }
    }
    out.push(Item::End);
    out
}

/// How an item looks, so only the ones that changed are measured again.
fn sig(m: &MainWindow, it: &Item) -> String {
    let st = &m.lines;
    let at = match &m.page {
        Page::Line(at) => Some(at),
        _ => None,
    };
    let got = |k: Option<String>| k.and_then(|k| st.got.get(&k));
    let pl = |f: fn(&str, &str) -> String| at.map(|a| f(&a.project, &a.line));
    match it {
        Item::Merged => format!("{}:{}", st.merged_open, got(pl(merged_key)).map_or(0, |v| arr(v, "tasks").len())),
        Item::MergedTask(ix) => got(pl(merged_key)).map(|v| arr(v, "tasks").get(*ix).map(Value::to_string).unwrap_or_default()).unwrap_or_default(),
        Item::Columns => at.map(|a| used_sig(st, &a.project, &a.line)).unwrap_or_default(),
        Item::Build(ix) => match at.map(|a| &a.view) {
            Some(View::Builds(Some(c))) => got(at.map(|a| chan_key(&a.project, &a.line, c))).and_then(|v| arr(v, "releases").get(*ix)).map(Value::to_string).unwrap_or_default(),
            _ => String::new(),
        },
        Item::Task(ix) => got(pl(work_key)).and_then(|v| arr(v, "tasks").get(*ix)).map(Value::to_string).unwrap_or_default(),
        Item::Change(ix) => got(pl(related_key)).and_then(|v| arr(v, "changes").get(*ix)).map(Value::to_string).unwrap_or_default(),
        Item::OthersHead => format!("{}:{:?}", st.days(), got(pl(related_key)).map(|v| arr(v, "changes").len())),
        Item::YourHead => format!("{:?}", got(pl(work_key)).map(|v| (arr(v, "tasks").len(), v["more"] == true))),
        Item::Note(k, text) => format!("{text}:{}", st.errs.contains_key(k)),
        Item::Facts | Item::TasksHead | Item::Goal(..) | Item::Row(..) => match &m.page {
            Page::Build(r) => format!("{}:{}", st.q, got(Some(build_key(r))).map(|v| v.to_string().len()).unwrap_or(0)),
            _ => String::new(),
        },
        _ => String::new(),
    }
}

fn used_sig(st: &State, p: &str, l: &str) -> String {
    CHANNELS.iter().map(|c| st.got.get(&chan_key(p, l, c)).map(|v| v.to_string()).unwrap_or_default()).collect::<Vec<_>>().join("|") + &line_of(st, p, l).map(Value::to_string).unwrap_or_default()
}

// ------------------------------------------------------------------ the overview's table

/// "3 lines in 2 projects", once every project's lines have come and one has any.
pub fn summary(m: &MainWindow, projects: &[String]) -> Option<String> {
    if projects.iter().any(|p| !m.lines.got.contains_key(&lines_key(p))) {
        return None;
    }
    let with: Vec<&String> = projects.iter().filter(|p| !lines_of(&m.lines, p).is_empty()).collect();
    let n: usize = with.iter().map(|p| lines_of(&m.lines, p).len()).sum();
    (n > 0).then(|| format!("{} in {}", fmt::plural(n as i64, "line", "lines"), fmt::plural(projects.len() as i64, "project", "projects")))
}

const COLS: [&str; 5] = ["Line", "In no build yet", "Nightly beta", "Early access", "Official"];

fn cell(first: bool) -> Div {
    div().flex_none().min_w_0().w(relative(if first { 0.24 } else { 0.19 })).flex().flex_col().gap(px(2.)).pr(px(12.))
}

/// The overview as a table of lines, by project, when a project has any. A project with none is
/// one row, Official only, that opens its releases.
pub fn table(m: &MainWindow, t: &Theme, projects: &[String], cx: &mut Context<MainWindow>) -> Option<Stateful<Div>> {
    if projects.iter().all(|p| lines_of(&m.lines, p).is_empty()) {
        return None;
    }
    let muted = |text: String| div().text_size(px(12.)).text_color(t.muted).truncate().child(text);
    let mut head = div().flex().items_center().h(px(32.)).px(px(12.)).border_b_1().border_color(t.border).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted);
    for (ix, c) in COLS.iter().enumerate() {
        head = head.child(cell(ix == 0).child(*c));
    }
    let mut table = div().id("releases-lines").debug_selector(|| "releases-lines".into()).flex().flex_col().max_w(px(MAX_W)).rounded(px(12.)).border_1().border_color(t.border).bg(t.card).overflow_hidden().child(head);
    for p in projects {
        table = table.child(div().px(px(12.)).pt(px(14.)).pb(px(4.)).text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(t.muted).child(p.to_uppercase()));
        let lines = lines_of(&m.lines, p);
        if lines.is_empty() {
            let mut row = releases::target(t, SharedString::from(format!("releases-lines-row-{p}"))).flex().items_start().px(px(12.)).py(px(10.)).border_t_1().border_color(t.divider);
            row = row.child(cell(true).child(div().font_weight(FontWeight::BOLD).child(p.clone())).child(muted("Official only".into())));
            let l = m.releases.lists.get(p);
            let waiting = l.map(|l| i(l, "unreleased")).unwrap_or(0);
            row = row.child(cell(false).child(if waiting > 0 { div().child(fmt::plural(waiting, "task", "tasks")) } else { muted("None".into()) }));
            row = row.child(cell(false).child(muted("Not used".into()))).child(cell(false).child(muted("Not used".into())));
            let latest = l.map(|l| releases::card(l, fmt::now())).and_then(|c| c.latest);
            row = row.child(cell(false).child(match latest {
                Some(r) => div().flex().flex_col().child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(r.name)).child(muted(r.when)),
                None => muted("None".into()),
            }));
            let p = p.clone();
            table = table.child(row.on_click(cx.listener(move |m, _, _, cx| m.go(Page::ReleasesOf(p.clone()), cx))));
            continue;
        }
        for line in lines {
            table = table.child(table_row(m, t, p, line, cx));
        }
    }
    Some(table)
}

fn table_row(m: &MainWindow, t: &Theme, p: &str, line: &Value, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let name = s(line, "name").to_string();
    let muted = |text: String| div().text_size(px(12.)).text_color(t.muted).truncate().child(text);
    let id = format!("releases-lines-row-{p}-{name}");
    let sel = id.clone();
    let mut row = releases::target(t, SharedString::from(id)).debug_selector(move || sel.clone()).flex().items_start().px(px(12.)).py(px(10.)).border_t_1().border_color(t.divider).text_size(px(13.));
    row = row.child(cell(true).child(div().font_weight(FontWeight::BOLD).truncate().child(name.clone())).child(muted(channels_text(line))).children(backfill_text(line).map(muted)));
    row = row.child(cell(false).child(match m.lines.got.get(&merged_key(p, &name)) {
        Some(v) if !arr(v, "tasks").is_empty() => div().child(format!("{} {}", merged_count(v).1, if merged_count(v).0 == 1 { "task" } else { "tasks" })),
        Some(_) => muted("None".into()),
        None => muted(String::new()),
    }));
    let on = used(line);
    for c in CHANNELS {
        let latest = &line["channels"][c]["latest"];
        let el = if !on.contains(&c) {
            muted("Not used".into()).into_any_element()
        } else if latest.is_null() {
            muted("None".into()).into_any_element()
        } else {
            let r = s(latest, "ref").to_string();
            let when = when(latest);
            releases::target(t, SharedString::from(format!("releases-lines-{p}-{name}-{c}")))
                .flex()
                .flex_col()
                .mx(px(-6.))
                .px(px(6.))
                .rounded(px(6.))
                .child(div().font_weight(FontWeight::SEMIBOLD).truncate().child(s(latest, "name").to_string()))
                .child(muted(when))
                .on_click(cx.listener(move |m, _, _, cx| {
                    cx.stop_propagation();
                    m.go(Page::Build(r.clone()), cx)
                }))
                .into_any_element()
        };
        row = row.child(cell(false).child(el));
    }
    let at = LineAt::new(p, name);
    row.on_click(cx.listener(move |m, _, _, cx| m.go(Page::Line(at.clone()), cx)))
}

// ------------------------------------------------------------------ a line's page

fn back(t: &Theme, id: &str, label: String, to: Page, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    kit::link(t, SharedString::from(id.to_string()), format!("‹ {label}")).text_size(px(13.)).on_click(cx.listener(move |m, _, _, cx| m.go(to.clone(), cx)))
}

fn line_head(m: &MainWindow, t: &Theme, at: &LineAt, cx: &mut Context<MainWindow>) -> Div {
    let line = line_of(&m.lines, &at.project, &at.line);
    let mut sum = vec![at.project.clone()];
    if let Some(l) = line {
        sum.push(channels_text(l));
        sum.extend(opt_s(l, "tags").map(|x| format!("tags {x}")));
        sum.extend(backfill_text(l));
    }
    let title = div()
        .flex()
        .flex_wrap()
        .items_baseline()
        .gap(px(14.))
        .child(div().debug_selector(|| "line.header.title".into()).text_size(px(22.)).font_weight(FontWeight::BOLD).child(at.line.clone()))
        .child(div().text_size(px(13.)).text_color(t.muted).child(sum.join(" · ")));
    let builds = matches!(at.view, View::Builds(_));
    let (a, b) = (at.with(View::Builds(None)), at.with(View::Work));
    let tabs = div()
        .flex()
        .items_center()
        .gap(px(8.))
        .border_b_1()
        .border_color(t.border)
        .child(kit::tab(t, "line-tab-builds", "Builds", builds).on_click(cx.listener(move |m, _, _, cx| m.go(Page::Line(a.clone()), cx))))
        .child(kit::tab(t, "line-tab-work", "Your work", !builds).on_click(cx.listener(move |m, _, _, cx| m.go(Page::Line(b.clone()), cx))))
        .child(div().flex_1());
    let tabs = match (&at.view, line) {
        (View::Builds(c), Some(l)) if used(l).len() > 1 => {
            let on = used(l);
            let mut labels = vec!["All"];
            labels.extend(on.iter().map(|c| channel_label(c)));
            let pick = c.as_deref().and_then(|c| on.iter().position(|x| *x == c)).map_or(0, |ix| ix + 1);
            let at = at.clone();
            tabs.child(div().pb(px(6.)).child(kit::seg(t, "line-channel", &labels, pick, |ix, el| {
                let at = at.clone();
                let c = ix.checked_sub(1).and_then(|k| on.get(k)).map(|c| c.to_string());
                el.on_click(cx.listener(move |m, _, _, cx| m.go(Page::Line(at.with(View::Builds(c.clone()))), cx)))
            })))
        }
        _ => tabs,
    };
    div().flex().flex_col().gap(px(10.)).max_w(px(MAX_W)).child(back(t, "line-back", "Releases".into(), Page::Releases, cx)).child(title).child(tabs)
}

fn line_page(m: &mut MainWindow, at: &LineAt, window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = cx.global::<Theme>().clone();
    let head = line_head(m, &t, at, cx);
    let missing = m.lines.got.contains_key(&lines_key(&at.project)) && line_of(&m.lines, &at.project, &at.line).is_none();
    let body: AnyElement = if missing {
        div().pt(px(14.)).child(kit::empty(&t, format!("{} has no release line called {}.", at.project, at.line))).into_any_element()
    } else {
        let items = line_items(&m.lines, at);
        let sigs = items.iter().map(|it| sig(m, it)).collect();
        let key = format!("line/{}/{}/{:?}", at.project, at.line, at.view);
        sync(&mut m.lines, &key, items, sigs);
        the_list(m, window, cx)
    };
    page(head, body)
}

fn page(head: Div, body: AnyElement) -> AnyElement {
    div()
        .id("lines-page")
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .line_height(relative(1.4))
        .child(div().flex_none().px(px(PAGE_X)).pt(px(22.)).pb(px(6.)).child(head))
        .child(div().flex_1().min_h_0().child(body))
        .into_any_element()
}

fn the_list(m: &mut MainWindow, _window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let Some(h) = &m.lines.list else { return div().into_any_element() };
    list(h.state.clone(), cx.processor(item)).size_full().into_any_element()
}

fn item(m: &mut MainWindow, ix: usize, window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = cx.global::<Theme>().clone();
    let Some(it) = m.lines.list.as_ref().and_then(|h| h.items.get(ix).cloned()) else { return div().into_any_element() };
    let el = match m.page.clone() {
        Page::Line(at) => line_item(m, &t, &at, &it, cx),
        Page::Build(r) => build_item(m, &t, &r, &it, window, cx),
        _ => None,
    };
    let el = el.unwrap_or_else(|| div().into_any_element());
    div().px(px(PAGE_X)).child(div().max_w(px(MAX_W)).child(el)).into_any_element()
}

fn heading(t: &Theme, text: impl Into<SharedString>, n: Option<String>) -> Div {
    div()
        .flex()
        .items_baseline()
        .gap(px(8.))
        .pt(px(18.))
        .pb(px(6.))
        .child(div().text_size(px(15.)).font_weight(FontWeight::BOLD).child(text.into()))
        .when_some(n, |d, n| d.child(div().text_size(px(13.)).text_color(t.muted).child(n)))
}

fn muted(t: &Theme, text: impl Into<SharedString>) -> Div {
    div().text_size(px(12.)).text_color(t.muted).child(text.into())
}

fn ref_cell(t: &Theme, r: &str) -> Div {
    div().flex_none().w(px(64.)).font_family(t.mono_font.clone()).text_size(px(12.)).text_color(t.muted).child(r.to_string())
}

/// A task of the line: its ref and title, opening its panel.
fn task_line(t: &Theme, id: String, v: &Value, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let r = opt_s(v, "task").or(opt_s(v, "ref")).unwrap_or("").to_string();
    let key = opt_s(v, "jira_key").filter(|k| !k.is_empty()).map(str::to_string);
    let open = r.clone();
    releases::target(t, SharedString::from(id))
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(6.))
        .text_size(px(13.))
        .child(ref_cell(t, &r))
        .child(div().flex_1().min_w_0().truncate().child(s(v, "title").to_string()))
        .when_some(key, |d, k| d.child(div().flex_none().font_family(t.mono_font.clone()).text_size(px(11.)).text_color(t.muted).child(k)))
        .on_click(cx.listener(move |m, _, _, cx| m.open_task(open.clone(), cx)))
}

/// A build in a list: its name (failed or prerelease said so) and when, opening its page.
fn build_line(t: &Theme, id: String, r: &Value, cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let open = s(r, "ref").to_string();
    let failed = opt_s(r, "failed_at").is_some();
    let pre = s(r, "channel") == "official" && r["shipped"] == false;
    releases::target(t, SharedString::from(id))
        .flex()
        .flex_col()
        .gap(px(1.))
        .px(px(10.))
        .py(px(6.))
        .rounded(px(6.))
        .text_size(px(13.))
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(8.))
                .child(div().min_w_0().truncate().font_weight(FontWeight::SEMIBOLD).when(failed, |d| d.text_color(t.down)).child(s(r, "name").to_string()))
                .when(failed, |d| d.child(kit::tone_pill(t, "failed", "Failed")))
                .when(pre, |d| d.child(kit::tone_pill(t, "", "Prerelease"))),
        )
        .child(muted(t, build_meta(r)))
        .on_click(cx.listener(move |m, _, _, cx| m.go(Page::Build(open.clone()), cx)))
}

fn note_el(t: &Theme, key: &str, text: &str, cx: &mut Context<MainWindow>) -> AnyElement {
    if text.starts_with("Can't") {
        return div().px(px(10.)).py(px(6.)).child(releases::cant_load(t, key, text.to_string(), cx)).into_any_element();
    }
    div().px(px(10.)).py(px(10.)).child(kit::help(t, text.to_string())).into_any_element()
}

fn line_item(m: &mut MainWindow, t: &Theme, at: &LineAt, it: &Item, cx: &mut Context<MainWindow>) -> Option<AnyElement> {
    let (p, l) = (at.project.clone(), at.line.clone());
    let st = &m.lines;
    Some(match it {
        Item::Merged => {
            let v = st.got.get(&merged_key(&p, &l))?;
            let (n, text) = merged_count(v);
            let open = st.merged_open;
            releases::target(t, "line-merged")
                .debug_selector(|| "line.merged".into())
                .mt(px(10.))
                .flex()
                .items_center()
                .gap(px(10.))
                .px(px(12.))
                .py(px(10.))
                .rounded(px(10.))
                .border_1()
                .border_color(t.border)
                .bg(t.card)
                .text_size(px(13.))
                .child(div().font_weight(FontWeight::BOLD).child("In no build yet"))
                .child(div().text_color(t.muted).child(if n == 0 { "None".to_string() } else { fmt::plural(n as i64, "task", "tasks").replacen(&n.to_string(), &text, 1) }))
                .child(div().flex_1())
                .when(n > 0, |d| d.child(div().text_color(t.muted).child(if open { "Hide" } else { "Show" })))
                .on_click(cx.listener(move |m, _, _, cx| {
                    if n > 0 {
                        m.lines.merged_open = !m.lines.merged_open;
                        cx.notify();
                    }
                }))
                .into_any_element()
        }
        Item::MergedTask(ix) => {
            let v = arr(st.got.get(&merged_key(&p, &l))?, "tasks").get(*ix)?.clone();
            div().pl(px(12.)).child(task_line(t, format!("line-merged-{ix}"), &v, cx)).into_any_element()
        }
        Item::Columns => columns(m, t, at, cx).into_any_element(),
        Item::Month(name) => div().pt(px(16.)).pb(px(4.)).px(px(10.)).text_size(px(11.)).font_weight(FontWeight::BOLD).text_color(t.muted).child(name.to_uppercase()).into_any_element(),
        Item::Build(ix) => {
            let View::Builds(Some(c)) = &at.view else { return None };
            let r = arr(st.got.get(&chan_key(&p, &l, c))?, "releases").get(*ix)?.clone();
            build_line(t, format!("line-build-{ix}"), &r, cx).into_any_element()
        }
        Item::Earlier => {
            let View::Builds(Some(c)) = &at.view else { return None };
            let key = chan_key(&p, &l, c);
            let total = line_of(st, &p, &l).map(|x| i(&x["channels"][c.as_str()], "releases")).unwrap_or(0);
            let shown = st.got.get(&key).map(|v| arr(v, "releases").len()).unwrap_or(0) as i64;
            let label = if total > shown { format!("Show {} earlier", total - shown) } else { "Show earlier".into() };
            div()
                .py(px(10.))
                .px(px(10.))
                .child(kit::btn_small(t, "line-earlier", label).on_click(cx.listener(move |m, _, _, cx| {
                    let n = m.lines.limit(&key) + PAGE;
                    m.lines.limits.insert(key.clone(), n);
                    m.refresh(cx);
                })))
                .into_any_element()
        }
        Item::YourHead => {
            let v = st.got.get(&work_key(&p, &l));
            let n = v.map(|v| format!("{}{}", arr(v, "tasks").len(), if v["more"] == true { "+" } else { "" }));
            let on = line_of(st, &p, &l).map(used).unwrap_or_else(|| CHANNELS.to_vec());
            let mut cols = div().flex().items_center().px(px(10.)).pb(px(4.)).text_size(px(12.)).font_weight(FontWeight::SEMIBOLD).text_color(t.muted).child(div().flex_1().min_w_0().child("Task"));
            for c in on {
                cols = cols.child(div().flex_none().w(px(150.)).child(channel_label(c)));
            }
            div().debug_selector(|| "line.work.tasks".into()).child(heading(t, "Your tasks", n)).child(cols).into_any_element()
        }
        Item::Task(ix) => {
            let v = arr(st.got.get(&work_key(&p, &l))?, "tasks").get(*ix)?.clone();
            let on = line_of(st, &p, &l).map(used).unwrap_or_else(|| CHANNELS.to_vec());
            work_row(t, *ix, &v, &on, cx).into_any_element()
        }
        Item::Older => div()
            .py(px(8.))
            .px(px(10.))
            .child(kit::btn_small(t, "line-older", "Show older").on_click(cx.listener(|m, _, _, cx| {
                m.lines.work_limit = m.lines.work_limit() + PAGE;
                m.refresh(cx);
            })))
            .into_any_element(),
        Item::OthersHead => {
            let v = st.got.get(&related_key(&p, &l));
            let n = v.map(|v| format!("{}{}", arr(v, "changes").len(), if v["more"] == true { "+" } else { "" }));
            let labels: Vec<String> = DAYS.iter().map(|d| format!("Last {d} days")).collect();
            let labels: Vec<&str> = labels.iter().map(String::as_str).collect();
            let on = DAYS.iter().position(|d| *d == st.days()).unwrap_or(1);
            let mut head = heading(t, "Others' changes in your files", n).debug_selector(|| "line.work.others".into()).child(div().flex_1());
            head = head.child(kit::seg(t, "line-days", &labels, on, |ix, el| {
                el.on_click(cx.listener(move |m, _, _, cx| {
                    m.lines.days = DAYS[ix];
                    m.refresh(cx);
                }))
            }));
            let empty = v.is_some_and(|v| arr(v, "changes").is_empty());
            div().child(head).when(empty, |d| d.child(div().px(px(10.)).py(px(6.)).child(kit::help(t, format!("No one else changed your files in the last {} days.", st.days()))))).into_any_element()
        }
        Item::Change(ix) => {
            let c = arr(st.got.get(&related_key(&p, &l))?, "changes").get(*ix)?.clone();
            change_row(t, *ix, &c, cx).into_any_element()
        }
        Item::Note(k, text) => note_el(t, k, text, cx),
        Item::End => div().h(px(32.)).into_any_element(),
        _ => return None,
    })
}

/// The newest few builds of each channel the line builds on, side by side.
fn columns(m: &MainWindow, t: &Theme, at: &LineAt, cx: &mut Context<MainWindow>) -> Div {
    let (p, l) = (at.project.as_str(), at.line.as_str());
    let Some(line) = line_of(&m.lines, p, l) else { return div() };
    let on = used(line);
    let mut row = div().flex().items_start().gap(px(16.)).pt(px(14.)).debug_selector(|| "line.builds.columns".into());
    for c in CHANNELS {
        let total = i(&line["channels"][c], "releases");
        let mut col = div().flex_1().min_w_0().flex().flex_col().gap(px(2.)).p(px(10.)).rounded(px(12.)).border_1().border_color(t.border).bg(t.card);
        col = col.child(
            div()
                .flex()
                .items_baseline()
                .gap(px(8.))
                .px(px(10.))
                .pb(px(4.))
                .child(div().text_size(px(14.)).font_weight(FontWeight::BOLD).child(channel_label(c)))
                .when(total > 0, |d| d.child(div().text_size(px(12.)).text_color(t.muted).child(total.to_string()))),
        );
        if !on.contains(&c) {
            row = row.child(col.child(div().px(px(10.)).child(muted(t, "Not used"))));
            continue;
        }
        let key = chan_key(p, l, c);
        match m.lines.got.get(&key) {
            Some(v) => {
                let builds = arr(v, "releases");
                if builds.is_empty() {
                    col = col.child(div().px(px(10.)).child(muted(t, "None yet")));
                }
                for (ix, r) in builds.iter().take(FEW).enumerate() {
                    col = col.child(build_line(t, format!("line-col-{c}-{ix}"), r, cx));
                }
                let left = total - builds.len().min(FEW) as i64;
                if left > 0 {
                    let to = at.with(View::Builds(Some(c.to_string())));
                    col = col.child(div().px(px(10.)).pt(px(4.)).child(kit::link(t, SharedString::from(format!("line-col-more-{c}")), format!("Show {left} earlier")).text_size(px(13.)).on_click(cx.listener(move |m, _, _, cx| m.go(Page::Line(to.clone()), cx)))));
                }
            }
            None if m.lines.errs.contains_key(&key) => col = col.child(releases::cant_load(t, &key, "Can't load the builds.".into(), cx)),
            None => col = col.child(div().px(px(10.)).child(kit::help(t, "Loading…"))),
        }
        row = row.child(col);
    }
    row
}

/// One of the owner's tasks on the line: the first build it reached in each channel.
fn work_row(t: &Theme, ix: usize, v: &Value, on: &[&str], cx: &mut Context<MainWindow>) -> Stateful<Div> {
    let mut row = task_line(t, format!("line-task-{ix}"), v, cx);
    for c in on {
        let reached = &v["reached"][*c];
        let cell = div().flex_none().w(px(150.)).min_w_0().truncate();
        row = row.child(if reached.is_null() {
            cell.text_color(t.faint).child("—")
        } else {
            cell.text_color(t.up_fg).child(format!("✓ {}", s(reached, "build")))
        });
    }
    row
}

/// Someone else's commit that touched the owner's files: what, who, when, which files and tasks, and
/// the furthest build that holds it.
fn change_row(t: &Theme, ix: usize, c: &Value, cx: &mut Context<MainWindow>) -> Div {
    let mut files: Vec<String> = arr(c, "files").iter().filter_map(|f| f.as_str()).map(str::to_string).collect();
    let more = i(c, "more_files");
    if more > 0 {
        files.push(format!("+{more} more"));
    }
    let who = [opt_s(c, "author").unwrap_or("").to_string(), opt_s(c, "at").and_then(fmt::parse).map(|t| releases::cut_at(t, fmt::now())).unwrap_or_default(), s(c, "short").to_string()]
        .into_iter()
        .filter(|x| !x.is_empty())
        .collect::<Vec<_>>()
        .join(" · ");
    let stage = match opt_s(c, "build") {
        Some(b) => format!("{} {b}", channel_label(s(c, "stage"))),
        None => "In no build yet".into(),
    };
    let mut tasks = div().flex().flex_wrap().items_center().gap(px(6.));
    for (k, r) in arr(c, "tasks").iter().filter_map(|x| x.as_str()).enumerate() {
        let open = r.to_string();
        tasks = tasks.child(kit::link(t, SharedString::from(format!("line-change-{ix}-{k}")), r.to_string()).text_size(px(12.)).font_family(t.mono_font.clone()).on_click(cx.listener(move |m, _, _, cx| m.open_task(open.clone(), cx))));
    }
    div()
        .flex()
        .items_start()
        .gap(px(12.))
        .px(px(10.))
        .py(px(8.))
        .border_t_1()
        .border_color(t.divider)
        .text_size(px(13.))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(2.))
                .child(div().truncate().font_weight(FontWeight::SEMIBOLD).child(s(c, "title").to_string()))
                .child(muted(t, who))
                .child(div().truncate().font_family(t.mono_font.clone()).text_size(px(11.)).text_color(t.muted).child(files.join("  ")))
                .child(tasks),
        )
        .child(div().flex_none().w(px(190.)).text_size(px(12.)).text_color(if opt_s(c, "build").is_some() { t.text_2 } else { t.muted }).child(stage))
}

// ------------------------------------------------------------------ a build's page

fn build_head(m: &MainWindow, t: &Theme, r: &str, cx: &mut Context<MainWindow>) -> Div {
    let b = m.lines.got.get(&build_key(r));
    let (p, l) = b.map(|b| (s(b, "project").to_string(), opt_s(b, "line").map(str::to_string))).unwrap_or_default();
    let back_el = match &l {
        Some(l) => back(t, "build-back", format!("{p} · {l}"), Page::Line(LineAt::new(p.clone(), l.clone())), cx),
        None if !p.is_empty() => back(t, "build-back", p.clone(), Page::ReleasesOf(p.clone()), cx),
        None => back(t, "build-back", "Releases".into(), Page::Releases, cx),
    };
    let name = b.map(|b| s(b, "name").to_string()).unwrap_or_else(|| r.to_string());
    let sub = b.map(|b| [channel_label(s(b, "channel")).to_string(), when(b)].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ")).unwrap_or_default();
    let (newer, older) = neighbours(&m.lines, r);
    let nav = |id: &str, label: &str, to: Option<(String, String)>, cx: &mut Context<MainWindow>| match to {
        Some((r, name)) => kit::btn_small(t, SharedString::from(id.to_string()), label.to_string()).tooltip(kit::tip(name)).on_click(cx.listener(move |m, _, _, cx| m.go(Page::Build(r.clone()), cx))).into_any_element(),
        None => kit::disabled(kit::btn_small(t, SharedString::from(id.to_string()), label.to_string())).into_any_element(),
    };
    div()
        .flex()
        .flex_col()
        .gap(px(6.))
        .max_w(px(MAX_W))
        .child(back_el)
        .child(
            div()
                .flex()
                .items_center()
                .gap(px(14.))
                .child(div().debug_selector(|| "build.header.title".into()).min_w_0().truncate().text_size(px(22.)).font_weight(FontWeight::BOLD).child(name))
                .child(div().flex_1())
                .when(l.is_some(), |d| d.child(nav("build-older", "Older", older, cx)).child(nav("build-newer", "Newer", newer, cx))),
        )
        .child(div().text_size(px(13.)).text_color(t.muted).child(sub))
}

fn build_page(m: &mut MainWindow, r: &str, window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    let t = cx.global::<Theme>().clone();
    if m.lines.filter.is_none() {
        let input = kit::Input::new(cx, "Filter by title or T-number", false);
        cx.subscribe(&input.field, |m: &mut MainWindow, _, _: &FieldChanged, cx| {
            let q = m.lines.filter.as_ref().map(|i| i.text(cx).trim().to_string()).unwrap_or_default();
            if q != m.lines.q {
                m.lines.q = q;
                cx.notify();
            }
        })
        .detach();
        m.lines.filter = Some(input);
    }
    let head = build_head(m, &t, r, cx);
    let items = build_items(&m.lines, r);
    let sigs = items.iter().map(|it| sig(m, it)).collect();
    sync(&mut m.lines, &build_key(r), items, sigs);
    let body = the_list(m, window, cx);
    page(head, body)
}

/// Where the build came from: its tags or run, commit, and the bits its tasks sit behind; a failed
/// build first says why, with its run.
fn facts(t: &Theme, b: &Value) -> Div {
    let mut col = div().flex().flex_col().gap(px(10.)).pt(px(12.));
    if opt_s(b, "failed_at").is_some() {
        let why = opt_s(b, "failed_reason").filter(|x| !x.is_empty()).unwrap_or("This build failed.").to_string();
        let run = opt_s(b, "run_url").filter(|u| !u.is_empty()).map(str::to_string);
        col = col.child(
            div()
                .debug_selector(|| "build.failed".into())
                .flex()
                .flex_wrap()
                .items_center()
                .gap(px(12.))
                .p(px(12.))
                .rounded(px(10.))
                .bg(t.down_soft)
                .text_size(px(13.))
                .child(div().flex_1().min_w_0().text_color(t.down).child(why))
                .when_some(run, |d, u| d.child(kit::btn_small(t, "build-run", "Open run").on_click(move |_, _, cx| cx.open_url(&u)))),
        );
    }
    let mut rows: Vec<(&str, AnyElement)> = vec![];
    let tags: Vec<String> = arr(b, "tags").iter().map(|x| s(x, "tag").to_string()).collect();
    if !tags.is_empty() {
        rows.push(("Tags", div().font_family(t.mono_font.clone()).text_size(px(12.)).child(tags.join("  ")).into_any_element()));
    }
    let sha = opt_s(b, "sha").map(str::to_string).or_else(|| arr(b, "tags").iter().find_map(|x| opt_s(x, "sha").map(str::to_string)));
    if let Some(sha) = sha {
        rows.push(("Commit", div().font_family(t.mono_font.clone()).text_size(px(12.)).child(sha.chars().take(8).collect::<String>()).into_any_element()));
    }
    if let Some(u) = opt_s(b, "run_url").filter(|u| !u.is_empty() && opt_s(b, "failed_at").is_none()) {
        let url = u.to_string();
        let label = url.rsplit('/').next().map(|n| format!("Run {n}")).unwrap_or_else(|| "Open run".into());
        rows.push(("CI run", kit::link(t, "build-ci-run", label).text_size(px(13.)).on_click(move |_, _, cx| cx.open_url(&url)).into_any_element()));
    }
    let bits: Vec<String> = arr(b, "bits_on").iter().filter_map(|x| x.as_str()).map(str::to_string).collect();
    if !bits.is_empty() {
        rows.push(("Behind bits", div().child(bits.join(", ")).into_any_element()));
    }
    if !rows.is_empty() {
        let mut grid = div().flex().flex_col().gap(px(4.)).p(px(12.)).rounded(px(10.)).border_1().border_color(t.border).bg(t.card).text_size(px(13.));
        for (k, v) in rows {
            grid = grid.child(div().flex().items_baseline().gap(px(12.)).child(div().flex_none().w(px(96.)).text_size(px(12.)).text_color(t.muted).child(k)).child(div().flex_1().min_w_0().child(v)));
        }
        col = col.child(grid);
    }
    col
}

fn build_item(m: &mut MainWindow, t: &Theme, r: &str, it: &Item, window: &mut Window, cx: &mut Context<MainWindow>) -> Option<AnyElement> {
    let b = m.lines.got.get(&build_key(r))?.clone();
    let groups = |held: bool| if held { arr(&b, "held").iter().map(|g| (g.clone(), arr(g, "tasks").to_vec())).collect::<Vec<_>>() } else { filtered(arr(&b, "groups"), &m.lines.q) };
    Some(match it {
        Item::Facts => facts(t, &b).into_any_element(),
        Item::TasksHead => {
            let n: usize = arr(&b, "groups").iter().map(|g| arr(g, "tasks").len()).sum();
            let input = m.lines.filter.as_ref()?.render(t, "build-filter", window, cx).w(px(260.));
            heading(t, "Your tasks", Some(n.to_string())).debug_selector(|| "build.tasks".into()).child(div().flex_1()).child(input).into_any_element()
        }
        Item::HeldHead => heading(t, "Was in it", Some(arr(&b, "held").iter().map(|g| arr(g, "tasks").len()).sum::<usize>().to_string())).into_any_element(),
        Item::Goal(held, gi) => {
            let (g, _) = groups(*held).get(*gi)?.clone();
            let r = s(&g, "goal").to_string();
            let open = r.clone();
            releases::target(t, SharedString::from(format!("build-goal-{held}-{gi}")))
                .flex()
                .items_center()
                .gap(px(8.))
                .h(px(30.))
                .px(px(10.))
                .mt(px(6.))
                .rounded(px(6.))
                .text_size(px(12.))
                .font_weight(FontWeight::BOLD)
                .child(div().flex_none().font_family(t.mono_font.clone()).text_color(t.goal).child(r))
                .child(div().flex_1().min_w_0().truncate().text_color(t.text_2).child(s(&g, "name").to_string()))
                .on_click(cx.listener(move |m, _, _, cx| goal::open(m, &open, false, cx)))
                .into_any_element()
        }
        Item::Row(held, gi, ti) => {
            let (g, tasks) = groups(*held).get(*gi)?.clone();
            let v = tasks.get(*ti)?.clone();
            let mut row = task_line(t, format!("build-task-{held}-{gi}-{ti}"), &v, cx);
            if opt_s(&g, "goal").is_some() {
                row = row.pl(px(34.));
            }
            if v["how"] == "key" {
                row = row.child(muted(t, "by ticket key"));
            }
            if let Some(st) = opt_s(&v, "stage").filter(|x| *x != "merged") {
                row = row.child(div().flex_none().w(px(110.)).text_size(px(12.)).text_color(t.text_2).child(format!("Furthest: {}", channel_label(st).to_lowercase())));
            }
            if *held {
                let now = match &v["release"] {
                    Value::Null => "Back in no build".to_string(),
                    x => format!("Went out in {}", s(x, "name")),
                };
                row = row.child(muted(t, now));
            }
            row.into_any_element()
        }
        Item::Note(k, text) => note_el(t, k, text, cx),
        Item::End => div().h(px(32.)).into_any_element(),
        _ => return None,
    })
}

// ------------------------------------------------------------------ pages

pub fn render(m: &mut MainWindow, window: &mut Window, cx: &mut Context<MainWindow>) -> AnyElement {
    match m.page.clone() {
        Page::Line(at) => line_page(m, &at, window, cx),
        Page::Build(r) => build_page(m, &r, window, cx),
        _ => div().into_any_element(),
    }
}

/// A page's name in the title and history: "webapp · mobile", or the build's name.
pub fn page_name(m: &MainWindow, page: &Page) -> Option<String> {
    match page {
        Page::Line(at) => Some(format!("{} · {}", at.project, at.line)),
        Page::Build(r) => Some(m.lines.got.get(&build_key(r)).map(|b| s(b, "name").to_string()).unwrap_or_else(|| r.clone())),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    // Beats the glob's `gpui_kit::test`.
    use ::core::prelude::v1::test;
    use serde_json::json;

    #[test]
    fn a_line_uses_official_and_the_channels_it_builds_on() {
        let mobile = json!({"nightly": "nightly.yml", "early_access": null, "channels": {"early_access": {"releases": 2}, "nightly": {"releases": 0}, "official": {"releases": 0}}});
        assert_eq!(used(&mobile), vec!["nightly", "early_access", "official"]);
        assert_eq!(channels_text(&mobile), "3 channels");
        let desktop = json!({"channels": {"official": {"releases": 4}}});
        assert_eq!(used(&desktop), vec!["official"]);
        assert_eq!(channels_text(&desktop), "Official only");
    }

    #[test]
    fn a_backfill_says_how_many_tags_are_left() {
        assert_eq!(backfill_text(&json!({"waiting_tags": 375})).as_deref(), Some("375 tags still to read"));
        assert_eq!(backfill_text(&json!({"waiting_tags": 1})).as_deref(), Some("1 tag still to read"));
        assert_eq!(backfill_text(&json!({"waiting_tags": 0})), None);
    }

    #[test]
    fn the_filter_keeps_matching_tasks_and_their_goals() {
        let groups = vec![
            json!({"goal": "G1", "name": "Payments", "tasks": [{"ref": "T1", "title": "Round paywall prices"}, {"ref": "T2", "title": "Retry sync"}]}),
            json!({"goal": null, "name": null, "tasks": [{"ref": "T3", "title": "Banner copy"}]}),
        ];
        assert_eq!(filtered(&groups, "").len(), 2);
        let f = filtered(&groups, "retry");
        assert_eq!(f.len(), 1);
        assert_eq!(f[0].1.len(), 1);
        assert_eq!(filtered(&groups, "t3")[0].1[0]["ref"], "T3");
        assert_eq!(filtered(&groups, "payments")[0].1.len(), 2, "a goal's name keeps its tasks");
        assert!(filtered(&groups, "nothing").is_empty());
    }

    #[test]
    fn a_channel_list_heads_each_month() {
        let builds = vec![json!({"made_at": "2026-12-02T10:00:00Z"}), json!({"made_at": "2026-12-01T10:00:00Z"}), json!({"made_at": "2026-11-20T10:00:00Z"})];
        let items = by_month(&builds);
        assert_eq!(items.len(), 5);
        assert!(matches!(&items[0], Item::Month(m) if m.starts_with("December")));
        assert_eq!(items[2], Item::Build(1));
        assert!(matches!(&items[3], Item::Month(m) if m.starts_with("November")));
    }

    /// The window on webapp's seeded lines (mobile on three channels, desktop official only).
    fn on_lines(cx: &mut gpui_kit::TestAppContext) -> (gpui_kit::WindowHandle<MainWindow>, std::sync::Arc<crate::parity::Recording>) {
        let (w, rec) = crate::parity::window(cx);
        crate::backend::seed_lines(rec.board().app());
        w.update(cx, |m: &mut MainWindow, _, cx| m.refresh(cx)).unwrap();
        crate::parity::settle(cx);
        (w, rec)
    }

    fn go(w: gpui_kit::WindowHandle<MainWindow>, page: Page, cx: &mut gpui_kit::TestAppContext) {
        w.update(cx, |m: &mut MainWindow, _, cx| m.go(page, cx)).unwrap();
        crate::parity::settle(cx);
    }

    /// Draws the window and says whether `selector` was drawn.
    fn drawn(w: gpui_kit::WindowHandle<MainWindow>, selector: &'static str, cx: &mut gpui_kit::TestAppContext) -> bool {
        let cx = &mut gpui_kit::VisualTestContext::from_window(w.into(), cx);
        cx.update(|window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
        });
        cx.debug_bounds(selector).is_some()
    }

    fn titles(v: &Value, list: &str) -> Vec<String> {
        arr(v, list).iter().map(|t| s(t, "title").to_string()).collect()
    }

    #[gpui_kit::test]
    fn the_overview_is_a_table_of_lines_once_a_project_has_any(cx: &mut gpui_kit::TestAppContext) {
        let (w, rec) = on_lines(cx);
        go(w, Page::Releases, cx);
        assert!(drawn(w, "releases-lines", cx), "the table, not the cards");
        assert!(drawn(w, "releases-lines-row-webapp-mobile", cx));
        assert!(drawn(w, "releases-lines-row-webapp-desktop", cx));
        w.update(cx, |m: &mut MainWindow, _, _| {
            let projects = releases::projects_on(m.state());
            assert_eq!(summary(m, &projects).as_deref(), Some("2 lines in 1 project"));
            let lines = lines_of(&m.lines, "webapp");
            assert_eq!(channels_text(&lines[1]), "Official only");
            assert_eq!(lines[0]["channels"]["nightly"]["latest"]["name"], "20261203.1");
            let waiting = titles(&m.lines.got[&merged_key("webapp", "mobile")], "tasks");
            assert!(waiting.contains(&"Cart badge count".to_string()), "{waiting:?}");
            assert!(!waiting.contains(&"Sync conflict toast".to_string()), "a nightly holds it");
        })
        .unwrap();
        assert!(rec.posts().is_empty(), "read-only");
    }

    #[gpui_kit::test]
    fn a_line_shows_its_channels_then_one_channel_then_your_work(cx: &mut gpui_kit::TestAppContext) {
        let (w, rec) = on_lines(cx);
        let at = LineAt::new("webapp", "mobile");
        go(w, Page::Line(at.clone()), cx);
        assert!(drawn(w, "line.builds.columns", cx));
        assert!(drawn(w, "line.merged", cx));
        w.update(cx, |m: &mut MainWindow, _, _| {
            assert_eq!(m.page_name(), "webapp · mobile");
            let ea = &m.lines.got[&chan_key("webapp", "mobile", "early_access")];
            assert_eq!(arr(ea, "releases").len(), 4, "every early access build fits its column");
            assert_eq!(arr(ea, "releases")[0]["name"], "1.88 build 3", "newest first");
        })
        .unwrap();

        go(w, Page::Line(at.with(View::Builds(Some("nightly".into())))), cx);
        w.update(cx, |m: &mut MainWindow, _, _| {
            let n = &m.lines.got[&chan_key("webapp", "mobile", "nightly")];
            let names: Vec<&str> = arr(n, "releases").iter().map(|r| s(r, "name")).collect();
            assert_eq!(names, ["20261203.1", "20261202.1", "20261201.1"]);
            let items = &m.lines.list.as_ref().unwrap().items;
            assert!(items.iter().any(|it| matches!(it, Item::Month(_))) && items.iter().filter(|it| matches!(it, Item::Build(_))).count() == 3);
        })
        .unwrap();

        go(w, Page::Line(at.with(View::Work)), cx);
        assert!(drawn(w, "line.work.tasks", cx));
        assert!(drawn(w, "line.work.others", cx));
        w.update(cx, |m: &mut MainWindow, _, _| {
            let work = &m.lines.got[&work_key("webapp", "mobile")];
            let retry = arr(work, "tasks").iter().find(|t| s(t, "title") == "Retry the sync queue after a reconnect").expect("the line's task");
            assert_eq!(retry["stage"], "official");
            assert_eq!(retry["reached"]["nightly"]["build"], "20261201.1");
            assert_eq!(retry["reached"]["early_access"]["build"], "1.87 build 4");
            // Others' changes come from the project's git history; the fake has none, and says so.
            let related = related_key("webapp", "mobile");
            assert!(m.lines.got.contains_key(&related) || m.lines.errs.contains_key(&related));
        })
        .unwrap();
        assert!(rec.posts().is_empty(), "read-only");
    }

    #[gpui_kit::test]
    fn a_build_page_shows_its_tasks_its_neighbours_and_why_it_failed(cx: &mut gpui_kit::TestAppContext) {
        let (w, _rec) = on_lines(cx);
        go(w, Page::Releases, cx);
        let newest = w.update(cx, |m: &mut MainWindow, _, _| s(&lines_of(&m.lines, "webapp")[0]["channels"]["nightly"]["latest"], "ref").to_string()).unwrap();
        go(w, Page::Build(newest.clone()), cx);
        let older = w
            .update(cx, |m: &mut MainWindow, _, _| {
                assert_eq!(m.page_name(), "20261203.1");
                let (newer, older) = neighbours(&m.lines, &newest);
                assert_eq!(newer, None, "the newest nightly");
                let older = older.expect("an older nightly");
                assert_eq!(older.1, "20261202.1");
                older.0
            })
            .unwrap();
        assert!(drawn(w, "build.tasks", cx));
        assert!(!drawn(w, "build.failed", cx));

        go(w, Page::Build(older.clone()), cx);
        assert!(drawn(w, "build.failed", cx), "a failed build says why");
        w.update(cx, |m: &mut MainWindow, _, _| {
            let b = &m.lines.got[&build_key(&older)];
            assert_eq!(b["failed_reason"], "The build step failed: a signing profile expired.");
            assert_eq!(neighbours(&m.lines, &older).0.map(|n| n.1).as_deref(), Some("20261203.1"));
        })
        .unwrap();

        // The first nightly's two tasks, filtered down to one.
        let first = w.update(cx, |m: &mut MainWindow, _, _| neighbours(&m.lines, &older).1.unwrap().0).unwrap();
        go(w, Page::Build(first.clone()), cx);
        w.update(cx, |m: &mut MainWindow, _, _| {
            let gs = arr(&m.lines.got[&build_key(&first)], "groups");
            assert_eq!(filtered(gs, "").iter().map(|(_, t)| t.len()).sum::<usize>(), 2);
            m.lines.q = "banner".into();
            let items = build_items(&m.lines, &first);
            assert_eq!(items.iter().filter(|it| matches!(it, Item::Row(false, ..))).count(), 1);
        })
        .unwrap();
    }

    #[test]
    fn a_build_counts_the_tasks_it_first_brought() {
        assert!(build_meta(&json!({"made_at": "2026-12-02T10:00:00Z", "tasks": 3})).ends_with(" · 3 of yours"));
        assert!(!build_meta(&json!({"made_at": "2026-12-02T10:00:00Z", "tasks": 0})).contains("of yours"));
    }
}

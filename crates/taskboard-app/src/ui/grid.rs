//! The Days page's snap grid: where each card sits and how big it is, in columns and rows.
//!
//! 12 columns, or 6 when the cards area is under [`NARROW_BELOW`] wide; a row is [`ROW`] tall
//! with a [`GAP`] between. A card is `{id, x, y, w, h, set}` in grid units: `set` once the owner
//! sized it (the corner, ⇧ arrows), never changed by packing; an auto card's size comes from the
//! page. After any change the page packs again ([`pack`]): cards fall up and slide left, a hole
//! pulls up the next card that fits it, and auto cards widen and stretch into the room left.
//!
//! Every limit is per card type (`Kind`), with some built-ins narrower or wider than their type.
use serde_json::{Value, json};
use std::collections::HashSet;

pub const WIDE: i32 = 12;
pub const NARROW: i32 = 6;
/// Under this many pixels of cards area, the grid has [`NARROW`] columns.
pub const NARROW_BELOW: f32 = 840.;
pub const ROW: f32 = 40.;
pub const GAP: f32 = 16.;
/// The cards area is never wider than this.
pub const MAX_W: f32 = 1600.;

/// What a card shows, which sets its smallest and largest size and its presets.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Number,
    Line,
    Bars,
    List,
    Week,
    Timeline,
}

impl Kind {
    /// A widget's kind from its `show`: `count`, `line`, `line:30d`, `bars:14d`, `list`.
    pub fn of_show(show: &str) -> Kind {
        match show.split(':').next().unwrap_or_default() {
            "line" => Kind::Line,
            "bars" => Kind::Bars,
            "list" => Kind::List,
            _ => Kind::Number,
        }
    }

    /// (min, max) as (columns, rows) at 12 columns.
    fn limits(self) -> ((i32, i32), (i32, i32)) {
        match self {
            Kind::Number => ((3, 2), (8, 8)),
            Kind::Line => ((3, 3), (12, 8)),
            Kind::Bars => ((3, 3), (12, 10)),
            Kind::List => ((3, 3), (12, 12)),
            Kind::Week => ((4, 4), (12, 6)),
            Kind::Timeline => ((6, 5), (12, 14)),
        }
    }

    /// Small, Medium, Large and Wide at 12 columns.
    pub fn presets(self) -> [(&'static str, (i32, i32)); 4] {
        let p = match self {
            Kind::Number => [(3, 2), (4, 3), (6, 6), (8, 4)],
            Kind::Line => [(3, 3), (4, 4), (6, 6), (8, 4)],
            Kind::Bars => [(3, 3), (4, 5), (6, 7), (8, 4)],
            Kind::List => [(3, 3), (4, 5), (6, 8), (8, 5)],
            Kind::Week => [(4, 4), (6, 5), (8, 6), (12, 4)],
            Kind::Timeline => [(6, 5), (8, 7), (12, 9), (12, 6)],
        };
        [("Small", p[0]), ("Medium", p[1]), ("Large", p[2]), ("Wide", p[3])]
    }

    /// A new widget's size: the type's own default.
    fn natural(self) -> (i32, i32) {
        match self {
            Kind::Number => (3, 2),
            Kind::Line | Kind::Bars => (4, 4),
            Kind::List => (4, 5),
            Kind::Week => (8, 5),
            Kind::Timeline => (8, 7),
        }
    }
}

/// A card's smallest, largest and natural (auto) size at 12 columns.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spec {
    pub kind: Kind,
    pub min: (i32, i32),
    pub max: (i32, i32),
    pub natural: (i32, i32),
}

impl Spec {
    pub fn of_kind(kind: Kind) -> Spec {
        let (min, max) = kind.limits();
        Spec { kind, min, max, natural: kind.natural() }
    }

    pub fn min_w(&self, cols: i32) -> i32 {
        if cols == WIDE { self.min.0 } else { half(self.min.0).min(self.max_w(cols)) }
    }

    pub fn max_w(&self, cols: i32) -> i32 {
        if cols == WIDE { self.max.0 } else { half(self.max.0).min(cols) }
    }

    pub fn clamp_w(&self, w: i32, cols: i32) -> i32 {
        w.min(self.max_w(cols)).min(cols).max(self.min_w(cols))
    }

    pub fn clamp_h(&self, h: i32) -> i32 {
        h.clamp(self.min.1, self.max.1)
    }

    /// The auto size at `cols`: at 6 columns an auto card is half the page or the whole of it, so
    /// pairs line up.
    pub fn natural_at(&self, cols: i32) -> (i32, i32) {
        let (w, h) = self.natural;
        if cols == WIDE { (w, h) } else { (self.clamp_w(if w >= 7 { 6 } else { 3 }, cols), h) }
    }
}

/// A 12-column width at 6 columns: halved and rounded up, never under 3.
fn half(w: i32) -> i32 {
    ((w + 1) / 2).max(3)
}

/// The built-in cards, in the order the default layout has them: (id, kind, min, max, x, y, w, h).
const BUILT_IN: [(&str, Kind, (i32, i32), (i32, i32), (i32, i32, i32, i32)); 11] = [
    ("week", Kind::Week, (4, 4), (12, 6), (0, 0, 8, 5)),
    ("timeline", Kind::Timeline, (6, 5), (12, 14), (0, 5, 8, 7)),
    ("tasks", Kind::Bars, (4, 3), (12, 10), (0, 12, 8, 5)),
    ("finished", Kind::List, (4, 3), (12, 12), (0, 17, 8, 6)),
    ("waits", Kind::List, (3, 3), (8, 10), (8, 0, 4, 4)),
    ("notes", Kind::List, (3, 3), (8, 10), (8, 4, 4, 4)),
    ("split", Kind::Bars, (3, 3), (8, 8), (8, 8, 4, 4)),
    ("saved", Kind::Number, (3, 2), (6, 6), (8, 12, 4, 2)),
    ("done", Kind::Number, (3, 2), (6, 6), (8, 14, 4, 2)),
    ("planning", Kind::Line, (3, 3), (8, 6), (8, 16, 4, 4)),
    ("accuracy", Kind::Line, (3, 3), (8, 6), (8, 20, 4, 3)),
];

pub fn built_in_ids() -> impl Iterator<Item = &'static str> {
    BUILT_IN.iter().map(|b| b.0)
}

pub fn is_built_in(id: &str) -> bool {
    BUILT_IN.iter().any(|b| b.0 == id)
}

/// A built-in card's spec; none for a widget.
pub fn built_in_spec(id: &str) -> Option<Spec> {
    BUILT_IN.iter().find(|b| b.0 == id).map(|&(_, kind, min, max, (_, _, w, h))| Spec { kind, min, max, natural: (w, h) })
}

/// One card's place, in grid units.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Card {
    pub id: String,
    pub x: i32,
    pub y: i32,
    pub w: i32,
    pub h: i32,
    /// The owner chose this size: packing never changes it.
    pub set: bool,
}

impl Card {
    pub fn new(id: impl Into<String>, x: i32, y: i32, w: i32, h: i32) -> Card {
        Card { id: id.into(), x, y, w, h, set: false }
    }

    fn hits(&self, x: i32, y: i32, w: i32, h: i32) -> bool {
        self.x < x + w && x < self.x + self.w && self.y < y + h && y < self.y + self.h
    }

    fn holds(&self, x: i32, y: i32) -> bool {
        self.x <= x && x < self.x + self.w && self.y <= y && y < self.y + self.h
    }

    pub fn json(&self) -> Value {
        json!({"id": self.id, "x": self.x, "y": self.y, "w": self.w, "h": self.h, "set": self.set})
    }

    pub fn of_json(v: &Value) -> Option<Card> {
        let n = |k: &str| v[k].as_i64().map(|n| n as i32);
        let c = Card { id: v["id"].as_str()?.to_string(), x: n("x")?, y: n("y")?, w: n("w")?, h: n("h")?, set: v["set"].as_bool().unwrap_or(false) };
        (c.x >= 0 && c.y >= 0 && c.w > 0 && c.h > 0).then_some(c)
    }
}

/// The cards' specs: built-ins by their own, widgets by their kind.
pub trait Specs {
    fn spec(&self, id: &str) -> Spec;
}

impl<F: Fn(&str) -> Spec> Specs for F {
    fn spec(&self, id: &str) -> Spec {
        self(id)
    }
}

/// A layout's cards top to bottom, then left to right.
pub fn reading(lay: &[Card]) -> Vec<Card> {
    let mut v = lay.to_vec();
    v.sort_by_key(|c| (c.y, c.x));
    v
}

pub fn bottom(lay: &[Card]) -> i32 {
    lay.iter().map(|c| c.y + c.h).max().unwrap_or(0)
}

pub fn find<'a>(lay: &'a [Card], id: &str) -> Option<&'a Card> {
    lay.iter().find(|c| c.id == id)
}

/// The same cards in the same places, whatever their order.
pub fn same(a: &[Card], b: &[Card]) -> bool {
    let key = |l: &[Card]| {
        let mut v = l.to_vec();
        v.sort_by(|p, q| p.id.cmp(&q.id));
        v
    };
    key(a) == key(b)
}

fn free_at(placed: &[Card], skip: Option<usize>, x: i32, y: i32, w: i32, h: i32) -> bool {
    !placed.iter().enumerate().any(|(i, p)| Some(i) != skip && p.hits(x, y, w, h))
}

fn free_cell(lay: &[Card], x: i32, y: i32) -> bool {
    !lay.iter().any(|c| c.holds(x, y))
}

/// Gravity: in reading order (pinned cards first on their row), each card that isn't pinned
/// slides left as far as it can, then every card rises as far as it fits. The card `ahead` (just
/// moved there) goes before the cards already on its row.
fn gravity(lay: Vec<Card>, pin: &HashSet<String>, ahead: Option<&str>) -> Vec<Card> {
    let mut order = lay;
    order.sort_by_key(|c| (c.y * 2 - i32::from(ahead == Some(c.id.as_str())), !pin.contains(&c.id), c.x));
    let mut placed: Vec<Card> = Vec::with_capacity(order.len());
    let top = |placed: &[Card], c: &Card| {
        let mut y = 0;
        while !free_at(placed, None, c.x, y, c.w, c.h) {
            y += 1;
        }
        y
    };
    for mut n in order {
        if !pin.contains(&n.id) {
            while n.x > 0 && free_at(&placed, None, n.x - 1, top(&placed, &n), n.w, n.h) {
                n.x -= 1;
            }
        }
        n.y = top(&placed, &n);
        placed.push(n);
    }
    placed
}

/// The first empty cell above the page's end, top to bottom, then left to right.
fn first_hole(lay: &[Card], cols: i32, skip: &HashSet<(i32, i32)>) -> Option<(i32, i32)> {
    let b = bottom(lay);
    (0..b).flat_map(|y| (0..cols).map(move |x| (x, y))).find(|&(x, y)| free_cell(lay, x, y) && !skip.contains(&(x, y)))
}

/// Packs `lay` at `cols` columns, the cards in `pins` keeping their column: auto cards back to
/// their natural size, gravity, holes pulled up, then auto cards fill the room beside and under them.
pub fn pack(lay: &[Card], cols: i32, pins: &[&str], specs: &impl Specs) -> Vec<Card> {
    pack_ahead(lay, cols, pins, None, specs)
}

fn pack_ahead(lay: &[Card], cols: i32, pins: &[&str], ahead: Option<&str>, specs: &impl Specs) -> Vec<Card> {
    let pin: HashSet<String> = pins.iter().map(|s| s.to_string()).collect();
    let start: Vec<Card> = lay
        .iter()
        .map(|c| {
            let mut n = c.clone();
            let s = specs.spec(&n.id);
            if !n.set {
                (n.w, n.h) = s.natural_at(cols);
            }
            n.w = n.w.min(cols);
            n.x = n.x.clamp(0, cols - n.w);
            n
        })
        .collect();
    let mut out = gravity(start, &pin, ahead);
    // A hole: pull up the next card in reading order that fits it, then let the page fall again.
    let mut skip = HashSet::new();
    let guard = (cols * (bottom(&out) + 1)) as usize + lay.len() * 8;
    for _ in 0..guard {
        let Some((hx, hy)) = first_hole(&out, cols, &skip) else { break };
        let mut run = 0;
        while hx + run < cols && free_cell(&out, hx + run, hy) {
            run += 1;
        }
        let order = reading(&out);
        let pick = order.iter().find(|c| {
            let i = out.iter().position(|o| o.id == c.id).unwrap();
            !pin.contains(&c.id) && c.y > hy && c.w <= run && free_at(&out, Some(i), hx, hy, c.w, c.h)
        });
        let Some(pick) = pick.map(|c| c.id.clone()) else {
            skip.insert((hx, hy));
            continue;
        };
        if let Some(c) = out.iter_mut().find(|c| c.id == pick) {
            c.x = hx;
            c.y = hy;
        }
        let mut p = pin.clone();
        p.insert(pick.clone());
        out = gravity(out, &p, Some(&pick));
    }
    fill(out, cols, specs)
}

/// Auto cards widen into the empty columns beside them, then stretch into the empty rows under
/// them, up to their largest size.
fn fill(mut lay: Vec<Card>, cols: i32, specs: &impl Specs) -> Vec<Card> {
    let b = bottom(&lay);
    let mut order: Vec<usize> = (0..lay.len()).filter(|&i| !lay[i].set).collect();
    order.sort_by_key(|&i| (lay[i].y, lay[i].x));
    for &i in &order {
        let mx = specs.spec(&lay[i].id).max_w(cols);
        let col_free = |lay: &[Card], x: i32| x >= 0 && x < cols && free_at(lay, Some(i), x, lay[i].y, 1, lay[i].h);
        while lay[i].w < mx && col_free(&lay, lay[i].x + lay[i].w) {
            lay[i].w += 1;
        }
        while lay[i].w < mx && col_free(&lay, lay[i].x - 1) {
            lay[i].x -= 1;
            lay[i].w += 1;
        }
    }
    order.sort_by_key(|&i| std::cmp::Reverse(lay[i].y));
    for &i in &order {
        let mh = specs.spec(&lay[i].id).max.1;
        while lay[i].h < mh && lay[i].y + lay[i].h < b && free_at(&lay, Some(i), lay[i].x, lay[i].y + lay[i].h, lay[i].w, 1) {
            lay[i].h += 1;
        }
    }
    lay
}

/// A gap beside a new card narrower than the smallest card (3 columns) would stay empty, so it
/// widens into it.
fn side_gaps(lay: &mut [Card], i: usize, cols: i32, specs: &impl Specs) {
    let mx = specs.spec(&lay[i].id).max_w(cols);
    let run = |lay: &[Card], from: i32, step: i32| {
        let mut n = 0;
        let mut x = from;
        while x >= 0 && x < cols && free_at(lay, Some(i), x, lay[i].y, 1, lay[i].h) {
            n += 1;
            x += step;
        }
        n
    };
    let left = run(lay, lay[i].x - 1, -1);
    let right = run(lay, lay[i].x + lay[i].w, 1);
    if left > 0 && left < 3 && lay[i].w + left <= mx {
        lay[i].x -= left;
        lay[i].w += left;
    }
    if right > 0 && right < 3 && lay[i].w + right <= mx {
        lay[i].w += right;
    }
}

/// A new card at its natural size in the highest free spot, leftmost first.
pub fn land(lay: &mut Vec<Card>, id: &str, cols: i32, specs: &impl Specs) {
    let (w, h) = specs.spec(id).natural_at(cols);
    let w = w.min(cols);
    let mut best: Option<(i32, i32)> = None;
    for x in 0..=(cols - w) {
        let mut y = 0;
        while !free_at(lay, None, x, y, w, h) {
            y += 1;
        }
        if best.is_none_or(|b| y < b.1) {
            best = Some((x, y));
        }
    }
    let (x, y) = best.unwrap_or((0, bottom(lay)));
    lay.push(Card::new(id, x, y, w, h));
    let i = lay.len() - 1;
    side_gaps(lay, i, cols, specs);
}

/// The default wide layout: the built-ins in today's two columns (main 8 wide, side 4 wide),
/// then each of `widgets` (layout ids) where the page is highest.
pub fn default_layout(widgets: &[String], specs: &impl Specs) -> Vec<Card> {
    let mut lay: Vec<Card> = BUILT_IN.iter().map(|&(id, _, _, _, (x, y, w, h))| Card::new(id, x, y, w, h)).collect();
    for id in widgets {
        land(&mut lay, id, WIDE, specs);
    }
    fill(lay, WIDE, specs)
}

/// The 6-column layout from the wide one: reading order kept, set sizes halved (never under the
/// card's smallest), auto cards at their 6-column size.
pub fn narrow(wide: &[Card], specs: &impl Specs) -> Vec<Card> {
    let cards: Vec<Card> = reading(wide)
        .into_iter()
        .map(|c| {
            let s = specs.spec(&c.id);
            let w = if c.set { s.clamp_w((c.w + 1) / 2, NARROW) } else { s.natural_at(NARROW).0 };
            Card { w, x: ((c.x + 1) / 2).min(NARROW - w), ..c }
        })
        .collect();
    pack(&cards, NARROW, &[], specs)
}

/// The owner's old two-column layout: main cards 8 wide and side cards 4 wide, stacked in their
/// order, then packed. A card sized off its natural width keeps that width as its own.
pub fn of_columns(main: &[String], rail: &[String], specs: &impl Specs) -> Vec<Card> {
    let mut lay = Vec::new();
    for (ids, x, w) in [(main, 0, 8), (rail, 8, 4)] {
        let mut y = 0;
        for id in ids {
            let s = specs.spec(id);
            let w = s.clamp_w(w, WIDE);
            let h = s.natural.1;
            lay.push(Card { id: id.clone(), x: x.min(WIDE - w), y, w, h, set: w != s.natural.0 });
            y += h;
        }
    }
    pack(&lay, WIDE, &[], specs)
}

/// Moves `id` to (`x`, `y`), keeping its column; `also` keep theirs too.
pub fn move_to(lay: &[Card], id: &str, x: i32, y: i32, cols: i32, also: &[&str], specs: &impl Specs) -> Vec<Card> {
    let moved: Vec<Card> = lay.iter().map(|c| if c.id == id { Card { x, y, ..c.clone() } } else { c.clone() }).collect();
    let mut pins = vec![id];
    pins.extend_from_slice(also);
    pack_ahead(&moved, cols, &pins, Some(id), specs)
}

/// Sets `id`'s size: from now on packing keeps it.
pub fn size_to(lay: &[Card], id: &str, w: i32, h: i32, cols: i32, specs: &impl Specs) -> Vec<Card> {
    let sized: Vec<Card> = lay.iter().map(|c| if c.id == id { Card { w, h, set: true, x: c.x.min(cols - w), ..c.clone() } } else { c.clone() }).collect();
    pack(&sized, cols, &[id], specs)
}

/// `id` back to an auto size.
pub fn auto_size(lay: &[Card], id: &str, cols: i32, specs: &impl Specs) -> Vec<Card> {
    let auto: Vec<Card> = lay.iter().map(|c| if c.id == id { Card { set: false, ..c.clone() } } else { c.clone() }).collect();
    pack(&auto, cols, &[id], specs)
}

/// A limit a resize ran into.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Limit {
    Wide,
    Narrow,
    Tall,
    Short,
    /// The card reached the page's right edge (not a limit of the card's own).
    Edge,
}

impl Limit {
    /// The status: "can't get wider than 8 columns".
    pub fn words(self, s: &Spec, cols: i32) -> String {
        match self {
            Limit::Wide => format!("can't get wider than {} columns", s.max_w(cols)),
            Limit::Narrow => format!("can't get narrower than {} columns", s.min_w(cols)),
            Limit::Tall => format!("can't get taller than {} rows", s.max.1),
            Limit::Short => format!("can't get shorter than {} rows", s.min.1),
            Limit::Edge => "reaches the right edge".into(),
        }
    }

    /// The card's own limit, shown in red; the page's edge isn't.
    pub fn own(self) -> bool {
        self != Limit::Edge
    }
}

/// Resizes `id` from its size in `base` by (`dw`, `dh`), within its limits and the page.
pub fn resize_by(base: &[Card], id: &str, dw: i32, dh: i32, cols: i32, specs: &impl Specs) -> (Vec<Card>, Option<Limit>) {
    let Some(p) = find(base, id) else { return (base.to_vec(), None) };
    let s = specs.spec(id);
    let (mut w, mut h, mut why) = (p.w + dw, p.h + dh, None);
    let room = cols - p.x;
    let cap = s.max_w(cols).min(room);
    if w > cap {
        why = Some(if s.max_w(cols) <= room { Limit::Wide } else { Limit::Edge });
        w = cap;
    }
    if w < s.min_w(cols) {
        w = s.min_w(cols);
        why = Some(Limit::Narrow);
    }
    if h > s.max.1 {
        h = s.max.1;
        why = Some(Limit::Tall);
    }
    if h < s.min.1 {
        h = s.min.1;
        why = Some(Limit::Short);
    }
    (size_to(base, id, w, h, cols, specs), why)
}

/// Why a keyboard move went nowhere.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stuck {
    LeftEdge,
    RightEdge,
    NoRoomLeft,
    NoRoomRight,
    Top,
    Bottom,
}

impl Stuck {
    pub fn words(self) -> &'static str {
        match self {
            Stuck::LeftEdge => "at the left edge",
            Stuck::RightEdge => "at the right edge",
            Stuck::NoRoomLeft => "no room to the left",
            Stuck::NoRoomRight => "no room to the right",
            Stuck::Top => "already at the top",
            Stuck::Bottom => "already at the bottom",
        }
    }
}

/// A keyboard move of `id` one column sideways or one place up or down. Sideways it trades places
/// with the one card in the way when both still fit, and never moves up or down.
pub fn move_by(cur: &[Card], id: &str, dx: i32, dy: i32, cols: i32, specs: &impl Specs) -> Result<Vec<Card>, Stuck> {
    let Some(p) = find(cur, id).cloned() else { return Ok(cur.to_vec()) };
    if dx != 0 {
        let x = (p.x + dx).clamp(0, cols - p.w);
        if x == p.x {
            return Err(if dx < 0 { Stuck::LeftEdge } else { Stuck::RightEdge });
        }
        let others: Vec<Card> = cur.iter().filter(|c| c.id != id).cloned().collect();
        let block: Vec<&Card> = others.iter().filter(|c| c.hits(x, p.y, p.w, p.h)).collect();
        if block.is_empty() {
            return Ok(move_to(cur, id, x, p.y, cols, &[], specs));
        }
        let no_room = if dx < 0 { Stuck::NoRoomLeft } else { Stuck::NoRoomRight };
        let [b] = block.as_slice() else { return Err(no_room) };
        let b = (*b).clone();
        let (nx, bx) = if dx < 0 { (b.x, b.x + p.w) } else { (p.x + b.w, p.x) };
        let rest: Vec<Card> = others.iter().filter(|c| c.id != b.id).cloned().collect();
        let swapped_p = Card { x: nx, ..p.clone() };
        let swapped_b = Card { x: bx, ..b.clone() };
        let fits = nx + p.w <= cols
            && bx + b.w <= cols
            && free_at(&rest, None, nx, p.y, p.w, p.h)
            && free_at(&rest, None, bx, b.y, b.w, b.h)
            && !swapped_p.hits(swapped_b.x, swapped_b.y, swapped_b.w, swapped_b.h);
        if !fits {
            return Err(no_room);
        }
        let traded: Vec<Card> = cur.iter().map(|c| if c.id == b.id { swapped_b.clone() } else { c.clone() }).collect();
        return Ok(move_to(&traded, id, nx, p.y, cols, &[b.id.as_str()], specs));
    }
    let end = bottom(cur) + 1;
    for k in 1..=(end + p.h) {
        let y = p.y + dy * k;
        if y < 0 {
            break;
        }
        let next = move_to(cur, id, p.x, if dy > 0 { y + 1 } else { y }, cols, &[], specs);
        if !same(&next, cur) {
            return Ok(next);
        }
    }
    Err(if dy < 0 { Stuck::Top } else { Stuck::Bottom })
}

/// "4 columns × 3 rows".
pub fn size_words(c: &Card) -> String {
    format!("{} {} × {} rows", c.w, if c.w == 1 { "column" } else { "columns" }, c.h)
}

/// The pixel geometry of a grid `width` wide: its columns and where a card sits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Metrics {
    pub cols: i32,
    pub col_w: f32,
}

impl Metrics {
    pub fn of_width(width: f32) -> Metrics {
        let width = width.min(MAX_W).max(1.);
        let cols = if width < NARROW_BELOW { NARROW } else { WIDE };
        Metrics { cols, col_w: ((width - GAP * (cols - 1) as f32) / cols as f32).max(1.) }
    }

    pub fn left(&self, x: i32) -> f32 {
        x as f32 * (self.col_w + GAP)
    }

    pub fn top(y: i32) -> f32 {
        y as f32 * (ROW + GAP)
    }

    pub fn width(&self, w: i32) -> f32 {
        w as f32 * self.col_w + (w - 1).max(0) as f32 * GAP
    }

    pub fn height(h: i32) -> f32 {
        h as f32 * ROW + (h - 1).max(0) as f32 * GAP
    }

    /// The nearest column and row to a point (`px`, `py`) in the grid.
    pub fn cell(&self, px: f32, py: f32) -> (i32, i32) {
        ((px / (self.col_w + GAP)).round() as i32, (py / (ROW + GAP)).round().max(0.) as i32)
    }

    /// Steps of a pointer movement in whole columns and rows.
    pub fn steps(&self, dx: f32, dy: f32) -> (i32, i32) {
        ((dx / (self.col_w + GAP)).round() as i32, (dy / (ROW + GAP)).round() as i32)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn specs(id: &str) -> Spec {
        built_in_spec(id).unwrap_or_else(|| {
            Spec::of_kind(match id {
                i if i.starts_with("w:n") => Kind::Number,
                i if i.starts_with("w:l") => Kind::Line,
                i if i.starts_with("w:b") => Kind::Bars,
                _ => Kind::List,
            })
        })
    }

    fn overlaps(lay: &[Card]) -> bool {
        lay.iter().enumerate().any(|(i, a)| lay.iter().skip(i + 1).any(|b| a.hits(b.x, b.y, b.w, b.h)))
    }

    fn inside(lay: &[Card], cols: i32) -> bool {
        lay.iter().all(|c| c.x >= 0 && c.x + c.w <= cols && c.y >= 0)
    }

    /// The bottom of the page per column: how ragged the columns end.
    fn ragged(lay: &[Card], cols: i32) -> i32 {
        let ends: Vec<i32> = (0..cols).map(|x| lay.iter().filter(|c| c.x <= x && x < c.x + c.w).map(|c| c.y + c.h).max().unwrap_or(0)).collect();
        ends.iter().max().unwrap() - ends.iter().min().unwrap()
    }

    fn many(n: usize) -> Vec<String> {
        let kinds = ["w:n", "w:l", "w:b", "w:s"];
        (0..n).map(|i| format!("{}{i}", kinds[i % 4])).collect()
    }

    #[test]
    fn the_default_layout_keeps_todays_two_columns_and_packs_widgets_tightly() {
        let lay = default_layout(&[], &specs);
        assert_eq!(find(&lay, "week").map(|c| (c.x, c.y, c.w)), Some((0, 0, 8)));
        assert_eq!(find(&lay, "waits").map(|c| (c.x, c.y, c.w)), Some((8, 0, 4)));
        let lay = default_layout(&many(14), &specs);
        assert!(!overlaps(&lay) && inside(&lay, WIDE));
        assert!(ragged(&lay, WIDE) <= 3, "no column runs far past the others: {}", ragged(&lay, WIDE));
    }

    #[test]
    fn packing_leaves_no_overlap_and_keeps_set_sizes() {
        let mut lay = default_layout(&many(9), &specs);
        lay = size_to(&lay, "w:l1", 7, 5, WIDE, &specs);
        assert_eq!(find(&lay, "w:l1").map(|c| (c.w, c.h, c.set)), Some((7, 5, true)));
        let again = pack(&lay, WIDE, &[], &specs);
        assert_eq!(find(&again, "w:l1").map(|c| (c.w, c.h)), Some((7, 5)), "a set size is never changed");
        assert!(!overlaps(&again) && inside(&again, WIDE));
    }

    #[test]
    fn gravity_pulls_cards_up_into_a_hole() {
        let lay = vec![Card::new("w:n1", 0, 0, 3, 2), Card::new("w:n2", 0, 5, 3, 2)];
        let p = pack(&lay, WIDE, &[], &specs);
        assert_eq!(find(&p, "w:n2").map(|c| c.y), Some(0), "rises and slides beside the first");
    }

    #[test]
    fn auto_cards_widen_into_a_narrow_side_gap_up_to_their_max() {
        let lay = vec![Card { set: true, ..Card::new("w:l1", 0, 0, 10, 4) }, Card::new("w:n1", 10, 0, 2, 2)];
        let p = pack(&lay, WIDE, &[], &specs);
        assert!(!overlaps(&p));
        // A 3-wide number card doesn't fit beside 10 columns: it drops below and widens up to 8.
        assert_eq!(find(&p, "w:n1").map(|c| (c.x, c.y, c.w)), Some((0, 4, 8)));
    }

    #[test]
    fn resize_stops_at_the_cards_limits_and_says_which() {
        let lay = default_layout(&["w:n1".into()], &specs);
        let (l, why) = resize_by(&lay, "w:n1", 20, 0, WIDE, &specs);
        let c = find(&l, "w:n1").unwrap();
        assert!(c.w <= 8 && c.set);
        assert!(matches!(why, Some(Limit::Wide | Limit::Edge)));
        let (l, why) = resize_by(&lay, "w:n1", 0, -5, WIDE, &specs);
        assert_eq!((find(&l, "w:n1").unwrap().h, why), (2, Some(Limit::Short)));
        assert_eq!(Limit::Wide.words(&specs("w:n1"), WIDE), "can't get wider than 8 columns");
    }

    #[test]
    fn a_sideways_move_trades_places_with_the_one_card_in_the_way() {
        let lay = vec![Card { set: true, ..Card::new("w:n1", 0, 0, 3, 2) }, Card { set: true, ..Card::new("w:n2", 3, 0, 3, 2) }];
        let moved = move_by(&lay, "w:n1", 1, 0, WIDE, &specs).unwrap();
        assert_eq!(find(&moved, "w:n1").map(|c| c.x), Some(3));
        assert_eq!(find(&moved, "w:n2").map(|c| c.x), Some(0));
        assert_eq!(move_by(&moved, "w:n2", -1, 0, WIDE, &specs), Err(Stuck::LeftEdge));
    }

    #[test]
    fn a_move_up_and_down_goes_one_place_and_stops_at_the_ends() {
        let lay = pack(&[Card { set: true, ..Card::new("w:n1", 0, 0, 12, 2) }, Card { set: true, ..Card::new("w:l1", 0, 2, 12, 4) }], WIDE, &[], &specs);
        assert_eq!(move_by(&lay, "w:n1", 0, -1, WIDE, &specs), Err(Stuck::Top));
        let down = move_by(&lay, "w:n1", 0, 1, WIDE, &specs).unwrap();
        assert_eq!(reading(&down).iter().map(|c| c.id.as_str()).collect::<Vec<_>>(), ["w:l1", "w:n1"]);
        assert_eq!(move_by(&down, "w:n1", 0, 1, WIDE, &specs), Err(Stuck::Bottom));
    }

    #[test]
    fn the_narrow_layout_halves_set_sizes_and_never_under_three() {
        let wide = size_to(&default_layout(&["w:n1".into()], &specs), "w:n1", 3, 2, WIDE, &specs);
        let n = narrow(&wide, &specs);
        assert!(!overlaps(&n) && inside(&n, NARROW));
        assert_eq!(find(&n, "w:n1").map(|c| c.w), Some(3));
        assert!(n.iter().filter(|c| !c.set).all(|c| c.w == 3 || c.w == 6), "an auto card is half or the whole page");
    }

    #[test]
    fn the_old_two_columns_carry_over() {
        let main: Vec<String> = ["week", "w:l1", "timeline", "tasks", "finished"].map(String::from).to_vec();
        let rail: Vec<String> = ["waits", "notes", "split", "saved", "done", "planning", "accuracy", "w:n1"].map(String::from).to_vec();
        let lay = of_columns(&main, &rail, &specs);
        assert!(!overlaps(&lay) && inside(&lay, WIDE));
        let l1 = find(&lay, "w:l1").unwrap();
        assert_eq!((l1.w, l1.set), (8, true), "a widget in the main column keeps its width");
        let read = reading(&lay);
        let order: Vec<&str> = read.iter().filter(|c| c.x == 0).map(|c| c.id.as_str()).collect();
        assert_eq!(&order[..2], ["week", "w:l1"], "the main column keeps its order");
    }

    #[test]
    fn a_card_round_trips_through_json() {
        let c = Card { set: true, ..Card::new("w:prs", 2, 3, 4, 5) };
        assert_eq!(Card::of_json(&c.json()), Some(c));
        assert_eq!(Card::of_json(&json!({"id": "x", "x": 0, "y": 0, "w": 0, "h": 2})), None);
    }

    #[test]
    fn metrics_place_cards_on_the_grid() {
        let m = Metrics::of_width(1200.);
        assert_eq!(m.cols, WIDE);
        assert!((m.width(12) - 1200.).abs() < 0.01);
        assert_eq!(Metrics::of_width(800.).cols, NARROW);
        assert!((Metrics::of_width(3000.).width(12) - MAX_W).abs() < 0.01, "capped at 1600px");
        assert_eq!(Metrics::height(2), 96.);
        assert_eq!(m.cell(m.left(3) + 5., Metrics::top(2) - 5.), (3, 2));
    }
}

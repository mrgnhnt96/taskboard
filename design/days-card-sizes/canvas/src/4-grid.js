// ── The grid: positions in columns and rows; gravity pulls every card up as far as it fits ──
const clone = (l) => l.map(c => Object.assign({}, c));
const hit = (a, b) => a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h;
const freeAt = (placed, c, y) => !placed.some(p => hit(p, Object.assign({}, c, { y })));
const bottomOf = (lay) => lay.reduce((m, c) => Math.max(m, c.y + c.h), 0);

function minW(id, cols) { const m = limitsOf(id).min[0]; return cols === 12 ? m : Math.ceil(m / 2); }
function maxW(id, cols) { const m = limitsOf(id).max[0]; return cols === 12 ? m : Math.min(6, Math.ceil(m / 2)); }
const minH = (id) => limitsOf(id).min[1];
const maxH = (id) => limitsOf(id).max[1];
const clampW = (id, w, cols) => Math.max(minW(id, cols), Math.min(maxW(id, cols), w, cols));
const clampH = (id, h) => Math.max(minH(id), Math.min(maxH(id), h));

// Every card is either auto (its size comes from the page) or set (Morgan chose it with the
// corner, ⇧ arrows or the Size menu). After any change the page packs again: cards fall up,
// then slide left along their row; auto cards go back to their natural size, then widen
// into narrow side gaps and stretch down to the card below, so no hole or ragged column end
// is left. A set size never changes, whatever the content or the neighbours do.
const NATURAL = {};
BASE12.forEach(([id, , , w, h]) => { NATURAL[id] = [w, h]; });
WIDGETS.forEach(([id, w, h]) => { NATURAL[id] = [w, h]; });
MANY.forEach(([id, , type]) => { NATURAL[id] = MANY_SIZES[type]; });
const base = (id) => id.split('#')[0];
// At 6 columns an auto card is half the page or the whole page, so pairs line up
function natural(id, cols) {
  const [w, h] = NATURAL[base(id)] || limitsOf(base(id)).min;
  return [cols === 12 ? w : clampW(base(id), w >= 7 ? 6 : 3, 6), h];
}
// Reading order (top to bottom, then left to right); pinned cards go first on their row and keep their column
function gravity(lay, cols, pin) {
  const order = lay.slice().sort((a, b) => (a.y - b.y) || ((pin.has(a.id) ? 0 : 1) - (pin.has(b.id) ? 0 : 1)) || (a.x - b.x));
  const placed = [], top = (n) => { let y = 0; while (!freeAt(placed, n, y)) y++; return y; };
  order.forEach(n => {
    if (!pin.has(n.id)) while (n.x > 0 && freeAt(placed, Object.assign({}, n, { x: n.x - 1 }), top(n))) n.x--;
    n.y = top(n); placed.push(n);
  });
  return placed;
}
const freeCell = (lay, x, y) => !lay.some(c => c.x <= x && x < c.x + c.w && c.y <= y && y < c.y + c.h);
// The first empty cell above the page's end, top to bottom, then left to right
function firstHole(lay, cols, skip) {
  const B = bottomOf(lay);
  for (let y = 0; y < B; y++) for (let x = 0; x < cols; x++) if (freeCell(lay, x, y) && !skip.has(x + ',' + y)) return { x, y };
  return null;
}
function pack(lay, cols, pins = []) {
  const pin = new Set([].concat(pins));
  let out = gravity(lay.map(c => {
    const n = Object.assign({}, c);
    if (!n.set) { const [w, h] = natural(n.id, cols); n.w = w; n.h = h; }
    n.w = Math.min(n.w, cols); n.x = Math.max(0, Math.min(n.x, cols - n.w));
    return n;
  }), cols, pin);
  // A hole: pull up the next card in reading order that fits it, then let the page fall again
  const skip = new Set();
  for (let guard = 0; guard < 60; guard++) {
    const h = firstHole(out, cols, skip); if (!h) break;
    let run = 0; while (h.x + run < cols && freeCell(out, h.x + run, h.y)) run++;
    const c = reading(out).find(c => !pin.has(c.id) && c.y > h.y && c.w <= run && freeAt(out.filter(o => o !== c), { x: h.x, w: c.w, h: c.h }, h.y));
    if (!c) { skip.add(h.x + ',' + h.y); continue; }
    c.x = h.x; c.y = h.y - 0.5;
    out = gravity(out, cols, new Set([...pin, c.id]));
  }
  return fill(out, cols);
}
function fill(lay, cols) {
  const auto = lay.filter(c => !c.set), B = bottomOf(lay);
  const colFree = (c, x) => x >= 0 && x < cols && freeAt(lay.filter(o => o !== c), { x, w: 1, h: c.h }, c.y);
  const rowFree = (c, y) => y < B && freeAt(lay.filter(o => o !== c), { x: c.x, w: c.w, h: 1 }, y);
  // Auto cards widen into the empty columns beside them, then stretch into the empty rows under them
  reading(auto).forEach(c => {
    const mx = maxW(base(c.id), cols);
    while (c.w < mx && colFree(c, c.x + c.w)) c.w++;
    while (c.w < mx && colFree(c, c.x - 1)) { c.x--; c.w++; }
  });
  auto.slice().sort((a, b) => b.y - a.y).forEach(c => {
    const mh = maxH(base(c.id));
    while (c.h < mh && rowFree(c, c.y + c.h)) c.h++;
  });
  return lay;
}
// A gap beside a new card narrower than the smallest card (3 columns) would stay empty, so it widens into it
function sideGaps(lay, c, cols) {
  const mx = maxW(base(c.id), cols), others = lay.filter(o => o !== c);
  const run = (from, step) => { let n = 0; for (let x = from; x >= 0 && x < cols && freeAt(others, { x, w: 1, h: c.h }, c.y); x += step) n++; return n; };
  const left = run(c.x - 1, -1), right = run(c.x + c.w, 1);
  if (left > 0 && left < 3 && c.w + left <= mx) { c.x -= left; c.w += left; }
  if (right > 0 && right < 3 && c.w + right <= mx) c.w += right;
}
// A new card goes to the highest free spot, leftmost first
function land(lay, id, w, h, cols) {
  let best = null;
  for (let x = 0; x + w <= cols; x++) {
    let y = 0; while (!freeAt(lay, { x, w, h }, y)) y++;
    if (!best || y < best.y) best = { x, y };
  }
  const c = { id, x: best.x, y: best.y, w, h }, out = lay.concat([c]);
  sideGaps(out, c, cols);
  return out;
}
function defaultLayout(cols, many) {
  let lay = BASE12.map(([id, x, y, w, h]) => ({ id, x, y, w, h }));
  WIDGETS.forEach(([id, w, h]) => { lay = land(lay, id, w, h, 12); });
  if (many) MANY.forEach(([id, , type]) => { const [w, h] = MANY_SIZES[type]; lay = land(lay, id, w, h, 12); });
  lay = fill(lay, 12);
  return cols === 12 ? lay : narrow(lay);
}
// The 6-column layout starts from the wide one: reading order kept, set sizes halved
// (never under the card's smallest), auto cards at their 6-column size
function narrow(lay12) {
  return pack(reading(lay12).map(c => {
    const w = c.set ? clampW(c.id, Math.ceil(c.w / 2), 6) : natural(c.id, 6)[0];
    return Object.assign({}, c, { w, x: Math.min(Math.round(c.x / 2), 6 - w) });
  }), 6);
}
function moveTo(lay, id, x, y, cols, also) {
  return pack(lay.map(c => c.id === id ? Object.assign({}, c, { x, y: y - 0.5 }) : Object.assign({}, c)), cols, [id].concat(also || []));
}
function sizeTo(lay, id, w, h, cols) {
  return pack(lay.map(c => c.id === id ? Object.assign({}, c, { w, h, set: true, x: Math.min(c.x, cols - w) }) : Object.assign({}, c)), cols, id);
}
function autoSize(lay, id, cols) {
  return pack(lay.map(c => c.id === id ? Object.assign({}, c, { set: false }) : Object.assign({}, c)), cols, id);
}
const same = (a, b) => JSON.stringify(a.slice().sort((p, q) => p.id < q.id ? -1 : 1)) === JSON.stringify(b.slice().sort((p, q) => p.id < q.id ? -1 : 1));
const pos = (lay, id) => lay.find(c => c.id === id);
const reading = (lay) => lay.slice().sort((a, b) => (a.y - b.y) || (a.x - b.x));
const sizeWords = (c) => `${c.w} ${c.w === 1 ? 'column' : 'columns'} × ${c.h} rows`;
const sz = (w, h) => `${w} × ${h}`;

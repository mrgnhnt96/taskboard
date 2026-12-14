// ── App: shell, Days page, Arrange mode, menus, Show all ──
let C = null;
const S = {
  screen: 'days', key: 'default', cols: 12, side: true,
  saved: {}, // { default: {12: layout, 6: layout | null}, many: {...} }
  arr: false, draft: null, before: null, lift: null, liftBase: null, msg: '', lim: false,
  drag: null, menu: null, sheet: null, toast: null, undo: [], scene: null, tag: null, focusNext: null, ref: false
};

// ── Layouts ──
function store() {
  if (!S.saved[S.key]) S.saved[S.key] = { 12: defaultLayout(12, S.key === 'many'), 6: null };
  return S.saved[S.key];
}
function layoutFor(cols) { const s = store(); return cols === 12 ? s[12] : (s[6] || narrow(s[12])); }
function current() { return S.arr ? S.draft : layoutFor(S.cols); }
function setLayout(lay) { const s = store(); if (S.cols === 12) s[12] = lay; else s[6] = lay; }

// ── Render ──
function sec() { return C.root.querySelector(`[data-screen="${S.screen}"]`); }
function render() {
  if (!C) return;
  const el = sec(); if (!el) return;
  const main = el.querySelector('.main, .ref-page'); const top = main ? main.scrollTop : 0;
  const a = C.root.activeElement;
  const fk = a && a.dataset ? (a.dataset.k || (a.dataset.act ? a.dataset.act + '|' + (a.dataset.arg || '') : null)) : null;
  el.innerHTML = S.ref ? refPage() : win();
  const m2 = el.querySelector('.main, .ref-page'); if (m2) m2.scrollTop = top;
  measure(el);
  fitAll(el);
  placeOverlays(el);
  if (S.focusNext) {
    const f = el.querySelector(S.focusNext); S.focusNext = null;
    if (f) { if (!f.matches('button, a, [tabindex]')) f.tabIndex = -1; f.focus({ preventScroll: false }); }
  } else if (fk && !el.querySelector('.layer .menu')) {
    const sel = fk.includes('|') ? `[data-act="${fk.split('|')[0]}"][data-arg="${fk.split('|').slice(1).join('|')}"]` : `[data-k="${fk}"]`;
    let f = null; try { f = el.querySelector(sel); } catch (e) {}
    if (f) f.focus({ preventScroll: true });
  }
  C.refresh && C.refresh();
}
// Columns follow the page's width: 12 from 840px of grid, 6 below
function measure(el) {
  const g = el.querySelector('.grid[data-live]'); if (!g) return;
  const w = g.clientWidth, cols = w >= 840 ? 12 : 6;
  if (cols !== S.cols) {
    S.cols = cols;
    if (S.arr) { S.draft = clone(layoutFor(cols)); S.before = clone(S.draft); S.lift = null; S.msg = ''; }
    el.innerHTML = win(); return measure(el);
  }
  setColw(g);
}
function setColw(g) { const gap = 16; g.style.setProperty('--colw', ((g.clientWidth - gap * (S.cols - 1)) / S.cols) + 'px'); }

function win() {
  const ds = C.state || 'default';
  return `<div class="win${S.side ? '' : ' side-off'}">
  ${toolbar()}
  ${sidebar()}
  <main class="main" aria-label="Days" data-section="Days page" data-uh="${S.screen}.days-page">
    <div class="col days">
      ${header()}
      ${S.arr ? arrBar() : daybar()}
      ${grid(ds)}
    </div>
  </main>
  <div class="layer">${overlays()}</div>
  <div class="toasts" role="status" aria-live="polite">${toastHtml()}</div>
</div>`;
}
function toolbar() {
  return `<header class="tb" role="toolbar" aria-label="Window" data-section="Toolbar" data-uh="${S.screen}.toolbar">
  <div class="grp">
    <button class="ib" data-act="side" aria-pressed="${S.side}" aria-label="Sidebar" title="Show or hide the sidebar  ⌃⌘S">${ic('side')}</button>
    <button class="ib" aria-label="Back" title="Back  ⌘[" aria-disabled="true">${ic('back')}</button>
    <button class="ib" aria-label="Forward" title="Forward  ⌘]" aria-disabled="true">${ic('fwd')}</button>
  </div>
  <div class="grow"></div>
  <div class="grp">
    <button class="find" data-act="say" data-arg="Search opens here" aria-label="Search" title="Search everything  ⌘K">${ic('search')}<span>Search</span><span class="kbd">⌘K</span></button>
    <button class="ib" data-act="say" data-arg="New idea opens here" aria-label="New idea" title="New idea  ⌘N">${ic('plus')}</button>
  </div>
</header>`;
}
function sidebar() {
  const items = [['Needs you', 'inbox', '6', true, '⌘1'], ['Goals', 'goal', '4', false, '⌘2'], ['Backlog', 'backlog', '23', false, '⌘3'], ['Ideas', 'idea', '', false, '⌘4'], ['Days', 'days', '', false, '⌘5'], ['Releases', 'release', '', false, '⌘6'], ['Projects', 'project', '2', false, '⌘7']];
  const nav = items.map(([l, icon, n, hot, k]) => `<a role="link" tabindex="${l === 'Days' ? 0 : -1}" data-act="say" data-arg="${l} isn't part of this design" ${l === 'Days' ? 'aria-current="page"' : ''} title="${l}  ${k}" aria-label="${l}${n ? ', ' + n : ''}">${ic(icon)}<span class="lbl">${l}</span>${n ? `<span class="n${hot ? ' hot' : ''}">${n}</span><span class="dotn" aria-hidden="true">${n}</span>` : ''}</a>`).join('');
  return `<nav class="side" aria-label="Sidebar" data-section="Sidebar" data-uh="${S.screen}.sidebar">
  <div class="side-scroll">
    <button class="scope" data-act="say" data-arg="Projects shown: all" aria-label="Projects shown: all projects" title="Projects shown">${ic('project')}<span class="lbl">All projects</span><span class="chev">${ic('down')}</span></button>
    <div class="nav">${nav}</div>
    <div><h2>Active goals</h2><div class="gl"><a role="link" tabindex="-1" data-act="say" data-arg="Goals aren't part of this design" title="G341 Taskboard app fixes">${ic('goal')}<span class="lbl">Taskboard app fixes</span><span class="n">3 of 7</span></a><a role="link" tabindex="-1" data-act="say" data-arg="Goals aren't part of this design" title="G338 Sign-in with passkeys">${ic('goal')}<span class="lbl">Sign-in with passkeys</span><span class="n">5 of 9</span></a></div></div>
  </div>
  <div class="side-foot">
    <button class="sf" data-act="say" data-arg="Health: all good" aria-label="Health: all good" title="Health">${ic('pulse')}<span class="lbl">All good</span></button>
    <button class="sf" data-act="say" data-arg="Usage: 5-hour 62%, 7-day 41%" aria-label="Usage: 5-hour 62%, 7-day 41%" title="Usage">${ic('gauge')}<span class="lbl">5h <span class="meter warm"><i style="width:62%"></i></span> 7d <span class="meter"><i style="width:41%"></i></span></span></button>
    <button class="sf" data-act="say" data-arg="Work hours until 6:00 PM" aria-label="Work hours: until 6:00 PM" title="Work hours">${ic('moon')}<span class="lbl">Work hours until 6:00 PM</span></button>
    <button class="sf" data-act="say" data-arg="Settings isn't part of this design" aria-label="Settings" title="Settings  ⌘,">${ic('gear')}<span class="lbl">Settings</span></button>
  </div>
</nav>`;
}
function header() {
  return `<div class="ph" data-section="Header" data-uh="${S.screen}.header"><div class="t"><h1 tabindex="-1">Days</h1></div><div class="acts"><div class="seg" role="tablist" aria-label="View">${[['day', 'Day'], ['week', 'Week in review'], ['recaps', 'Recaps']].map(([k, l]) => `<button role="tab" aria-selected="${k === 'day'}" tabindex="${k === 'day' ? 0 : -1}" data-act="say" data-arg="${k === 'day' ? 'Showing the day' : l + " isn't part of this design"}">${l}</button>`).join('')}</div><button class="ib" data-act="menu" data-arg="days-more" aria-haspopup="menu" aria-expanded="${!!(S.menu && S.menu.id === 'days-more')}" aria-label="More for Days" title="More">${ic('more')}</button></div></div>`;
}
function daybar() {
  return `<div class="daybar" data-section="Day bar" data-uh="${S.screen}.day-bar"><div class="daynav"><button class="ib" data-act="say" data-arg="Sunday, December 13" aria-label="Previous day" title="Previous day">${ic('back')}</button><b>Monday, December 14</b><button class="ib" aria-disabled="true" aria-label="Next day" title="Next day">${ic('fwd')}</button></div><span class="grow"></span><button class="btn" data-act="menu" data-arg="day-projects" aria-haspopup="menu">${ic('project')}Both projects</button></div>`;
}
function arrBar() {
  const narrowNote = S.cols === 6 ? `<button class="btn plain" data-act="match">Match wide layout</button>` : '';
  return `<div class="arr-bar" role="toolbar" aria-label="Arranging cards" data-section="Arrange bar" data-uh="${S.screen}.arrange-bar">
  <b>Arranging cards</b><span class="arr-cols">${S.cols} columns</span>${narrowNote}
  <span class="arr-msg${S.lim ? ' lim' : ''}" role="status" aria-live="polite">${esc(S.msg)}</span>
  <span class="grow"></span>
  <button class="btn plain" data-act="reset">Reset layout</button>
  <button class="btn" data-act="cancel" title="Cancel  Esc">Cancel</button>
  <button class="btn pri" data-act="done" title="Done  ⌥⌘A">Done</button>
  <span class="vh" id="arr-keys">Space picks up or drops the card; arrow keys move a picked-up card. Shift and arrow keys resize it. Escape puts it back.</span>
</div>`;
}
function grid(ds) {
  const lay = current(), order = reading(lay), uh = `${S.screen}.cards`;
  const d = S.drag, rows = bottomOf(lay) + (S.arr ? 4 : 0);
  const cards = order.map(p => card(p.id, p, {
    arr: S.arr, ds, uh,
    cls: [d && d.id === p.id && d.kind === 'move' ? 'ghost-src' : '', S.tag && S.tag.id === p.id && S.tag.lim ? 'lim' : ''].join(' ').trim(),
    tag: S.tag && S.tag.id === p.id ? sz(p.w, p.h) : (d && d.kind === 'resize' && d.id === p.id ? sz(p.w, p.h) : ''),
    lim: S.tag && S.tag.id === p.id && S.tag.lim
  })).join('');
  const slot = d && d.kind === 'move' ? (() => { const p = pos(lay, d.id); return `<div class="ph-slot" style="--x:${p.x};--y:${p.y};--w:${p.w};--h:${p.h}" aria-hidden="true"></div>`; })() : '';
  return `<div class="grid${S.arr ? ' arr' : ''}" data-live style="--cols:${S.cols};--rows:${rows}" data-section="Cards" data-uh="${uh}" ${S.arr ? 'role="group" aria-label="Cards, in reading order"' : ''}>${slot}${cards}</div>`;
}

// ── Overlays: menus, the Show all sheet ──
function overlays() {
  let h = '';
  if (S.menu) h += menuHtml(S.menu);
  if (S.menu && S.menu.sub) h += subHtml(S.menu);
  if (S.sheet) h += sheetHtml(S.sheet);
  return h;
}
const MI = (label, act, arg, k, extra = '') => `<button role="menuitem" data-act="${act}" data-arg="${arg || ''}" ${extra.includes('dis') ? 'aria-disabled="true"' : ''}><span class="lbl">${label}</span>${k ? `<span class="k">${k}</span>` : ''}</button>`;
function presetOf(id, p) {
  if (!p.set) return 'Auto';
  const L = limitsOf(id); for (const [n, [w, h]] of Object.entries(L.presets)) { const ww = S.cols === 12 ? w : Math.min(6, Math.ceil(w / 2)); if (ww === p.w && h === p.h) return n; } return null;
}
function menuHtml(m) {
  let items = '';
  if (m.id === 'days-more') items = `${MI('Arrange cards', 'arrange', '', '⌥⌘A', S.arr ? 'dis' : '')}${MI('Reset layout', 'reset', '')}`;
  else if (m.id === 'day-projects') items = `<button role="menuitemradio" aria-checked="true" data-act="say" data-arg="Showing both projects">${ic('check')}<span class="lbl">Both projects</span></button><button role="menuitemradio" aria-checked="false" data-act="say" data-arg="Showing webapp only"><span class="i"></span><span class="lbl">webapp</span></button><button role="menuitemradio" aria-checked="false" data-act="say" data-arg="Showing api only"><span class="i"></span><span class="lbl">api</span></button>`;
  else if (m.id.startsWith('card:')) {
    const id = m.id.slice(5), c = CARDS[id], p = pos(current(), id), pre = presetOf(id, p);
    const w = c.builtin ? '' : `${MI('Show last run', 'say', `The last run of “${c.title}” opens in the details panel`)}${MI('Run again', 'say', `Running “${c.title}” again`)}${MI('Copy command', 'say', 'Copied the command')}<hr>`;
    items = `${w}<button role="menuitem" data-act="sub" data-arg="size" aria-haspopup="menu" aria-expanded="${m.sub === 'size'}" data-k="size-item"><span class="lbl">Size</span><span class="k">${pre || sz(p.w, p.h)}</span>${ic('fwd')}</button><hr>${MI('Arrange cards', 'arrange', id, '⌥⌘A', S.arr ? 'dis' : '')}`;
  }
  return `<div class="menu" role="menu" aria-label="${m.id.startsWith('card:') ? esc(CARDS[m.id.slice(5)].title) : 'Menu'}" data-k="menu" data-section="Menu" data-uh="${S.screen}.menu">${items}</div>`;
}
function subHtml(m) {
  const id = m.id.slice(5), L = limitsOf(id), p = pos(current(), id), pre = presetOf(id, p);
  const rows = Object.entries(L.presets).map(([n, [w, h]]) => {
    const ww = S.cols === 12 ? w : Math.min(6, Math.ceil(w / 2));
    const ok = ww >= minW(id, S.cols) && ww <= maxW(id, S.cols) && h >= L.min[1] && h <= L.max[1];
    const on = pre === n;
    return `<button role="menuitemradio" aria-checked="${on}" data-act="size" data-arg="${id}|${n}" ${ok ? '' : 'aria-disabled="true"'}>${on ? ic('check') : '<span class="i"></span>'}<span class="lbl">${n}</span><span class="k">${sz(ww, h)}</span></button>`;
  }).join('');
  const auto = `<button role="menuitemradio" aria-checked="${pre === 'Auto'}" data-act="size" data-arg="${id}|Auto">${pre === 'Auto' ? ic('check') : '<span class="i"></span>'}<span class="lbl">Auto</span><span class="k">${pre === 'Auto' ? sz(p.w, p.h) : ''}</span></button><hr>`;
  const custom = pre ? '' : `<button role="menuitemradio" aria-checked="true" data-act="noop">${ic('check')}<span class="lbl">Custom</span><span class="k">${sz(p.w, p.h)}</span></button>`;
  return `<div class="menu sub" role="menu" aria-label="Size" data-k="submenu">${auto}${rows}${custom}<hr>${MI('Resize in Arrange…', 'arrange', id)}</div>`;
}
function sheetHtml(id) {
  const c = CARDS[id];
  const rows = c.items ? listRows(c.items) : c.bars ? barRows(c.type === 'bars' && id === 'tasks' ? TOOK : c.bars) : c.type === 'timeline' ? LANES.map(([p, bars]) => `<li class="tl-l"><span>${p}</span><div class="tl-t">${bars.map(([a, b, w]) => `<i class="${w ? 'w' : ''}" style="left:${a}%;width:${b - a}%"></i>`).join('')}</div></li>`).join('') : '';
  const n = c.items ? c.items.length : c.bars ? (c.total || c.bars.length) : LANES.length;
  return `<div class="sheet" role="dialog" aria-modal="true" aria-labelledby="sheet-h" data-k="sheet" data-section="Show all" data-uh="${S.screen}.show-all"><div class="sheet-h"><h2 id="sheet-h" tabindex="-1">${esc(c.title)} <span class="n">${n}</span></h2><button class="ib" data-act="sheet-x" aria-label="Close" title="Close  Esc">${ic('close')}</button></div><div class="sheet-b"><ul class="${c.bars ? 'bars' : ''}">${rows}</ul></div></div>`;
}
function placeOverlays(el) {
  const winEl = el.querySelector('.win'); if (!winEl) return;
  const wr = winEl.getBoundingClientRect(), scale = wr.width / winEl.offsetWidth || 1;
  const rel = (r) => ({ l: (r.left - wr.left) / scale, t: (r.top - wr.top) / scale, r: (r.right - wr.left) / scale, b: (r.bottom - wr.top) / scale });
  const W = winEl.offsetWidth, H = winEl.offsetHeight;
  const fitIn = (m, x, y, upFrom) => {
    if (x + m.offsetWidth > W - 8) x = Math.max(8, W - 8 - m.offsetWidth);
    if (y + m.offsetHeight > H - 8) y = Math.max(8, upFrom != null ? upFrom - m.offsetHeight - 4 : H - 8 - m.offsetHeight);
    m.style.left = x + 'px'; m.style.top = y + 'px';
  };
  const m = el.querySelector('.layer .menu:not(.sub)');
  if (m && S.menu) {
    if (S.menu.at) fitIn(m, S.menu.at[0], S.menu.at[1]);
    else {
      const a = el.querySelector(S.menu.anchorSel || `[data-act="menu"][data-arg="${S.menu.id}"]`);
      if (a) { const r = rel(a.getBoundingClientRect()); fitIn(m, S.menu.id.startsWith('card:') ? r.r - m.offsetWidth : r.l, r.b + 4, r.t); }
    }
    const sm = el.querySelector('.layer .menu.sub'), it = m.querySelector('[data-act="sub"]');
    if (sm && it) {
      const r = rel(it.getBoundingClientRect()), mr = rel(m.getBoundingClientRect());
      let x = mr.r - 4; if (x + sm.offsetWidth > W - 8) x = mr.l - sm.offsetWidth + 4;
      fitIn(sm, x, r.t - 4);
      if (S.menu.focusSub !== false) { const f = sm.querySelector('[aria-checked="true"]:not([aria-disabled="true"])') || sm.querySelector('[role^=menuitem]:not([aria-disabled="true"])'); if (f && S.menu.focusSub) f.focus(); }
    }
    if (!S.menu.sub || !S.menu.focusSub) { const f = S.menu.sub ? it : m.querySelector('[role^=menuitem]:not([aria-disabled="true"])'); if (f && !m.contains(C.root.activeElement)) f.focus(); }
  }
  const sh = el.querySelector('.layer .sheet');
  if (sh && S.sheet) {
    const cEl = el.querySelector(`.grid[data-live] [data-card="${CSS.escape(S.sheet)}"]`);
    if (cEl) {
      const r = rel(cEl.getBoundingClientRect()), main = rel(el.querySelector('.main').getBoundingClientRect());
      const h = Math.min(Math.max(r.b - r.t, 440), main.b - main.t - 32);
      let t = Math.max(r.t, main.t + 16); if (t + h > main.b - 16) t = Math.max(main.t + 16, main.b - 16 - h);
      sh.style.left = r.l + 'px'; sh.style.width = Math.max(r.r - r.l, 320) + 'px'; sh.style.top = t + 'px'; sh.style.height = h + 'px';
      if (sh.getBoundingClientRect().right > wr.right) sh.style.left = Math.max(8, W - 8 - sh.offsetWidth) + 'px';
    }
    if (!sh.contains(C.root.activeElement)) sh.querySelector('#sheet-h').focus();
  }
}

// ── Toast with Undo ──
let toastTimer = null;
function toastHtml() {
  if (!S.toast) return '';
  return `<div class="toast"><span>${esc(S.toast.text)}</span>${S.toast.undo ? `<button data-act="undo">Undo <span class="kbd" style="color:inherit">⌘Z</span></button>` : ''}<button data-act="toast-x" aria-label="Dismiss">${ic('close')}</button></div>`;
}
function toast(text, undo) {
  if (undo) S.undo.push({ label: text, restore: undo });
  S.toast = { text, undo: !!undo };
  clearTimeout(toastTimer); toastTimer = setTimeout(() => { S.toast = null; render(); }, 10000);
}
// Remember the saved layouts as they are now, so Undo can put them back
function keepSaved() { const k = S.key, s = store(), was = { 12: clone(s[12]), 6: s[6] && clone(s[6]) }; return () => { S.saved[k] = was; }; }

// ── Arrange ──
function startArrange(focusId) {
  S.arr = true; S.menu = null; S.sheet = null; S.draft = clone(layoutFor(S.cols)); S.before = clone(S.draft); S.lift = null; S.msg = ''; S.lim = false; S.tag = null;
  S.focusNext = focusId ? `.grid [data-card="${CSS.escape(focusId)}"]` : '.grid > .card';
}
function endArrange(save) {
  const changed = !same(S.draft, layoutFor(S.cols));
  if (save && changed) { const u = keepSaved(); setLayout(S.draft); toast('Layout saved', u); }
  S.arr = false; S.draft = null; S.lift = null; S.liftBase = null; S.msg = ''; S.lim = false; S.tag = null; S.drag = null;
  S.focusNext = '[data-act="menu"][data-arg="days-more"]';
}
function say(id, extra) {
  const p = pos(S.draft, id), c = CARDS[id];
  S.msg = `${c.title} · ${sizeWords(p)}${extra ? ' · ' + extra : ''}`; S.lim = false;
}
function limitMsg(id, what) {
  const L = limitsOf(id), c = CARDS[id];
  S.msg = `${c.title} ${{ wide: `can't get wider than ${maxW(id, S.cols)} columns`, narrow: `can't get narrower than ${minW(id, S.cols)} columns`, tall: `can't get taller than ${L.max[1]} rows`, short: `can't get shorter than ${L.min[1]} rows`, edge: `reaches the right edge` }[what]}`;
  S.lim = what !== 'edge';
}
function resizeBy(id, dw, dh) {
  const p = pos(S.draft, id); let w = p.w + dw, h = p.h + dh, why = null;
  const room = S.cols - p.x, cap = Math.min(maxW(id, S.cols), room);
  if (w > cap) { why = maxW(id, S.cols) <= room ? 'wide' : 'edge'; w = cap; }
  if (w < minW(id, S.cols)) { w = minW(id, S.cols); why = 'narrow'; }
  if (h > maxH(id)) { h = maxH(id); why = 'tall'; }
  if (h < minH(id)) { h = minH(id); why = 'short'; }
  S.draft = sizeTo(S.draft, id, w, h, S.cols);
  if (why) { limitMsg(id, why); S.tag = { id, lim: S.lim }; } else { say(id); S.tag = { id, lim: false }; }
}
function moveBy(id, dx, dy) {
  const cur = S.draft, p = pos(cur, id);
  if (dx) {
    const x = Math.max(0, Math.min(S.cols - p.w, p.x + dx));
    if (x === p.x) { say(id, dx < 0 ? 'at the left edge' : 'at the right edge'); return; }
    const others = cur.filter(c => c.id !== id), block = others.filter(c => hit(c, Object.assign({}, p, { x })));
    if (!block.length) S.draft = moveTo(cur, id, x, p.y, S.cols);
    else {
      // Trade places with the one card in the way, when both still fit
      const b = block.length === 1 ? block[0] : null;
      const nx = b && (dx < 0 ? b.x : p.x + b.w), bx = b && (dx < 0 ? b.x + p.w : p.x);
      const rest = b && others.filter(c => c !== b);
      const fits = b && nx + p.w <= S.cols && bx + b.w <= S.cols && freeAt(rest, Object.assign({}, p, { x: nx }), p.y) && freeAt(rest, Object.assign({}, b, { x: bx }), b.y) && !hit(Object.assign({}, p, { x: nx }), Object.assign({}, b, { x: bx }));
      if (!fits) { say(id, dx < 0 ? 'no room to the left' : 'no room to the right'); return; }
      S.draft = moveTo(cur.map(c => c === b ? Object.assign({}, c, { x: bx }) : c), id, nx, p.y, S.cols, [b.id]);
    }
  } else {
    const bottom = bottomOf(cur) + 1; let done = false;
    for (let k = 1; k <= bottom + p.h && !done; k++) {
      const y = p.y + dy * k; if (y < 0) break;
      const next = moveTo(cur, id, p.x, dy > 0 ? y + 1 : y, S.cols);
      if (!same(next, cur)) { S.draft = next; done = true; }
    }
    if (!done) { say(id, dy < 0 ? 'already at the top' : 'already at the bottom'); return; }
  }
  const q = pos(S.draft, id); say(id, `column ${q.x + 1}, row ${q.y + 1}`); S.tag = null;
}

// ── Pointer: move by dragging a card, resize by its corner ──
function gridMetrics(g) {
  const r = g.getBoundingClientRect(), scale = r.width / g.offsetWidth || 1, gap = 16;
  const rowPx = parseFloat(getComputedStyle(g).gridAutoRows) || 40;
  return { r, scale, colP: (g.clientWidth + gap) / S.cols, rowP: rowPx + gap };
}
function onPointerDown(e) {
  if (!S.arr || e.button !== 0) return;
  const cEl = e.target.closest('.grid.arr > .card.c'); if (!cEl) return;
  const id = cEl.dataset.card, g = cEl.parentElement, M = gridMetrics(g), rz = !!e.target.closest('.rz');
  const p = pos(S.draft, id), cr = cEl.getBoundingClientRect();
  const st = { id, kind: rz ? 'resize' : 'move', sx: e.clientX, sy: e.clientY, base: clone(S.draft), p: Object.assign({}, p), offX: (e.clientX - cr.left) / M.scale, offY: (e.clientY - cr.top) / M.scale, started: false, M, g, cEl };
  e.preventDefault(); cEl.focus({ preventScroll: true });
  const main = cEl.closest('.main');
  const edge = (ev) => {
    const mr = main.getBoundingClientRect(), bar = sec().querySelector('.arr-bar'), top = Math.max(mr.top, bar ? bar.getBoundingClientRect().bottom : mr.top), zone = 48 * M.scale;
    const v = ev.clientY < top + zone ? -(top + zone - ev.clientY) / zone : ev.clientY > mr.bottom - zone ? (ev.clientY - (mr.bottom - zone)) / zone : 0;
    st.scrollV = Math.max(-1, Math.min(1, v)) * 20;
    if (st.scrollV && !st.ticking) { st.ticking = true; const tick = () => { if (!st.scrollV || st.cancelled || st.ended) { st.ticking = false; return; } main.scrollTop += st.scrollV; M.r = g.getBoundingClientRect(); move(st.last, true); requestAnimationFrame(tick); }; requestAnimationFrame(tick); }
  };
  const move = (ev, fromTick) => {
    if (st.cancelled) return;
    st.last = ev; if (st.started && !fromTick) { M.r = g.getBoundingClientRect(); edge(ev); }
    const dx = (ev.clientX - st.sx) / M.scale, dy = (ev.clientY - st.sy) / M.scale;
    if (!st.started) { if (Math.hypot(dx, dy) < 4) return; st.started = true; S.drag = st; S.lift = null; beginDrag(st); }
    if (st.kind === 'move') {
      const gx = (ev.clientX - M.r.left) / M.scale - st.offX, gy = (ev.clientY - M.r.top) / M.scale - st.offY;
      st.ghost.style.left = gx + 'px'; st.ghost.style.top = gy + 'px';
      const x = Math.max(0, Math.min(S.cols - st.p.w, Math.round(gx / M.colP))), y = Math.max(0, Math.round(gy / M.rowP));
      if (x !== st.tx || y !== st.ty) { st.tx = x; st.ty = y; S.draft = moveTo(st.base, id, x, y, S.cols); paint(); const q = pos(S.draft, id); say(id, `column ${q.x + 1}, row ${q.y + 1}`); paintMsg(); }
    } else {
      const dw = Math.round(dx / M.colP), dh = Math.round(dy / M.rowP);
      if (dw !== st.dw || dh !== st.dh) { st.dw = dw; st.dh = dh; S.draft = clone(st.base); resizeBy(id, dw, dh); paint(); paintMsg(); }
    }
  };
  const up = () => {
    window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up); window.removeEventListener('pointercancel', up);
    st.ended = true;
    if (!st.started || st.cancelled) return;
    S.drag = null; S.tag = null; S.focusNext = `.grid [data-card="${CSS.escape(id)}"]`; render();
  };
  window.addEventListener('pointermove', move); window.addEventListener('pointerup', up); window.addEventListener('pointercancel', up);
}
function cancelDrag() {
  const st = S.drag; st.cancelled = true; S.draft = st.base; S.drag = null; S.tag = null;
  say(st.id, 'put back'); S.focusNext = `.grid [data-card="${CSS.escape(st.id)}"]`; render();
}
function beginDrag(st) {
  if (st.kind === 'move') {
    const gh = st.cEl.cloneNode(true); gh.classList.add('ghost'); gh.removeAttribute('tabindex'); gh.removeAttribute('data-uh'); gh.removeAttribute('data-member'); gh.setAttribute('aria-hidden', 'true');
    const M = st.M, cr = st.cEl.getBoundingClientRect();
    gh.style.width = (cr.width / M.scale) + 'px'; gh.style.height = (cr.height / M.scale) + 'px';
    gh.style.left = ((cr.left - M.r.left) / M.scale) + 'px'; gh.style.top = ((cr.top - M.r.top) / M.scale) + 'px';
    st.cEl.classList.add('ghost-src');
    const slot = document.createElement('div'); slot.className = 'ph-slot'; slot.setAttribute('aria-hidden', 'true'); st.g.prepend(slot); st.slot = slot;
    st.g.appendChild(gh); st.ghost = gh; st.tx = st.p.x; st.ty = st.p.y;
  } else { st.dw = 0; st.dh = 0; }
  paint();
}
// Update card positions in place while dragging, so the ghost and pointer capture survive
function paint() {
  const el = sec(), g = el.querySelector('.grid[data-live]'); if (!g) return;
  const lay = S.draft;
  g.style.setProperty('--rows', bottomOf(lay) + 4);
  lay.forEach(p => {
    const c = g.querySelector(`:scope > .card[data-card="${CSS.escape(p.id)}"]`); if (!c) return;
    const resized = c.style.getPropertyValue('--w') != p.w || c.style.getPropertyValue('--h') != p.h;
    c.style.setProperty('--x', p.x); c.style.setProperty('--y', p.y); c.style.setProperty('--w', p.w); c.style.setProperty('--h', p.h);
    c.setAttribute('aria-label', `${CARDS[p.id].title}, ${sizeWords(p)}`);
    if (resized) { const b = c.querySelector('.c-b'); b.innerHTML = body(p.id, p, C.state || 'default'); }
    let t = c.querySelector(':scope > .size-tag');
    const want = S.drag && S.drag.kind === 'resize' && S.drag.id === p.id;
    if (want) { if (!t) { t = document.createElement('span'); c.appendChild(t); } t.className = 'size-tag' + (S.tag && S.tag.lim ? ' lim' : ''); t.textContent = sz(p.w, p.h); c.classList.toggle('lim', !!(S.tag && S.tag.lim)); }
    else if (t) t.remove();
  });
  if (S.drag && S.drag.slot) { const p = pos(lay, S.drag.id); ['x', 'y', 'w', 'h'].forEach(k => S.drag.slot.style.setProperty('--' + k, p[k])); }
  fitAll(g);
}
function paintMsg() { const m = sec().querySelector('.arr-msg'); if (m) { m.textContent = S.msg; m.classList.toggle('lim', S.lim); } }

// ── Clicks ──
function onClick(e) {
  const t = e.target.closest('[data-act]');
  if (!t) {
    if (S.menu && !e.target.closest('.menu')) { S.menu = null; render(); }
    else if (S.sheet && !e.target.closest('.sheet')) { const id = S.sheet; S.sheet = null; S.focusNext = `.grid [data-act="showall"][data-arg="${CSS.escape(id)}"]`; render(); }
    return;
  }
  if (t.getAttribute('aria-disabled') === 'true') return;
  e.preventDefault();
  const act = t.dataset.act, arg = t.dataset.arg || '';
  if (act !== 'menu' && act !== 'sub' && S.menu) S.menu = null;
  run(act, arg, t);
}
function run(act, arg, t) {
  switch (act) {
    case 'say': C.toast(arg); return;
    case 'noop': return;
    case 'side': S.side = !S.side; break;
    case 'menu': {
      if (S.menu && S.menu.id === arg) { S.menu = null; break; }
      S.menu = { id: arg }; S.sheet = null; break;
    }
    case 'sub': S.menu.sub = S.menu.sub ? null : 'size'; S.menu.focusSub = !!S.menu.sub; break;
    case 'size': {
      const [id, n] = arg.split('|');
      const to = (lay) => { if (n === 'Auto') return autoSize(lay, id, S.cols); const [w0, h] = limitsOf(id).presets[n]; return sizeTo(lay, id, S.cols === 12 ? w0 : Math.min(6, Math.ceil(w0 / 2)), h, S.cols); };
      if (S.arr) { S.draft = to(S.draft); say(id); }
      else { const u = keepSaved(); setLayout(to(layoutFor(S.cols))); toast(n === 'Auto' ? `${CARDS[id].title} sizes itself again` : `${CARDS[id].title} is now ${n}`, u); }
      S.focusNext = S.arr ? `.grid [data-card="${CSS.escape(id)}"]` : `[data-act="menu"][data-arg="card:${CSS.escape(id)}"]`;
      break;
    }
    case 'arrange': startArrange(arg || null); break;
    case 'done': endArrange(true); break;
    case 'cancel': endArrange(false); break;
    case 'reset': {
      const def = S.cols === 12 ? defaultLayout(12, S.key === 'many') : narrow(defaultLayout(12, S.key === 'many'));
      if (S.arr) { const was = clone(S.draft); S.draft = def; S.lift = null; S.msg = ''; toast('Layout reset', () => { S.draft = was; }); }
      else { const u = keepSaved(); S.saved[S.key] = { 12: defaultLayout(12, S.key === 'many'), 6: null }; toast('Layout reset', u); }
      break;
    }
    case 'match': { const was = clone(S.draft); S.draft = narrow(store()[12]); toast('Matched the wide layout', () => { S.draft = was; }); break; }
    case 'undo': { const u = S.undo.pop(); if (u) { u.restore(); S.toast = { text: `Undone: ${u.label}` }; clearTimeout(toastTimer); toastTimer = setTimeout(() => { S.toast = null; render(); }, 6000); } break; }
    case 'toast-x': S.toast = null; break;
    case 'showall': S.sheet = arg; S.menu = null; break;
    case 'sheet-x': S.sheet = null; S.focusNext = `.grid [data-act="showall"][data-arg="${CSS.escape(arg || '')}"]`; break;
    case 'lastrun': C.toast(`The last run of “${CARDS[arg].title}” opens in the details panel`); return;
  }
  render();
}
function onContext(e) {
  const cEl = e.target.closest('.grid[data-live] > .card.c'); if (!cEl) return;
  e.preventDefault();
  const winEl = sec().querySelector('.win'), wr = winEl.getBoundingClientRect(), sc = wr.width / winEl.offsetWidth || 1;
  S.menu = { id: 'card:' + cEl.dataset.card, at: [(e.clientX - wr.left) / sc, (e.clientY - wr.top) / sc] }; S.sheet = null;
  render();
}

// ── Keys ──
function onKey(e) {
  const k = e.key, mod = e.metaKey || e.ctrlKey;
  const menu = C.root.querySelector('.layer .menu:not(.sub)'), sub = C.root.querySelector('.layer .menu.sub');
  if (menu) {
    const inSub = sub && sub.contains(C.root.activeElement), box = inSub ? sub : menu;
    if (['ArrowDown', 'ArrowUp', 'Home', 'End'].includes(k)) {
      const items = [...box.querySelectorAll('[role^=menuitem]:not([aria-disabled="true"])')]; let i = items.indexOf(C.root.activeElement);
      i = k === 'Home' ? 0 : k === 'End' ? items.length - 1 : (i + (k === 'ArrowDown' ? 1 : -1) + items.length) % items.length;
      items[i] && items[i].focus(); e.preventDefault(); return;
    }
    if (k === 'ArrowRight' && C.root.activeElement && C.root.activeElement.dataset.act === 'sub') { S.menu.sub = 'size'; S.menu.focusSub = true; render(); e.preventDefault(); return; }
    if ((k === 'ArrowLeft' || k === 'Escape') && inSub) { S.menu.sub = null; S.menu.focusSub = false; render(); const it = C.root.querySelector('.layer .menu [data-act="sub"]'); if (it) it.focus(); e.preventDefault(); return; }
    if (k === 'Escape' || k === 'Tab') {
      const id = S.menu.id; S.menu = null;
      S.focusNext = id.startsWith('card:') ? (S.arr ? `.grid [data-card="${CSS.escape(id.slice(5))}"]` : `[data-act="menu"][data-arg="${CSS.escape(id)}"]`) : `[data-act="menu"][data-arg="${id}"]`;
      render(); e.preventDefault(); return;
    }
  }
  if (S.sheet && k === 'Escape') { run('sheet-x', S.sheet); e.preventDefault(); return; }
  if (S.sheet && k === 'Tab') {
    const sh = C.root.querySelector('.layer .sheet'), f = sh ? [...sh.querySelectorAll('button, [tabindex="0"]')] : [];
    if (f.length) { const i = f.indexOf(C.root.activeElement); const n = e.shiftKey ? (i <= 0 ? f.length - 1 : i - 1) : (i + 1) % f.length; f[n].focus(); e.preventDefault(); return; }
  }
  if (mod && e.altKey && (e.code === 'KeyA')) { e.preventDefault(); if (S.ref) return; if (S.arr) endArrange(true); else startArrange(); render(); return; }
  if (mod && (k === 'z' || k === 'Z') && !e.shiftKey && S.undo.length) { e.preventDefault(); run('undo'); return; }
  if (mod && k === 's' && e.ctrlKey && e.metaKey) { e.preventDefault(); run('side'); return; }
  if ((k === 'F10' && e.shiftKey) || k === 'ContextMenu') {
    const cEl = e.target.closest && e.target.closest('.grid[data-live] > .card.c');
    if (cEl) { e.preventDefault(); S.menu = { id: 'card:' + cEl.dataset.card, anchorSel: S.arr ? `.grid [data-card="${CSS.escape(cEl.dataset.card)}"] .c-h` : null }; render(); }
    return;
  }
  if (!S.arr) return;
  const cEl = e.target.closest && e.target.closest('.grid.arr > .card.c');
  if (k === 'Escape' && S.drag) { e.preventDefault(); cancelDrag(); return; }
  if (k === 'Escape') {
    e.preventDefault();
    if (S.lift) { S.draft = S.liftBase; const id = S.lift; S.lift = null; S.liftBase = null; S.tag = null; say(id, 'put back'); S.focusNext = `.grid [data-card="${CSS.escape(id)}"]`; render(); return; }
    if (same(S.draft, S.before)) { endArrange(false); render(); return; }
    const kept = clone(S.draft); endArrange(false);
    toast('Arranging cancelled', () => { startArrange(); S.draft = kept; S.focusNext = '.grid > .card'; });
    render(); return;
  }
  if (!cEl) return;
  const id = cEl.dataset.card;
  if (k === ' ' || k === 'Enter') {
    e.preventDefault();
    if (S.lift === id) { S.lift = null; S.liftBase = null; S.tag = null; say(id, 'dropped'); }
    else { S.lift = id; S.liftBase = clone(S.draft); const p = pos(S.draft, id); say(id, `lifted at column ${p.x + 1}, row ${p.y + 1}`); }
    S.focusNext = `.grid [data-card="${CSS.escape(id)}"]`; render(); return;
  }
  const arrows = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
  if (arrows[k] && S.lift !== id && !e.shiftKey) { e.preventDefault(); say(id, 'press Space to pick it up and move it'); paintMsg(); return; }
  if (arrows[k]) {
    e.preventDefault(); const [dx, dy] = arrows[k];
    if (e.shiftKey) resizeBy(id, dx, dy); else moveBy(id, dx, dy);
    S.focusNext = `.grid [data-card="${CSS.escape(id)}"]`; render();
    const f = sec().querySelector(`.grid [data-card="${CSS.escape(id)}"]`); if (f) f.scrollIntoView({ block: 'nearest' });
  }
}

// ── Screens and scenes ──
function enter(screen) {
  const d = (C.root.querySelector(`[data-screen="${screen}"]`) || {}).dataset || {};
  S.screen = screen; S.key = d.many ? 'many' : 'default'; S.ref = !!d.ref;
  S.arr = false; S.draft = null; S.lift = null; S.menu = null; S.sheet = null; S.tag = null; S.drag = null; S.msg = ''; S.lim = false; S.toast = null;
  if (S.ref) { render(); return; }
  render(); // measures the columns first
  if (d.arr) { startArrange(); S.focusNext = null; }
  const sc = d.scene;
  if (sc === 'resize') { const id = 'w:comments', p = pos(S.draft, id); S.draft = sizeTo(S.draft, id, Math.min(S.cols, p.w + (S.cols === 12 ? 2 : 1)), p.h + 1, S.cols); say(id); S.tag = { id, lim: false }; S.focusNext = `.grid [data-card="w:comments"]`; }
  if (sc === 'lift') { const id = 'w:donetoday'; S.lift = id; S.liftBase = clone(S.draft); moveBy(id, 0, -1); moveBy(id, -1, 0); moveBy(id, -1, 0); moveBy(id, -1, 0); S.focusNext = `.grid [data-card="w:donetoday"]`; }
  if (sc === 'limit') { const id = 'w:prs'; resizeBy(id, 99, 0); S.focusNext = `.grid [data-card="w:prs"]`; }
  if (sc === 'menu') S.menu = { id: 'card:w:prs', sub: 'size', focusSub: true };
  if (sc === 'sheet') S.sheet = 'w:prs';
  if (d.scroll) S.scrollTo = d.scroll;
  render();
  if (S.scrollTo) { const c = sec().querySelector(`.grid [data-card="${CSS.escape(S.scrollTo)}"]`); S.scrollTo = null; if (c) c.scrollIntoView({ block: 'center' }); placeOverlays(sec()); }
}
let presetBefore = null;
function setup(canvas) {
  C = canvas;
  canvas.onNavigate(({ screen, from }) => {
    const d = (C.root.querySelector(`[data-screen="${screen}"]`) || {}).dataset || {};
    if (d.preset) { if (!presetBefore) presetBefore = { w: C.size.width, h: C.size.height, p: C.size.preset }; C.usePreset(d.preset); }
    else if (presetBefore && from) { const b = presetBefore; presetBefore = null; if (b.p) C.usePreset(b.p); else C.setSize(b.w, b.h); }
    enter(screen);
  });
  canvas.onState(() => render());
  canvas.onResize(() => {
    const el = sec(); if (!el || S.drag) return;
    const g = el.querySelector('.grid[data-live]');
    if (g) { const cols = g.clientWidth >= 840 ? 12 : 6; if (cols !== S.cols) { render(); return; } setColw(g); }
    fitAll(el); placeOverlays(el);
  });
  canvas.root.addEventListener('click', onClick);
  canvas.root.addEventListener('keydown', onKey);
  canvas.root.addEventListener('contextmenu', onContext);
  canvas.root.addEventListener('pointerdown', onPointerDown);
  document.addEventListener('keydown', (e) => { if (e.target === document.body && (e.metaKey || e.ctrlKey)) onKey(e); });
  enter(canvas.screen || 'days');
}

// ── Card sizes reference: each kind at its smallest, a middle and a large size ──
function refGrid(items) {
  let lay = []; items.forEach(([id, w, h]) => { lay = land(lay, id + '#' + lay.length, w, h, 12); });
  const cards = lay.map((p, i) => { const [id, , , tag] = items[i]; return card(id, p, { uh: 'sizes.reference', noMenu: true, tag, ds: items[i][4] || 'default', cls: '' }).replace(/data-uh="([^"]+)"/, `data-uh="$1-${i + 1}"`); });
  return `<div class="grid" style="--cols:12">${cards.join('')}</div>`;
}
function refPage() {
  const T = (t) => TYPES[t];
  const row = (t, title, note, items) => `<section class="ref-t" data-section="${title}" data-uh="sizes.${title.toLowerCase().replace(/[^a-z]+/g, '-')}"><h2>${title} <span class="var">${sz(...T(t).min)} to ${sz(...T(t).max)}</span></h2><p class="var">${note}</p>${refGrid(items)}</section>`;
  return `<div class="ref-page"><div class="ref-in">
  <h1>Card sizes</h1>
  ${row('number', 'Number', 'The value at 2 rows; the change or goal from 3; its list or line fills from 4, beside the value once the card is 520px wide.', [['w:donetoday', 3, 2, 'Smallest · 3 × 2'], ['w:donetoday', 4, 3, 'Medium · 4 × 3'], ['w:prs', 5, 5, '5 × 5'], ['w:prs', 8, 4, 'Wide · 8 × 4']])}
  ${row('line', 'Line', 'The value and the line at 3 rows; the dates under it from 4.', [['w:bundle', 3, 3, 'Smallest · 3 × 3'], ['w:bundle', 4, 4, 'Medium · 4 × 4'], ['w:bundle', 5, 4, '5 × 4']])}
  ${row('bars', 'Bars', 'As many bars as fit, then Show all.', [['w:comments', 3, 3, 'Smallest · 3 × 3'], ['w:comments', 4, 5, 'Medium · 4 × 5'], ['w:comments', 5, 6, '5 × 6']])}
  ${row('list', 'List', 'As many rows as fit, then Show all.', [['finished', 3, 3, 'Smallest · 3 × 3'], ['finished', 4, 5, 'Medium · 4 × 5'], ['finished', 5, 6, '5 × 6']])}
  ${row('week', 'Agent time', 'The total shows from 5 rows.', [['week', 4, 4, 'Smallest · 4 × 4'], ['week', 8, 5, 'Default · 8 × 5']])}
  ${row('timeline', 'Timeline', 'As many projects as fit, then Show all.', [['timeline', 6, 5, 'Smallest · 6 × 5'], ['timeline', 6, 7, '6 × 7']])}
  <section class="ref-t" data-section="Failed and loading" data-uh="sizes.failed-and-loading"><h2>Failed and loading</h2><p class="var">A failed run and a loading card keep the size; the last value stays, blurred.</p>${refGrid([['w:lens', 3, 3, 'Failed · 3 × 3'], ['w:lens', 4, 4, 'Failed · 4 × 4'], ['w:donetoday', 3, 2, 'Loading · 3 × 2', 'loading'], ['w:comments', 2 + 2, 4, 'Loading · 4 × 4', 'loading']])}</section>
</div></div>`;
}

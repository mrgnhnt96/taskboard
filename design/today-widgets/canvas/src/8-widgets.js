// ── Today widgets: owner-defined cards on the Days page (concept C: cards like the built-in ones, Arrange mode) ──
ICONS.grip = '<circle cx="6" cy="4" r=".9" fill="currentColor" stroke="none"/><circle cx="10" cy="4" r=".9" fill="currentColor" stroke="none"/><circle cx="6" cy="8" r=".9" fill="currentColor" stroke="none"/><circle cx="10" cy="8" r=".9" fill="currentColor" stroke="none"/><circle cx="6" cy="12" r=".9" fill="currentColor" stroke="none"/><circle cx="10" cy="12" r=".9" fill="currentColor" stroke="none"/>';

// Days 0..30 run Oct 21 to Nov 20 (today)
const TODAY = 30;
const dayLbl = (j) => j <= 10 ? `Oct ${21 + j}` : `Nov ${j - 10}`;
const DAY_LONG = { 30: 'Today, Fri, Nov 20', 29: 'Thu, Nov 19' };

const WG = {
  prs: {
    title: "PRs I'm reviewing", every: '15 min', at: { 30: '1:38 PM', 29: '6:02 PM' }, goal: { n: 5, dir: 'under' },
    cmd: 'gh search prs --review-requested=@me --state=open --json number,title,url,repository',
    line: [3, 3, 4, 4, 5, 3, 2, 2, 3, 4, 6, 5, 4, 3, 3, 4, 5, 6, 6, 5, 4, 3, 4, 4, 5, 4, 3, 4, 5, 4, 7],
    list: {
      30: [['#1258', 'Look up builds by task', 'taskboard · 2 h'], ['#412', 'Offline banner', 'mobile · yesterday'], ['#97', 'Retry a flaky upload', 'gpui-kit · 2 d'], ['#1251', 'Widgets that run a command', 'taskboard · 3 d'], ['#88', 'Theme tokens', 'gpui-kit · 4 d'], ['#409', 'Push on a new build', 'mobile · 5 d'], ['#1240', 'Release lines', 'taskboard · 6 d']],
      29: [['#1251', 'Widgets that run a command', 'taskboard · 2 d'], ['#88', 'Theme tokens', 'gpui-kit · 3 d'], ['#409', 'Push on a new build', 'mobile · 4 d'], ['#1240', 'Release lines', 'taskboard · 5 d']]
    },
    err: { at: '1:38 PM', line: 'gh: not logged in · run gh auth login', lastGood: '11:42 AM', next: '1:53 PM', exit: 4, took: '0.4 s', out: 'To get started with GitHub CLI, please run:  gh auth login\nAlternatively, populate the GH_TOKEN environment variable with a GitHub API authentication token.' }
  },
  repos: {
    title: 'Open PRs by repo', every: '30 min', at: { 30: '1:30 PM', 29: '6:00 PM' }, cmd: 'scripts/open-prs-by-repo',
    bars: { 30: [['taskboard', 5], ['midna', 4], ['gpui-kit', 2]], 29: [['taskboard', 4], ['midna', 3], ['gpui-kit', 2]] }
  },
  flaky: {
    title: 'Flaky tests on main', every: '1 h', at: { 30: '2:05 PM' }, cmd: 'scripts/flaky-tests --json --since 30d', added: '1:12 PM',
    line: [null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, null, 2], from: TODAY
  }
};
const BUILT = {
  week: 'Agent hours by day', timeline: 'Timeline', took: 'How long tasks took', done: 'Done on the day',
  notable: 'Notable', waiting: 'Waiting on you', split: 'Agent time by project', saved: 'This week', planning: 'Planning · 30 days'
};
const cardName = (id) => WG[id] ? WG[id].title : BUILT[id];
const LAYOUTS = {
  start: { main: ['week', 'timeline', 'took', 'done'], rail: ['notable', 'waiting', 'split', 'saved', 'planning'] },
  moved: { main: ['week', 'prs', 'timeline', 'took', 'done'], rail: ['notable', 'waiting', 'split', 'saved', 'planning', 'repos'] }
};
// The saved order, then any widget it doesn't name yet at the bottom of the right column
function layFor(name, widgets) {
  const b = LAYOUTS[name] || LAYOUTS.start; const l = { main: b.main.slice(), rail: b.rail.slice() };
  widgets.forEach(w => { if (!l.main.includes(w) && !l.rail.includes(w)) l.rail.push(w); });
  return l;
}
const widgetsOn = () => ['prs', 'repos'].concat(S.wnew ? S.wnew.split(',') : [], S.wpend ? S.wpend.split(',') : []);
const copyLay = (l) => ({ main: l.main.slice(), rail: l.rail.slice() });

CTX.push('day', 'arr', 'lift', 'lay', 'werr', 'wpend', 'wnew', 'scrollTo');
const _defaults = defaults;
defaults = function (screen) {
  const d = _defaults(screen); const sec = C.root.querySelector(`[data-screen="${screen}"]`); const x = sec ? sec.dataset : {};
  const wnew = x.wnew || null, wpend = x.wpend || null;
  const ws = ['prs', 'repos'].concat(wnew ? [wnew] : [], wpend ? [wpend] : []);
  return Object.assign(d, { day: x.day ? +x.day === 19 ? 29 : TODAY : TODAY, arr: !!x.arrange, lift: x.lift || null, lay: layFor(x.lay || 'start', ws), werr: x.werr || null, wpend, wnew, scrollTo: x.scrollto || null, arrFrom: x.arrange ? layFor('start', ws) : null });
};
S.wcur = {}; S.runs = new Set(); S.first = null; S.liftFrom = null;

const COLN = { main: 'main column', rail: 'side column' };
// ── Header ──
function daysTop() {
  const today = S.day === TODAY;
  return `<div class="ph"><div class="t"><h1>Days</h1></div><div class="acts"><div class="seg" role="tablist" aria-label="View">${[['day', 'Day'], ['week', 'Week in review'], ['recaps', 'Recaps']].map(([k, l]) => `<button role="tab" aria-selected="${S.dayView === k}" data-act="dview" data-arg="${k}">${l}${k === 'recaps' ? ' <span class="c-needs">·</span>' : ''}</button>`).join('')}</div><button class="ib" data-act="menu" data-arg="days-more" aria-haspopup="menu" aria-label="More for Days" title="More">${ic('more')}</button></div></div>
  ${S.arr ? arrBar() : `<div class="daybar"><div class="daynav"><button class="ib" data-act="wday" data-arg="prev" aria-label="Previous day" title="Previous day">${ic('back')}</button><b>${DAY_LONG[S.day]}</b><button class="ib" data-act="wday" data-arg="next" ${today ? 'aria-disabled="true"' : ''} aria-label="Next day" title="Next day">${ic('fwd')}</button>${today ? '' : `<button class="btn" data-act="wday" data-arg="today">Today</button>`}</div><span class="grow"></span><button class="btn" data-act="menu" data-arg="day-projects" aria-haspopup="menu">${ic('project')}Both projects</button></div>`}`;
}
function arrBar() {
  const id = S.lift; let msg = '';
  if (id) { const col = S.lay.main.includes(id) ? 'main' : 'rail'; const i = S.lay[col].indexOf(id); msg = `${cardName(id)} · ${i + 1} of ${S.lay[col].length} in ${COLN[col]}`; }
  return `<div class="arr-bar" role="region" aria-label="Arranging cards"><b>Arranging cards</b><span class="var arr-msg" aria-live="polite">${msg}</span><span class="grow"></span><button class="btn plain" data-act="arr-reset">Reset layout</button><button class="btn" data-act="arr-cancel" title="Cancel  Esc">Cancel</button><button class="btn pri" data-act="arr-done" title="Done  ⌥⌘A">Done</button></div><span id="arr-keys" hidden>Space lifts the card. Arrow keys move it. Space drops it, Escape puts it back.</span>`;
}

// ── Built-in cards ──
function builtIn(id, ds) {
  const lanes = [['T2 Passkey sign-in screen', [[10, 38, 'w'], [38, 42, 'n'], [42, 70, 'w']]], ['T3 Passkey management page', [[5, 30, 'w'], [30, 60, 'n']]], ['T6 Cache session lookups', [[0, 22, 'w'], [22, 52, 'r']], 52], ['T10 Move sessions to Redis', [[12, 32, 'w']], 32], ['T7 Per-key token bucket', [[2, 25, 'w']], 25], ['T5 Profile the token refresh path', [[30, 70, 'w']]]];
  const cur = S.day === TODAY ? 4 : 3;
  switch (id) {
    case 'week': return `<section class="grp" data-card="week" aria-label="Agent hours by day">${grpH('Agent hours by day', null)}<div class="week">${[['Mon', 50], ['Tue', 80], ['Wed', 64], ['Thu', 72], ['Fri', 58], ['Sat', 0], ['Sun', 0]].map(([d, h], i) => `<button ${i === cur ? 'aria-current="date"' : ''} data-act="noop" aria-label="${d}, ${(h / 10).toFixed(1)} hours"><i style="height:${h}%"></i>${d}</button>`).join('')}</div></section>`;
    case 'timeline': return `<section class="grp" data-card="timeline" aria-label="Timeline">${grpH('Timeline', null, `<div class="legend"><span><i style="background:var(--working)"></i>Working</span><span><i style="background:var(--needs)"></i>Waiting on you</span><span><i style="background:var(--review)"></i>In review</span><span><i style="background:var(--on-surface);width:2px"></i>Merged</span></div>`)}
    <div class="lanes" role="table" aria-label="Tasks over the day, 9 AM to 7 PM"><span></span><div class="axis" role="row">${['9 AM', '10', '11', '12 PM', '1', '2', '3', '4', '5', '6'].map(h => `<span>${h}</span>`).join('')}</div>
    ${lanes.map(([n, segs, mk]) => `<div class="ln" role="row"><button class="nm" role="rowheader" data-act="open" data-arg="${n.split(' ')[0]}">${n}</button><div class="track" role="cell">${segs.map(([a, b, c]) => `<span class="seg-b ${c}" style="left:${a}%;width:${b - a}%"></span>`).join('')}${mk ? `<span class="mk" style="left:${mk}%" title="Merged"></span>` : ''}${S.day === TODAY ? `<span class="nowl" style="left:46%" title="Now, 1:40 PM"></span>` : ''}</div></div>`).join('')}</div></section>`;
    case 'took': return `<section class="grp" data-card="took" aria-label="How long tasks took">${grpH('How long tasks took', 8)}<ul class="hbars">${[['T6 Cache session lookups', 82, '2 h 10 m'], ['T18 Key usage counters', 60, '1 h 35 m'], ['T1 Passkey registration', 48, '1 h 15 m'], ['T13 Trace the sign-in path', 30, '48 m']].map(([n, w, t]) => `<li><span>${n}</span><span class="bar"><i style="width:${w}%"></i></span><span class="num">${t}</span></li>`).join('')}</ul><div class="more-line"><button class="btn plain" data-act="noop">Show all 8</button></div></section>`;
    case 'done': return `<section class="grp" data-card="done" aria-label="Done on the day">${grpH('Done on the day', 14)}<ul class="rows">${['T1', 'T18', 'T13'].map(r => { const t = TASKS[r]; return row({ ref: r, g: 'done', title: t.title, meta: [t.line, t.project], later: false, more: false }); }).join('')}</ul><div class="more-line"><button class="btn plain" data-act="noop">Show all 14</button></div></section>`;
    case 'notable': return `<div class="card" data-card="notable"><h3>Notable</h3><ul class="checks"><li>${ic('done', 'i c-done')}G9 finished its last wave</li><li>${ic('failed', 'i c-error')}T7 failed under load</li><li>${ic('needs', 'i c-needs')}Midna hit its terminal limit at 1:20 PM</li></ul></div>`;
    case 'waiting': return `<div class="card" data-card="waiting"><h3>Waiting on you</h3><span><b class="num">52 m</b> today · median wait 9 m</span></div>`;
    case 'split': return `<div class="card" data-card="split"><h3>Agent time by project</h3><ul class="hbars">${[['webapp', 58, '3 h 52 m'], ['api', 42, '2 h 48 m']].map(([n, w, t]) => `<li style="grid-template-columns:64px 1fr 64px"><span>${n}</span><span class="bar"><i style="width:${w}%"></i></span><span class="num">${t}</span></li>`).join('')}</ul></div>`;
    case 'saved': return `<div class="card" data-card="saved"><h3>This week</h3><dl class="kv"><dt>Hours saved</dt><dd class="num">31 h</dd><dt>Tasks done</dt><dd class="num">27</dd></dl></div>`;
    case 'planning': return `<div class="card" data-card="planning"><h3>Planning · 30 days</h3><dl class="kv num"><dt>Added after planning</dt><dd>14%</dd><dt>Failed or retried</dt><dd>9%</dd><dt>Fix rounds a task</dt><dd>1.3</dd><dt>Questions a task</dt><dd>0.6</dd><dt>Time vs estimate</dt><dd>+12%</dd></dl></div>`;
  }
  return '';
}

// ── Widget cards ──
const isOver = (w, v) => w.goal && v != null && (w.goal.dir === 'under' ? v >= w.goal.n : v <= w.goal.n);
function wValue(w, day) {
  if (w.line) return w.line[day];
  if (w.bars && w.bars[day]) return w.bars[day].reduce((s, b) => s + b[1], 0);
  return null;
}
function wLine(id, w, day) {
  const end = day, start = end - 29;
  const pts = []; for (let j = start; j <= end; j++) pts.push(w.line[j]);
  const have = pts.filter(v => v != null);
  if (!have.length) return '';
  const max = Math.max(...have, w.goal ? w.goal.n : 0) + 1;
  const X = (i) => i / 29 * 100, Y = (v) => (1 - v / max) * 100;
  const f = pts.findIndex(v => v != null);
  const d = pts.map((v, i) => i < f ? '' : `${i === f ? 'M' : 'L'}${X(i).toFixed(2)} ${Y(v).toFixed(2)}`).join(' ');
  const cur = S.wcur[id];
  const ci = cur == null ? null : cur;
  const tip = ci == null ? '' : `${dayLbl(start + ci)} · ${pts[ci]}`;
  const last = pts[29];
  const lo = Math.min(...have), hi = Math.max(...have);
  return `<div class="w-chart">
    <div class="w-line" role="slider" tabindex="0" data-wline="${id}" data-k="wline-${id}" data-start="${start}" aria-label="${w.title}, 30 days" aria-valuemin="0" aria-valuemax="29" aria-valuenow="${ci == null ? 29 : ci}" aria-valuetext="${ci == null ? `${dayLbl(end)}, ${last}. Lowest ${lo}, highest ${hi}` : `${dayLbl(start + ci)}, ${pts[ci]}`}" title="← → read a day · ↩ opens it">
      <svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true">${have.length > 1 ? `<path class="ar" d="${d} L100 100 L${X(f).toFixed(2)} 100 Z"/>` : ''}<path class="ln" d="${d}"/></svg>
      ${w.goal ? `<span class="w-goalline" style="top:${Y(w.goal.n)}%" aria-hidden="true"></span>` : ''}
      <span class="w-dot${isOver(w, last) ? ' over' : ''}" style="left:100%;top:${Y(last)}%" aria-hidden="true"></span>
      <span class="w-cur" ${ci == null ? 'hidden' : ''} style="left:${ci == null ? 0 : X(ci)}%" aria-hidden="true"><span class="w-cdot" style="top:${ci == null ? 0 : Y(pts[ci])}%"></span><span class="w-tip">${tip}</span></span>
    </div>
    <div class="w-ax" aria-hidden="true"><span>${f > 0 ? '' : dayLbl(start)}</span><span>${day === TODAY ? 'Today' : dayLbl(end)}</span></div>
  </div>`;
}
function wList(id, items) {
  const all = !!S.open['wl-' + id]; const shown = all ? items : items.slice(0, 3);
  return `<div class="w-listw"><ul class="w-list">${shown.map(([n, t, s]) => `<li><a role="link" tabindex="0" data-act="wopen" data-arg="${n}" title="Open ${n} ${esc(t)} in the browser"><span class="t"><span class="num">${n}</span> ${t}</span><span class="s">${s}</span></a></li>`).join('')}</ul>${items.length > 3 ? `<div class="more-line"><button class="btn plain" data-act="expand" data-arg="wl-${id}" aria-expanded="${all}">${all ? 'Show fewer' : `Show all ${items.length}`}</button></div>` : ''}</div>`;
}
function wBars(bars) {
  const max = Math.max(...bars.map(b => b[1]));
  return `<ul class="hbars w-bars">${bars.map(([n, v]) => `<li><span>${n}</span><span class="bar"><i style="width:${v / max * 100}%"></i></span><span class="num">${v}</span></li>`).join('')}</ul>`;
}
function wBody(id, w, day) {
  const v = wValue(w, day); const over = isOver(w, v);
  const goal = w.goal ? `<span class="w-goal${over ? ' over' : ''}">${over ? ic('warn', 'i') : ''}<i class="w-dash" aria-hidden="true"></i>Goal under ${w.goal.n}${over ? '<span class="vh">, over it</span>' : ''}</span>` : '';
  const list = w.list && w.list[day];
  return `<div class="w-body${list ? ' has-list' : ''}">
    <div class="w-v"><b class="num${over ? ' c-needs' : ''}">${v}</b>${goal}</div>
    ${w.line ? wLine(id, w, day) : ''}
    ${w.bars ? wBars(w.bars[day]) : ''}
    ${list ? wList(id, list) : ''}
  </div>`;
}
function wCard(id, where) {
  const w = WG[id]; const day = S.day; const wide = where === 'main';
  const tag = wide ? 'section' : 'div'; const H = wide ? 'h2' : 'h3';
  const pend = S.wpend === id, first = S.first === id, run = S.runs.has(id) && day === TODAY, err = S.werr === id && day === TODAY && !run;
  const absent = w.from != null && day < w.from;
  const v = pend || err || absent || first ? null : wValue(w, day); const over = isOver(w, v);
  const at = w.at[day];
  const head = `<div class="w-h"><${H}>${w.title}</${H}>${run && !first ? `<span class="w-at" role="status">Running…</span>` : ''}${!pend && !err && !absent && !run && !first && at ? `<span class="w-at" title="Last run ${day === TODAY ? '' : DAY_LONG[day] + ', '}${at} · runs every ${w.every}">${at}</span>` : ''}<button class="ib" data-act="menu" data-arg="w:${id}" aria-haspopup="menu" aria-label="More for ${w.title}" title="More  ⇧F10">${ic('more')}</button></div>`;
  let body;
  if (pend) body = `<span class="st c-needs">${ic('needs', 'i g')}Waiting for your OK</span>
    <code class="w-cmd">${esc(w.cmd)}</code>
    <span class="lbl-s">Every ${w.every} · added with tb at ${w.added}</span>
    <div class="btnrow"><button class="btn pri" data-act="wapprove" data-arg="${id}">Approve</button><button class="btn plain" data-act="wdecline" data-arg="${id}">Don’t run</button></div>`;
  else if (first) body = `<div class="w-body" role="status" aria-busy="true"><span class="lbl-s">Running…</span><div class="sk" aria-hidden="true"><i style="width:30%"></i></div></div>`;
  else if (run) body = `<span class="w-prog" aria-hidden="true"><i></i></span><div class="w-dim" aria-hidden="true" inert>${wBody(id, w, day)}</div>`;
  else if (absent) body = `<p class="lbl-s">No runs on ${DAY_LONG[day]}</p>`;
  else if (err) body = `<div class="w-errw"><div class="w-stale" aria-hidden="true" inert>${wBody(id, w, day)}</div>
    <div class="w-err"><div class="w-err-box">
      <b class="st c-error">${ic('failed', 'i g')}Couldn’t run at ${w.err.at}</b>
      <code class="w-cmd">${esc(w.err.line)}</code>
      <span class="lbl-s">Last good run ${w.err.lastGood}, ${wValue(w, day)} · next try ${w.err.next}</span>
      <div class="btnrow"><button class="btn" data-act="dlg" data-arg="wout:${id}" data-k="wout-${id}">Show output</button></div>
    </div></div></div>`;
  else body = wBody(id, w, day);
  const cls = `wcard${over ? ' over' : ''}${err ? ' w-failed' : ''}`;
  return `<${tag} class="${wide ? 'grp' : 'card'} ${cls}" data-card="${id}" aria-label="${w.title}">${head}${body}</${tag}>`;
}
const block = (id, where, ds) => WG[id] ? wCard(id, where) : builtIn(id, ds);

// ── Arrange mode ──
function arrCol(col, label) {
  return `<section class="arr-col" data-col="${col}" aria-label="${label}"><h2>${label}</h2><ul class="arr-list" data-arrlist="${col}">${S.lay[col].map(id => `<li class="arr-i${S.lift === id ? ' lifted' : ''}" data-arr="${id}"><button class="arr-h" data-act="arr-lift" data-arg="${id}" aria-pressed="${S.lift === id}" aria-roledescription="movable card" aria-describedby="arr-keys" title="Drag, or press Space and use ↑ ↓ ← →">${ic('grip')}<span class="lbl">${cardName(id)}</span>${WG[id] && S.wpend === id ? `<span class="st c-needs">${ic('needs', 'i g')}Waiting for your OK</span>` : ''}</button></li>`).join('')}</ul></section>`;
}

// ── Page ──
const _pgDays = pgDays;
pgDays = function (ds) {
  if (ds === 'loading' || S.dayView !== 'day') return _pgDays(ds);
  if (S.arr) return `<div class="col wide">${daysTop()}<div class="dcols arr">${arrCol('main', 'Main column')}${arrCol('rail', 'Side column')}</div></div>`;
  const empty = ds === 'empty';
  const mainCards = empty ? S.lay.main.filter(id => WG[id]) : S.lay.main;
  const railCards = empty ? S.lay.rail.filter(id => WG[id]) : S.lay.rail;
  return `<div class="col wide">
  ${daysTop()}
  ${empty ? '' : `<div class="stats">${[['6 h 40 m', 'agent time'], ['4', 'tasks done'], ['3', 'PRs merged'], ['52 m', 'waiting on you'], ['2', 'failed']].map(([b, s]) => `<div class="stat"><b>${b}</b><span>${s}</span></div>`).join('')}</div>`}
  <div class="dcols">
    <div class="dcol-main" aria-label="Main column">${empty ? `<div class="empty">${ic('days', 'i var')}<b>No agent work on this day</b><span class="var">Tasks you start show up here as they run.</span></div>` : ''}${mainCards.map(id => block(id, 'main', ds)).join('')}</div>
    <aside class="dcol-rail g-aside" aria-label="Side column">${railCards.map(id => block(id, 'rail', ds)).join('')}</aside>
  </div>
</div>`;
};

// ── Menus and dialogs ──
function moveItems(id) {
  const col = S.lay.main.includes(id) ? 'main' : 'rail'; const i = S.lay[col].indexOf(id); const n = S.lay[col].length;
  return `${MI('Move up', 'cmove', id + '|up', '', i === 0 ? 'dis' : '')}${MI('Move down', 'cmove', id + '|down', '', i === n - 1 ? 'dis' : '')}${MI(col === 'main' ? 'Move to side column' : 'Move to main column', 'cmove', id + '|across')}<hr>${MI('Arrange cards', 'arr-on', id, '⌥⌘A')}`;
}
const _menuHtml = menuHtml;
menuHtml = function (m) {
  const id = m.id;
  let items = null;
  if (id === 'days-more') items = `${MI('Arrange cards', 'arr-on', '', '⌥⌘A')}`;
  else if (id.startsWith('w:')) {
    const k = id.slice(2), w = WG[k];
    items = S.wpend === k ? `${MI('Approve', 'wapprove', k)}${MI('Don’t run', 'wdecline', k)}${MI('Copy command', 'copy', 'the command')}<hr>${moveItems(k)}`
      : `${MI(S.werr === k ? 'Show output' : 'Show last run', 'dlg', 'wout:' + k)}${MI('Run again', 'wrun', k, '', S.runs.has(k) || isDown() || S.day !== TODAY ? 'dis' : '').replace('<button', isDown() ? '<button title="The board is offline"' : '<button')}${MI('Copy command', 'copy', 'the command')}<hr>${moveItems(k)}`;
  } else if (id.startsWith('c:')) items = moveItems(id.slice(2));
  if (items == null) return _menuHtml(m);
  return `<div class="menu" role="menu" aria-label="${m.label || 'Menu'}" data-k="menu">${items}</div>`;
};
const _dialog = dialog;
dialog = function (id) {
  if (!id.startsWith('wout:')) return _dialog(id);
  const k = id.slice(5), w = WG[k], err = S.werr === k;
  const out = err ? w.err.out : k === 'repos' ? '{"series": [{"label": "taskboard", "value": 5}, {"label": "midna", "value": 4}, {"label": "gpui-kit", "value": 2}]}' : '[{"title": "#1258 Look up builds by task", "url": "https://github.com/…/pull/1258", "sub": "taskboard · 2 h"}, …]';
  return `<div class="dlg w-out" role="dialog" aria-modal="true" aria-label="${err ? 'Failed run' : 'Last run'} of ${w.title}" data-k="dlg"><h2>${w.title}</h2>
    <dl class="kv"><dt>Ran</dt><dd>${err ? w.err.at : w.at[TODAY]} · took ${err ? w.err.took : '0.6 s'}</dd><dt>Result</dt><dd>${err ? st('failed', `Exit code ${w.err.exit}`) : st('done', 'Exit code 0')}</dd><dt>Command</dt><dd><code class="w-cmd">${esc(w.cmd)}</code></dd>${err ? `<dt>Next try</dt><dd>${w.err.next}</dd>` : ''}</dl>
    <pre class="w-pre" tabindex="0" aria-label="${err ? 'Error output' : 'Output'}">${esc(out)}</pre>
    <div class="foot"><button class="btn plain" data-act="copy" data-arg="the output">Copy output</button><button class="btn pri" data-act="close-dlg">Close</button></div></div>`;
};

// ── Actions ──
function moveCard(id, how, cross) {
  const col = S.lay.main.includes(id) ? 'main' : 'rail'; const other = col === 'main' ? 'rail' : 'main';
  const L = S.lay[col]; const i = L.indexOf(id);
  if (how === 'up' && i > 0) { L.splice(i, 1); L.splice(i - 1, 0, id); }
  else if (how === 'down' && i < L.length - 1) { L.splice(i, 1); L.splice(i + 1, 0, id); }
  else if (how === 'up' && cross && col === 'rail') { L.splice(i, 1); S.lay.main.push(id); }
  else if (how === 'down' && cross && col === 'main') { L.splice(i, 1); S.lay.rail.unshift(id); }
  else if (how === 'across') { L.splice(i, 1); const O = S.lay[other]; O.splice(Math.min(i, O.length), 0, id); }
  else return false;
  return true;
}
const _run = run;
run = function (act, arg, t) {
  switch (act) {
    case 'go': if (!C.root.querySelector(`[data-screen="${arg}"]`)) { closeAll(); toast(`Showing ${PAGE_NAMES[arg] || arg}`); render(); return; } break;
    case 'wday': {
      closeAll();
      if (arg === 'prev' && S.day === TODAY) return go('past-day');
      if (arg === 'prev') { toast('Showing Wed, Nov 18'); render(); return; }
      return go('days', { lay: copyLay(S.lay) });
    }
    case 'wopen': toast(`Opened ${arg} in the browser`); render(); return;
    case 'wapprove': {
      if (isDown()) { toast(OFFLINE, { err: true }); render(); return; }
      S.menu = null; const id = arg; S.wpend = null; S.wnew = id; S.first = id; S.focusNext = `[data-card="${id}"] [data-act="menu"]`; toast(`Approved ${WG[id].title}`); render();
      setTimeout(() => { S.first = null; render(); }, 900); return;
    }
    case 'wrun': {
      if (isDown()) { toast(OFFLINE, { err: true }); render(); return; }
      const id = arg; if (S.runs.has(id)) return; closeAll(); S.runs.add(id); S.focusNext = `[data-card="${id}"] [data-act="menu"]`; render();
      // a real run takes seconds: when it ends, leave focus and scroll where the owner is now
      setTimeout(() => { S.runs.delete(id); if (S.werr === id) S.werr = null; WG[id].at[TODAY] = '1:52 PM'; toast(`${WG[id].title} ran at 1:52 PM · ${wValue(WG[id], TODAY)}`); render(); }, 2500); return;
    }
    case 'wdecline': {
      if (isDown()) { toast(OFFLINE, { err: true }); render(); return; }
      const id = arg; const before = copyLay(S.lay); closeAll();
      for (const c of ['main', 'rail']) S.lay[c] = S.lay[c].filter(x => x !== id);
      S.wpend = null; S.undo.push({ label: 'Don’t run', lay: before, wpend: id });
      S.focusNext = '[data-act="menu"][data-arg="days-more"]';
      toast(`Removed ${WG[id].title}`, { undo: true, pushed: true }); render(); return;
    }
    case 'cmove': {
      const [id, how] = arg.split('|'); const before = copyLay(S.lay);
      if (moveCard(id, how)) { const where = S.lay.main.includes(id) ? COLN.main : COLN.rail; S.undo.push({ label: 'Move', lay: before }); toast(how === 'across' ? `Moved ${cardName(id)} to ${where}` : `Moved ${cardName(id)} ${how}`, { undo: true, pushed: true }); }
      S.menu = null; S.focusNext = `[data-card="${id}"] [data-act="menu"]`; render(); return;
    }
    case 'arr-on': closeAll(); S.arr = true; S.lift = null; S.arrFrom = copyLay(S.lay); S.focusNext = arg ? `[data-act="arr-lift"][data-arg="${arg}"]` : '.arr-h'; render(); return;
    case 'arr-done': {
      S.arr = false; S.lift = null; S.focusNext = '[data-act="menu"][data-arg="days-more"]';
      const from = S.arrFrom; S.arrFrom = null;
      if (from && JSON.stringify(from) !== JSON.stringify(S.lay)) { S.undo.push({ label: 'Arrange cards', lay: from }); toast('Layout saved', { undo: true, pushed: true }); }
      render(); return;
    }
    case 'arr-cancel': S.arr = false; S.lift = null; if (S.arrFrom) S.lay = S.arrFrom; S.arrFrom = null; S.focusNext = '[data-act="menu"][data-arg="days-more"]'; render(); return;
    case 'arr-reset': { S.lay = layFor('start', widgetsOn()); S.lift = null; S.focusNext = '.arr-h'; render(); return; }
    case 'arr-lift': {
      if (S.drag) return;
      if (S.lift === arg) { S.lift = null; S.liftFrom = null; } else { S.lift = arg; S.liftFrom = copyLay(S.lay); }
      S.focusNext = `[data-act="arr-lift"][data-arg="${arg}"]`; render(); return;
    }
    case 'undo': {
      const u = S.undo[S.undo.length - 1];
      if (u && u.lay) { S.undo.pop(); S.lay = u.lay; if (u.wpend) S.wpend = u.wpend; toast(`Undone: ${u.label}`); render(); return; }
      break;
    }
    case 'copy': toast(`Copied ${arg}`); render(); return;
  }
  return _run(act, arg, t);
};

const _onKey = onKey;
onKey = function (e) {
  const k = e.key, t = e.target;
  if ((e.metaKey || e.ctrlKey) && e.altKey && e.code === 'KeyA' && S.page === 'days' && S.dayView === 'day') { e.preventDefault(); return run(S.arr ? 'arr-done' : 'arr-on', ''); }
  // a lifted card: arrows move it, Space or Enter drops it, Esc puts it back
  if (S.arr && S.lift && t.dataset && t.dataset.act === 'arr-lift' && t.dataset.arg === S.lift) {
    const map = { ArrowUp: 'up', ArrowDown: 'down', ArrowLeft: 'across', ArrowRight: 'across' };
    if (map[k]) {
      const id = S.lift; const inMain = S.lay.main.includes(id);
      if ((k === 'ArrowLeft' && inMain) || (k === 'ArrowRight' && !inMain)) { e.preventDefault(); return; }
      moveCard(id, map[k], true); S.focusNext = `[data-act="arr-lift"][data-arg="${id}"]`; e.preventDefault(); render(); return;
    }
    if (k === 'Escape') { S.lay = S.liftFrom || S.lay; const id = S.lift; S.lift = null; S.liftFrom = null; S.focusNext = `[data-act="arr-lift"][data-arg="${id}"]`; e.preventDefault(); render(); return; }
  }
  if (S.arr && k === 'Escape' && !S.menu && !S.dlg && !S.overlay) { e.preventDefault(); return run('arr-cancel'); }
  // the 30-day line: ← → read a day, Home and End jump, ↩ opens that day
  if (t.dataset && t.dataset.wline) {
    const id = t.dataset.wline; const cur = S.wcur[id] == null ? 29 : S.wcur[id];
    const n = k === 'ArrowLeft' ? cur - 1 : k === 'ArrowRight' ? cur + 1 : k === 'Home' ? 0 : k === 'End' ? 29 : null;
    if (n != null) { S.wcur[id] = Math.max(0, Math.min(29, n)); e.preventDefault(); render(); return; }
    if (k === 'Enter') { const j = +t.dataset.start + cur; e.preventDefault(); if (j === 29) return go('past-day'); if (j === TODAY) return go('days'); toast(`Showing ${dayLbl(j)}`); render(); return; }
    if (k === 'Escape' && S.wcur[id] != null) { delete S.wcur[id]; e.preventDefault(); render(); return; }
  }
  if ((k === 'F10' && e.shiftKey) || k === 'ContextMenu') {
    const c = t.closest && t.closest('[data-card]');
    if (c && !t.closest('.row[data-ref]') && !S.arr) {
      e.preventDefault(); const id = c.dataset.card;
      if (WG[id]) { S.menu = { id: 'w:' + id, anchor: 'w:' + id, label: cardName(id) }; S.lastAnchor = S.menu.anchor; }
      else { const winEl = C.root.querySelector(`[data-screen="${S.screen}"] .win`); const wr = winEl.getBoundingClientRect(); const sc = wr.width / winEl.offsetWidth || 1; const r = c.getBoundingClientRect(); S.menu = { id: 'c:' + id, at: [(r.left - wr.left) / sc + 16, (r.top - wr.top) / sc + 32], label: cardName(id) }; S.lastAnchor = null; S.cardFocus = id; }
      render(); return;
    }
  }
  return _onKey(e);
};
const _onContext = onContext;
onContext = function (e) {
  const c = e.target.closest('[data-card]');
  if (!c || e.target.closest('.row[data-ref]') || S.arr) return _onContext(e);
  e.preventDefault();
  const sec = C.root.querySelector(`[data-screen="${S.screen}"]`); const winEl = sec.querySelector('.win');
  const wr = winEl.getBoundingClientRect(); const sc = wr.width / winEl.offsetWidth || 1; const id = c.dataset.card;
  S.menu = { id: (WG[id] ? 'w:' : 'c:') + id, at: [(e.clientX - wr.left) / sc, (e.clientY - wr.top) / sc], label: cardName(id) };
  S.lastAnchor = null; render();
};

// ── After each render: scroll a widget into view once, keep Approve off while the board is down ──
const _render = render;
render = function () {
  _render();
  if (!C) return;
  const sec = C.root.querySelector(`[data-screen="${S.screen}"]`); if (!sec) return;
  if (isDown()) sec.querySelectorAll('[data-act="wapprove"]').forEach(b => { b.setAttribute('aria-disabled', 'true'); b.classList.add('off'); b.title = 'The board is offline'; });
  if (S.scrollTo) {
    const el = sec.querySelector(`[data-card="${S.scrollTo}"]`), m = sec.querySelector('.main'); S.scrollTo = null;
    if (el && m) { const z = m.getBoundingClientRect().height / (m.offsetHeight || 1) || 1; const d = (el.getBoundingClientRect().bottom - m.getBoundingClientRect().bottom) / z; if (d > 0) m.scrollTop += d + 24; }
  }
};

// ── Pointer: hover the line, drag cards in Arrange mode ──
function lineAt(el, clientX) { const r = el.getBoundingClientRect(); return Math.max(0, Math.min(29, Math.round((clientX - r.left) / r.width * 29))); }
function onLineMove(e) {
  const el = e.target.closest && e.target.closest('[data-wline]'); if (!el) return;
  const id = el.dataset.wline; const i = lineAt(el, e.clientX); if (S.wcur[id] === i) return;
  S.wcur[id] = i; render();
}
function onLineOut(e) {
  const el = e.target.closest && e.target.closest('[data-wline]'); if (!el || (e.relatedTarget && el.contains(e.relatedTarget))) return;
  if (C.root.activeElement === el) return; delete S.wcur[el.dataset.wline]; render();
}
function onLineClick(e) {
  const el = e.target.closest && e.target.closest('[data-wline]'); if (!el) return;
  const j = +el.dataset.start + lineAt(el, e.clientX);
  if (j === 29 && S.day === TODAY) return go('past-day');
  if (j === TODAY) return go('days');
  toast(`Showing ${dayLbl(j)}`); render();
}
function onArrDown(e) {
  const h = e.target.closest && e.target.closest('.arr-h'); if (!h || e.button !== 0) return;
  const id = h.dataset.arg; const x0 = e.clientX, y0 = e.clientY; let on = false;
  const move = (ev) => {
    if (!on && Math.hypot(ev.clientX - x0, ev.clientY - y0) < 5) return;
    if (!on) { on = true; S.drag = true; S.liftFrom = copyLay(S.lay); S.lift = id; render(); }
    const under = C.root.elementFromPoint(ev.clientX, ev.clientY); const list = under && under.closest && under.closest('[data-arrlist]');
    if (!list) return;
    const col = list.dataset.arrlist; const items = [...list.querySelectorAll('.arr-i')].filter(li => li.dataset.arr !== id);
    let at = items.length; for (let i = 0; i < items.length; i++) { const r = items[i].getBoundingClientRect(); if (ev.clientY < r.top + r.height / 2) { at = i; break; } }
    const from = S.lay.main.includes(id) ? 'main' : 'rail';
    const cur = S.lay[from].indexOf(id);
    const target = S.lay[col].filter(x => x !== id);
    if (from === col && target.indexOf(items[at] ? items[at].dataset.arr : null) === cur) return;
    if (from === col && !items[at] && cur === S.lay[col].length - 1) return;
    S.lay[from].splice(cur, 1); S.lay[col].splice(items[at] ? S.lay[col].indexOf(items[at].dataset.arr) : S.lay[col].length, 0, id); render();
  };
  const up = () => {
    window.removeEventListener('pointermove', move); window.removeEventListener('pointerup', up);
    if (on) { S.lift = null; S.liftFrom = null; S.focusNext = `[data-act="arr-lift"][data-arg="${id}"]`; render(); setTimeout(() => { S.drag = false; }, 0); }
  };
  window.addEventListener('pointermove', move); window.addEventListener('pointerup', up);
}
const _setup = setup;
setup = function (c) {
  _setup(c);
  c.root.addEventListener('pointermove', onLineMove);
  c.root.addEventListener('pointerout', onLineOut);
  c.root.addEventListener('click', onLineClick);
  c.root.addEventListener('pointerdown', onArrDown);
};


// ── Release lines: a project's lines, each line's channels and builds, your work, lookups ──
// Channels in pipeline order. A line has one or more of them.
const CH = { nightly: 'Nightly beta', ea: 'Early access', official: 'Official' };
const CH_ORDER = ['nightly', 'ea', 'official'];
const NEXT_NIGHTLY = 'tonight at 2:00 AM';

// Builds by id. who: refs of your tasks in it; others: PRs by other people.
const B = {
  'n-1234': { ch: 'nightly', line: 'mobile', name: 'nightly 2026-12-03 (run 1234)', short: 'nightly run 1234', when: 'Today, 2:04 AM', changes: 6, yours: ['T821'], run: '1234', branch: 'main', commit: 'c41e9a0', since: 'n-1229' },
  'n-1229': { ch: 'nightly', line: 'mobile', name: 'nightly 2026-12-02 (run 1229)', short: 'nightly run 1229', when: 'Yesterday, 2:03 AM', failed: 'The build step failed: a signing profile expired. Its 4 changes went into run 1234.', inIt: [['#2280', 'Fix the onboarding skip button', 'Dana K.'], ['#2277', 'Larger tap targets on the cart', 'Lee M.'], ['#2276', 'Update the push SDK', 'Ravi P.'], ['#2272', 'Remove the old rating prompt', 'Sam O.']], run: '1229', branch: 'main', commit: '7d02b19' },
  'n-1225': { ch: 'nightly', line: 'mobile', name: 'nightly 2026-12-01 (run 1225)', short: 'nightly run 1225', when: 'Dec 1, 2:05 AM', changes: 5, yours: ['T812', 'T815', 'T818'], run: '1225', branch: 'main', commit: '19be3f4' },
  'n-1221': { ch: 'nightly', line: 'mobile', name: 'nightly 2026-11-30 (run 1221)', short: 'nightly run 1221', when: 'Nov 30, 2:04 AM', changes: 3, yours: [], run: '1221', branch: 'main', commit: 'a90c7d2' },
  'n-1213': { ch: 'nightly', line: 'mobile', name: 'nightly 2026-11-28 (run 1213)', short: 'nightly run 1213', when: 'Nov 28, 2:04 AM', changes: 4, yours: ['T809'], run: '1213', branch: 'main', commit: '5e21f08' },
  'ea-1.88-3': { ch: 'ea', line: 'mobile', name: '1.88 build 3', short: '1.88 build 3', when: 'Dec 2, 4:10 PM', changes: 12, yours: ['T812', 'T815', 'T818'], carried: ['T809'], tag: 'mobile_earlyaccess_1.88-build.3', branch: 'release/1.88', commit: '8f3c21a', run: '5521', since: 'ea-1.88-2', bits: ['offline_sync', 'new_paywall'] },
  'ea-1.88-2': { ch: 'ea', line: 'mobile', name: '1.88 build 2', short: '1.88 build 2', when: 'Nov 28, 3:30 PM', changes: 7, yours: ['T809'], tag: 'mobile_earlyaccess_1.88-build.2', branch: 'release/1.88', commit: '2b7e011', run: '5490', since: 'ea-1.88-1' },
  'ea-1.88-1': { ch: 'ea', line: 'mobile', name: '1.88 build 1', short: '1.88 build 1', when: 'Nov 25, 11:15 AM', changes: 11, yours: [], tag: 'mobile_earlyaccess_1.88-build.1', branch: 'release/1.88', commit: 'e0a4c55', run: '5462' },
  'ea-1.87-4': { ch: 'ea', line: 'mobile', name: '1.87 build 4', short: '1.87 build 4', when: 'Nov 19, 5:40 PM', changes: 4, yours: [], tag: 'mobile_earlyaccess_1.87-build.4', branch: 'release/1.87', commit: '33d9e70', run: '5418' },
  'of-1.87-rc1': { ch: 'official', line: 'mobile', name: '1.87 RC 1', short: '1.87 RC 1', pre: true, when: 'Dec 1, 11:30 AM', changes: 14, yours: ['T812', 'T809'], picked: { T812: 'cherry-picked to release/1.87' }, tag: 'mobile_production_1.87-RC.1', branch: 'release/1.87', commit: 'b6f1d93', run: '5507', since: 'of-1.86', bits: ['new_paywall'] },
  'of-1.86': { ch: 'official', line: 'mobile', name: '1.86', short: '1.86', when: 'Shipped Nov 18', changes: 22, yours: ['T806'], rcs: [['1.86 RC 1', 'Nov 12'], ['1.86 RC 2', 'Nov 15']], tag: 'mobile_production_1.86', branch: 'release/1.86', commit: 'f02ac19', run: '5401' },
  'of-1.85': { ch: 'official', line: 'mobile', name: '1.85', short: '1.85', when: 'Shipped Nov 4', changes: 18, yours: [], rcs: [['1.85 RC 1', 'Oct 31']], tag: 'mobile_production_1.85', branch: 'release/1.85', commit: '9c3b7e2', run: '5322' },
  'of-1.84': { ch: 'official', line: 'mobile', name: '1.84', short: '1.84', when: 'Shipped Oct 21', changes: 25, yours: [], rcs: [['1.84 RC 1', 'Oct 14'], ['1.84 RC 2', 'Oct 16'], ['1.84 RC 3', 'Oct 18']], tag: 'mobile_production_1.84', branch: 'release/1.84', commit: '0d1e6a4', run: '5250' },
  'd-2.75': { ch: 'official', line: 'desktop', name: '2.75', short: '2.75', when: 'Shipped Nov 30', changes: 9, yours: ['T806'], tag: 'desktop_v2.75.0', branch: 'main', commit: '71ac0b3', run: '5480' },
  'd-2.74': { ch: 'official', line: 'desktop', name: '2.74', short: '2.74', when: 'Shipped Nov 16', changes: 12, yours: [], tag: 'desktop_v2.74.0', branch: 'main', commit: '4e5d9a1', run: '5390' },
  'd-2.73.1': { ch: 'official', line: 'desktop', name: '2.73.1', short: '2.73.1', when: 'Shipped Nov 6', changes: 2, yours: [], tag: 'desktop_v2.73.1', branch: 'main', commit: 'c9a2f17', run: '5340' },
  'd-2.73': { ch: 'official', line: 'desktop', name: '2.73', short: '2.73', when: 'Shipped Oct 30', changes: 15, yours: [], tag: 'desktop_v2.73.0', branch: 'main', commit: 'aa04e68', run: '5301' },
  'd-2.72': { ch: 'official', line: 'desktop', name: '2.72', short: '2.72', when: 'Shipped Oct 14', changes: 11, yours: [], tag: 'desktop_v2.72.0', branch: 'main', commit: '6b38d0c', run: '5214' }
};
const LINES = {
  mobile: { project: 'studio', ch: ['nightly', 'ea', 'official'], builds: { nightly: ['n-1234', 'n-1229', 'n-1225', 'n-1221', 'n-1213'], ea: ['ea-1.88-3', 'ea-1.88-2', 'ea-1.88-1', 'ea-1.87-4'], official: ['of-1.87-rc1', 'of-1.86', 'of-1.85', 'of-1.84'] }, total: { nightly: 31, ea: 16, official: 13 }, unbuilt: [['T824', 'Cart badge count', true], ['#2279', 'Cart refactor · Lee M.'], ['#2296', 'Bump the analytics SDK · Ravi P.']] },
  desktop: { project: 'studio', ch: ['official'], builds: { official: ['d-2.75', 'd-2.74', 'd-2.73.1', 'd-2.73', 'd-2.72'] }, total: { official: 41 }, unbuilt: [] }
};
// Your tasks on these lines: where each one got to, per channel
const RT = {
  T821: { title: 'Sync conflict toast', key: 'MOB-430', merged: 'Dec 2, 6:12 PM', pr: '#2288', in: { mobile: { nightly: 'n-1234' } }, files: ['lib/sync/conflict_toast.dart'] },
  T812: { title: 'Retry the sync queue after a reconnect', key: 'MOB-412', merged: 'Nov 30, 3:12 PM', pr: '#2270', in: { mobile: { nightly: 'n-1225', ea: 'ea-1.88-3', official: 'of-1.87-rc1' } }, files: ['lib/sync/queue.dart', 'lib/sync/reconnect.dart', 'test/sync/queue_test.dart'] },
  T815: { title: 'Offline banner copy', key: 'MOB-418', merged: 'Nov 30, 5:40 PM', pr: '#2273', in: { mobile: { nightly: 'n-1225', ea: 'ea-1.88-3' } }, files: ['lib/offline/banner.dart'] },
  T818: { title: 'Crash on an empty cart', key: 'MOB-425', merged: 'Nov 30, 6:05 PM', pr: '#2275', keyMatch: true, in: { mobile: { nightly: 'n-1225', ea: 'ea-1.88-3' } }, files: ['lib/cart/cart_model.dart'] },
  T809: { title: 'Round paywall prices to the cent', key: 'MOB-401', merged: 'Nov 27, 1:20 PM', pr: '#2261', in: { mobile: { nightly: 'n-1213', ea: 'ea-1.88-2', official: 'of-1.87-rc1' } }, files: ['lib/paywall/price.dart'] },
  T806: { title: 'Settings screen spacing', key: 'MOB-397', merged: 'Nov 10, 10:02 AM', pr: '#2214', in: { mobile: { official: 'of-1.86' }, desktop: { official: 'd-2.75' } }, files: ['lib/settings/settings_page.dart'] },
  T824: { title: 'Cart badge count', key: 'MOB-433', merged: 'Today, 10:40 AM', pr: '#2297', in: {}, files: ['lib/cart/badge.dart'] }
};
const MINE_ORDER = ['T824', 'T821', 'T812', 'T815', 'T818', 'T809', 'T806'];
// Other people's PRs that changed files your tasks changed in the last 14 days
const OTHERS = [
  ['#2291', 'Tune the retry backoff', 'Dana K.', ['lib/sync/queue.dart'], ['T812'], 'Merged Dec 2', 'n-1234'],
  ['#2279', 'Cart refactor', 'Lee M.', ['lib/cart/cart_model.dart', 'lib/cart/badge.dart'], ['T818', 'T824'], 'Merged today, 9:15 AM', null],
  ['#2284', 'Paywall layout for tablets', 'Ravi P.', ['lib/paywall/price.dart'], ['T809'], 'Merged Nov 29', 'ea-1.88-3']
];
const OTHER_PRS = [['#2284', 'Paywall layout for tablets', 'Ravi P.'], ['#2280', 'Fix the onboarding skip button', 'Dana K.'], ['#2277', 'Larger tap targets on the cart', 'Lee M.'], ['#2276', 'Update the push SDK', 'Ravi P.'], ['#2272', 'Remove the old rating prompt', 'Sam O.'], ['#2269', 'Dark mode for receipts', 'Lee M.'], ['#2266', 'Crash reporting breadcrumbs', 'Dana K.'], ['#2263', 'Localize the paywall terms', 'Sam O.']];

Object.keys(RT).forEach(r => {
  TASKS[r] = T({ ref: r, title: RT[r].title, goal: null, project: 'studio', status: 'done', line: 'Merged ' + RT[r].merged, pr: RT[r].pr + ' merged' });
  PSTATUS[r] = ['done', 'Merged'];
  JIRA[r] = RT[r].key + ' · Done';
  PRN[r] = RT[r].pr;
});
Object.assign(PAGE_NAMES, { line: 'Release line', build: 'Build' });
CTX.push('relLine', 'relView', 'relCh', 'build', 'find');
Object.assign(S, { relLine: 'mobile', relView: 'builds', relCh: 'all', build: 'ea-1.88-3', find: null, since: 14 });

const furthest = (ref, line) => { const m = (RT[ref].in || {})[line] || {}; for (let i = CH_ORDER.length - 1; i >= 0; i--) if (m[CH_ORDER[i]]) return CH_ORDER[i]; return null; };
const trk = (ref, line) => { const m = (RT[ref].in || {})[line] || {}; const chs = LINES[line].ch; const on = chs.filter(c => m[c]); const t = chs.map(c => `${CH[c]} ${m[c] ? '✓' : '–'}`).join(' · '); return `<span class="trk" role="img" title="${t}" aria-label="${on.length ? 'Reached ' + on.map(c => CH[c]).join(', ') : 'In no build yet'}">${chs.map(c => `<i class="${m[c] ? 'on' : ''}"></i>`).join('')}</span>`; };
const shownCh = (line) => { const l = LINES[line]; return S.relCh === 'all' || !l.ch.includes(S.relCh) ? l.ch : [S.relCh]; };
const bBtn = (id, cls = '', label) => `<button class="cellb ${cls}" data-act="build" data-arg="${id}" data-ref="${id}"${label ? ` aria-label="${label}"` : ''}>${cls.includes('nock') ? '' : ic('done', 'i c-done')}<span>${B[id].short}</span></button>`;
const nYours = (b) => (b.yours || []).length;
const yoursTxt = (b) => nYours(b) ? ` · <span class="yours">${nYours(b)} yours</span>` : '';
const wbr = (t) => t.replace(/([_-])/g, '$1<wbr>');

// ── Overview: each project's lines, newest build per channel ──
pgReleases = function (ds) {
  if (ds === 'loading') return loadingCol('Releases');
  if (ds === 'empty') return `<div class="col"><div class="ph"><div class="t"><h1>Releases</h1></div></div><div class="empty">${ic('release', 'i var')}<b>No release lines yet</b><span class="var">Add one with <span class="mono">tb release line add &lt;project&gt; &lt;line&gt; --tags &lt;pattern&gt;</span>.</span></div></div>`;
  const cellTxt = (c, ids) => { const live = ids.find(id => !B[id].pre); const pre = ids[0] !== live && B[ids[0]].pre ? ids[0] : null; const b = B[pre ? live : ids[0]];
    return `<span>${b.failed ? b.short + ' · failed' : b.short}</span>${pre ? `<span class="var">${B[pre].short} · Prerelease</span>` : ''}`; };
  const lineRow = (ln) => { const l = LINES[ln]; const u = l.unbuilt; return `<li><button class="rel-ln" data-act="line" data-arg="${ln}"><b>${ln}</b><span class="rel-chs">${l.ch.map(c => `<span><span class="var">${CH[c]}</span>${cellTxt(c, l.builds[c])}</span>`).join('')}</span></button>${u.length ? `<button class="rel-un" data-act="line" data-arg="${ln}">${ic('working', 'i c-working')}<span><b>In no build yet</b> · ${u.length} changes</span><span class="var">next nightly ${NEXT_NIGHTLY}</span></button>` : ''}</li>`; };
  return `<div class="col"><div class="ph"><div class="t"><h1>Releases</h1><p class="sum">2 projects · 3 lines</p></div></div>
  <div class="rel-grid">
    <section class="card rel-c" aria-label="studio"><div class="grp-h"><h2>studio</h2><span class="grow"></span><span class="var">2 lines</span></div>
      <ul class="rel-lines">${lineRow('mobile')}${lineRow('desktop')}</ul></section>
    <section class="card rel-c" aria-label="webapp"><div class="grp-h"><h2>webapp</h2><span class="grow"></span><span class="var">1 line</span></div>
      <ul class="rel-lines"><li><button class="rel-ln" data-act="toast" data-arg="Showing webapp’s releases"><b>webapp</b><span class="rel-chs"><span><span class="var">Official</span><span>v2.8.0</span></span></span></button></li></ul></section>
  </div></div>`;
};

// ── One line: channels side by side, or your work on it ──
function lineHead(ln) {
  const l = LINES[ln];
  const chPick = l.ch.length > 1 ? `<button class="pick" data-act="menu" data-arg="rel-ch" aria-haspopup="menu" aria-label="Channels: ${S.relCh === 'all' ? 'all channels' : CH[S.relCh]}" title="Show one channel or all">${S.relCh === 'all' ? 'All channels' : CH[S.relCh]}${ic('down')}</button>` : '';
  const view = `<div class="seg" role="group" aria-label="View"><button aria-pressed="${S.relView === 'builds'}" data-act="rview" data-arg="builds">Builds</button><button aria-pressed="${S.relView === 'mine'}" data-act="rview" data-arg="mine">Your work</button></div>`;
  const last = l.ch.map(c => B[l.builds[c][0]]).filter(b => !b.failed)[0];
  return `<div class="lp-h"><div class="t"><button class="sw-back" data-act="go" data-arg="releases">${ic('back')}Releases</button>
    <h1><button class="h1-pick" data-act="menu" data-arg="rel-line" aria-haspopup="menu" aria-label="Line: ${ln}. Change line" title="Change line">${l.project} · ${ln}${ic('down')}</button></h1>
    <p class="sum">${l.ch.length === 1 ? CH[l.ch[0]] + ' only' : l.ch.length + ' channels'} · last build ${last.when.replace('Shipped ', '')}</p></div>
    <div class="acts">${view}${chPick}</div></div>`;
}
function pgLine(ds) {
  const ln = S.relLine; const l = LINES[ln];
  if (ds === 'loading') return `<div class="col lines lp">${lineHead(ln)}<div class="ch-grid" style="--n:${shownCh(ln).length}" aria-busy="true">${shownCh(ln).map(() => `<div>${sk(4, [70, 0])}</div>`).join('')}</div></div>`;
  if (ds === 'empty') return `<div class="col lines lp">${lineHead(ln)}<div class="empty">${ic('release', 'i var')}<b>No builds on ${ln} yet</b><span class="var">The first nightly runs ${NEXT_NIGHTLY}. Tags that match <span class="mono">mobile_earlyaccess_*</span> or <span class="mono">mobile_production_*</span> show up here as they’re pushed.</span></div></div>`;
  return `<div class="col lines lp">${lineHead(ln)}${S.relView === 'mine' ? mineView(ln) : buildsView(ln)}</div>`;
}
function unbuiltStrip(ln) {
  const u = LINES[ln].unbuilt; if (!u.length) return '';
  const open = !!S.open.unbuilt; const mine = u.filter(x => x[2]).length;
  return `<div class="unbuilt"><button data-act="expand" data-arg="unbuilt" aria-expanded="${open}">${ic('chev')}<span><b>In no build yet</b> · ${u.length} changes${mine ? ` · <span class="yours">${mine} yours</span>` : ''}</span><span class="grow"></span><span class="var">next nightly ${NEXT_NIGHTLY}</span></button>
  ${open ? `<ul>${u.map(([r, t, y]) => `<li>${y ? `<button class="lnk" data-act="open" data-arg="${r}">${r} ${t}</button>` : `<span class="mono">${r}</span> <span>${t}</span>`}</li>`).join('')}</ul>` : ''}</div>`;
}
function buildCard(id, top) {
  const b = B[id];
  const status = b.failed ? st('failed', 'Failed') : b.pre ? '<span class="tagq">Prerelease</span>' : '';
  return `<li><button class="bc${top ? ' top' : ''}" data-act="build" data-arg="${id}" data-ref="${id}" data-k="bc-${id}"><span class="nm"><b>${b.short !== b.name ? `<span class="nm-l">${b.name}</span><span class="nm-s">${b.short}</span>` : b.name}</b>${status}</span><span class="ml">${b.when}${b.failed ? ' · no build' : ` · ${b.changes} changes${yoursTxt(b)}`}</span></button></li>`;
}
function buildsView(ln) {
  const l = LINES[ln]; const chs = shownCh(ln);
  if (chs.length === 1) return unbuiltStrip(ln) + oneChannel(ln, chs[0]);
  return `${unbuiltStrip(ln)}<div class="ch-grid" style="--n:${chs.length}">${chs.map(c => `<section aria-label="${CH[c]}"><div class="ch-h"><h2>${CH[c]}</h2><span class="n">${l.total[c]}</span></div>
    <ul class="bl">${l.builds[c].map((id, i) => buildCard(id, i === 0)).join('')}</ul>
    <button class="btn plain ch-more wide" data-act="toast" data-arg="Showing ${l.total[c] - l.builds[c].length} earlier ${CH[c]} builds">Show ${l.total[c] - l.builds[c].length} earlier</button><button class="btn plain ch-more narrow" data-act="toast" data-arg="Showing ${l.total[c] - 2} earlier ${CH[c]} builds">Show ${l.total[c] - 2} earlier</button></section>`).join('')}</div>`;
}
function oneChannel(ln, c) {
  const l = LINES[ln]; const ids = l.builds[c];
  const month = (b) => /Dec|Today|Yesterday/.test(b.when) ? 'December 2026' : /Nov/.test(b.when) ? 'November 2026' : 'October 2026';
  const groups = []; ids.forEach(id => { const m = month(B[id]); let g = groups.find(x => x[0] === m); if (!g) groups.push(g = [m, []]); g[1].push(id); });
  return `<section aria-label="${CH[c]}">${l.ch.length > 1 ? '' : ''}${groups.map(([m, gs]) => `<div class="grp">${grpH(m, null)}<ul class="rows bl-rows">${gs.map(id => { const b = B[id]; return `<li class="row" data-ref="${id}"><div class="mid"><div class="ti"><button class="tt" data-act="build" data-arg="${id}" data-ref="${id}" data-k="row-${id}"><b>${b.name}</b></button>${b.pre ? '<span class="tagq">Prerelease</span>' : ''}</div><div class="meta">${b.failed ? st('failed', 'Failed · no build') : `<span>${b.changes} changes${yoursTxt(b)}</span>`}<span class="sep"></span><span class="mono">${b.tag || 'run ' + b.run}</span></div></div><div class="end"><span class="age">${b.when}</span></div></li>`; }).join('')}</ul></div>`).join('')}
  <div class="more-line"><button class="btn plain" data-act="toast" data-arg="Showing ${l.total[c] - ids.length} earlier builds">Show ${l.total[c] - ids.length} earlier</button></div></section>`;
}

// ── Your work: your tasks and the build each reached in every channel, then others' changes in your files ──
function mineView(ln) {
  const chs = shownCh(ln); const one = chs.length === 1 && LINES[ln].ch.length > 1 ? chs[0] : null;
  const all = MINE_ORDER.filter(r => r === 'T824' ? ln === 'mobile' : (RT[r].in || {})[ln]);
  const inCh = (r, c) => ((RT[r].in || {})[ln] || {})[c];
  const refs = one ? all.filter(r => inCh(r, one)) : all; const notIn = one ? all.filter(r => !inCh(r, one)) : [];
  const farTxt = (r) => { const f = furthest(r, ln); return f ? `${CH[f]} · ${B[inCh(r, f)].short}` : ''; };
  const cell = (r, c) => { const id = inCh(r, c); const far = furthest(r, ln) === c;
    if (id) return bBtn(id, far ? 'far' : '', `${CH[c]}: ${B[id].short}${far ? ', furthest' : ''}`) + (far && !one ? '<span class="far-l" aria-hidden="true">Furthest</span>' : '');
    if (!furthest(r, ln) && c === 'nightly') return `<span class="none">Next nightly, ${NEXT_NIGHTLY}</span>`;
    return `<span class="none" aria-label="Not yet">–</span>`; };
  const farCell = (r) => { const f = furthest(r, ln); return f ? `<button class="cellb far" data-act="build" data-arg="${inCh(r, f)}" data-ref="${inCh(r, f)}" aria-label="Furthest: ${farTxt(r)}">${ic('done', 'i c-done')}<span>${farTxt(r)}</span></button>` : `<span class="none">In no build yet</span>`; };
  const cols = one ? [CH[one], 'Furthest'] : chs.map(c => CH[c]);
  const trow = (r) => `<tr class="${S.panel === r ? 'sel' : ''}" data-ref="${r}"><td><button class="tt" data-act="open" data-arg="${r}" data-k="row-${r}">${RT[r].title}</button><div class="km"><span class="mono">${r}</span><span>${RT[r].key}</span><span>Merged ${RT[r].merged}</span></div></td>${one ? `<td>${cell(r, one)}</td><td>${furthest(r, ln) === one ? '<span class="none">This channel</span>' : farCell(r)}</td>` : chs.map(c => `<td>${cell(r, c)}</td>`).join('')}</tr>`;
  const tbl = `<table class="wk"><thead><tr><th scope="col">Task</th>${cols.map(c => `<th scope="col">${c}</th>`).join('')}</tr></thead><tbody>${refs.map(trow).join('')}</tbody></table>`;
  const lrow = (r) => { const f = furthest(r, ln); const m = (RT[r].in || {})[ln] || {};
    const here = one && m[one] && f !== one ? [`${CH[one]}: ${B[m[one]].short}`] : [];
    const also = one ? [] : chs.filter(c => c !== f && m[c]).map(c => B[m[c]].short);
    return row({ ref: r, title: RT[r].title, meta: [...here, f ? `${trk(r, ln)} Furthest: <b>${CH[f]} ${B[m[f]].short}</b>` : `In no build yet · next nightly ${NEXT_NIGHTLY}`, ...(also.length ? ['also ' + also.join(', ')] : [])], later: false, more: false }); };
  const list = `<ul class="rows wk-list">${refs.map(lrow).join('')}</ul>`;
  const open = !!S.open.notin;
  const rest = notIn.length ? `<div class="notin"><button class="btn plain" data-act="expand" data-arg="notin" aria-expanded="${open}">${ic('chev')}Not in ${CH[one].toLowerCase()} yet · ${notIn.length}</button>
    ${open ? `<ul class="rows">${notIn.map(r => { const f = furthest(r, ln); return row({ ref: r, title: RT[r].title, meta: [f ? `${trk(r, ln)} Furthest: <b>${farTxt(r)}</b>` : `In no build yet · next nightly ${NEXT_NIGHTLY}`], later: false, more: false }); }).join('')}</ul>` : ''}</div>` : '';
  const oth = OTHERS.filter(o => o[4].some(r => all.includes(r)));
  return `<section class="grp" aria-label="Your tasks">${grpH('Your tasks', all.length, `<span class="var">merged in the last 30 days</span>`)}${tbl}${list}${rest}
    <div class="more-line"><button class="btn plain" data-act="toast" data-arg="Showing 9 older tasks">Show 9 older</button></div></section>
  <section class="grp oth" aria-label="Others’ changes in your files">${grpH('Others’ changes in your files', oth.length, `<button class="pick pick-quiet" data-act="menu" data-arg="rel-since" aria-haspopup="menu" aria-label="Changed in the last ${S.since} days" title="How far back">Last ${S.since} days${ic('down')}</button>`)}
    <ul class="rows">${oth.map(([pr, t, who, files, mine, when, inB]) => `<li class="row" data-ref="${pr}"><div class="g">${ic('pr', 'i var')}</div><div class="mid"><div class="ti"><button class="tt" data-act="toast" data-arg="Opened PR ${pr} in the browser" data-k="row-${pr}">${t}</button><span class="ref">${pr}</span></div>
      <div class="meta"><span>${who}</span><span class="sep"></span><span class="file-m">${files.join(', ')}</span><span class="sep"></span><span>your ${mine.map(r => `<button class="lnk" data-act="open" data-arg="${r}">${r}</button>`).join(' and ')} changed ${files.length > 1 ? 'them' : 'it'}</span></div></div>
      <div class="end"><span class="age">${inB ? 'in ' + B[inB].short : 'in no build yet'}</span></div></li>`).join('')}</ul></section>`;
}

// ── A build: what's in it, where it came from, the bits on ──
function pgBuild(ds) {
  const id = S.build; const b = B[id]; const l = LINES[b.line];
  if (ds === 'loading') return loadingCol(b.name);
  const sib = l.builds[b.ch]; const i = sib.indexOf(id);
  const newer = sib[i - 1], older = sib[i + 1];
  const head = `<div class="lp-h"><div class="t"><button class="sw-back" data-act="line" data-arg="${b.line}">${ic('back')}${l.project} · ${b.line}</button>
    <h1>${b.name}${b.pre ? ' <span class="tagq">Prerelease</span>' : ''}</h1>
    <p class="sum">${CH[b.ch]} · ${b.when}${b.failed ? '' : ` · ${b.changes} changes`}</p></div>
    <div class="acts bnav"><button class="btn plain" data-act="build" data-arg="${older || ''}" ${older ? '' : 'aria-disabled="true"'} title="${older ? B[older].name : 'No older build'}">${ic('back')}Older</button><button class="btn plain" data-act="build" data-arg="${newer || ''}" ${newer ? '' : 'aria-disabled="true"'} title="${newer ? B[newer].name : 'This is the newest'}">Newer${ic('fwd')}</button>
    <button class="ib" data-act="menu" data-arg="build:${id}" aria-haspopup="menu" aria-label="More for ${b.name}" title="More">${ic('more')}</button></div></div>`;
  const facts = `<section aria-label="Where it came from"><h3 class="sub">Where it came from</h3><dl class="kv">${b.tag ? `<dt>Tag</dt><dd class="mono">${wbr(b.tag)}</dd>` : '<dt>Run</dt><dd>Scheduled, every night</dd>'}<dt>Branch</dt><dd class="mono">${b.branch}</dd><dt>Commit</dt><dd class="mono">${b.commit}</dd><dt>CI run</dt><dd><button class="lnk" data-act="toast" data-arg="Opened CI run ${b.run} in the browser">#${b.run}${ic('ext')}</button></dd></dl></section>`;
  const rcs = b.rcs ? `<section aria-label="Release candidates"><h3 class="sub">Shipped from</h3><ul class="rcs">${b.rcs.map(([n, d], k) => `<li><span>${n}</span><span class="grow"></span><span class="var">${d}${k === b.rcs.length - 1 ? ' · shipped' : ''}</span></li>`).join('')}</ul></section>` : '';
  const bits = b.bits ? `<section aria-label="Bits on"><h3 class="sub">Bits on</h3><ul class="bits">${b.bits.map(n => `<li>${n}</li>`).join('')}</ul></section>` : '';
  if (b.failed) return `<div class="col lines lp">${head}<div class="bp"><div><p class="err">${ic('failed')}${b.failed}</p><div class="btnrow"><button class="btn" data-act="toast" data-arg="Opened CI run ${b.run} in the browser">${ic('ext')}Open run ${b.run}</button><button class="btn plain" data-act="build" data-arg="n-1234">Go to run 1234</button></div>
    <section class="grp was" aria-label="Was in it">${grpH('Was in it', b.inIt.length, '<span class="var">None of yours</span>')}<ul class="rows">${b.inIt.map(([pr, t, who]) => `<li class="row" data-ref="${pr}"><div class="g">${ic('pr', 'i var')}</div><div class="mid"><div class="ti"><button class="tt" data-act="toast" data-arg="Opened PR ${pr} in the browser" data-k="row-${pr}">${t}</button><span class="ref">${pr}</span></div><div class="meta"><span>${who}</span></div></div><div class="end"></div></li>`).join('')}</ul></section></div><aside>${facts}</aside></div></div>`;
  const yours = b.yours || []; const carried = b.carried || [];
  const tRow = (r, carriedRow) => { const f = furthest(r, b.line); const m = RT[r].in[b.line]; const why = b.picked && b.picked[r] ? b.picked[r] : RT[r].keyMatch ? `matched by ${RT[r].key} in a commit` : '';
    return row({ ref: r, g: 'done', title: RT[r].title, meta: [RT[r].key, `${trk(r, b.line)} ${f === b.ch && m[f] === id ? 'Furthest: this build' : `Furthest: ${CH[f]} ${B[m[f]].short}`}`, ...(why ? [why] : []), ...(carriedRow ? ['first in ' + B[m[b.ch]].short] : [])], later: false, more: false }); };
  const others = OTHER_PRS.slice(0, Math.max(0, Math.min(5, b.changes - yours.length)));
  const nOthers = b.changes - yours.length - carried.length;
  return `<div class="col lines lp">${head}<div class="bp"><div>
    <section class="grp" aria-label="Your tasks in it">${grpH('Your tasks', yours.length, b.since ? `<span class="var">${yours.length} new since <button class="lnk" data-act="build" data-arg="${b.since}">${B[b.since].short}</button></span>` : '')}
      ${yours.length ? `<ul class="rows">${yours.map(r => tRow(r)).join('')}</ul>` : '<p class="var">None of your tasks are in this build.</p>'}${carried.length ? `<h3 class="also-h">Also in this build <span class="n">${carried.length}</span></h3><ul class="rows">${carried.map(r => tRow(r, true)).join('')}</ul>` : ''}</section>
    <section class="grp" aria-label="Other people’s changes">${grpH('Other people’s changes', nOthers)}
      <ul class="rows">${others.map(([pr, t, who]) => `<li class="row" data-ref="${pr}"><div class="g">${ic('pr', 'i var')}</div><div class="mid"><div class="ti"><button class="tt" data-act="toast" data-arg="Opened PR ${pr} in the browser" data-k="row-${pr}">${t}</button><span class="ref">${pr}</span></div><div class="meta"><span>${who}</span></div></div><div class="end"></div></li>`).join('')}</ul>
      ${nOthers > others.length ? `<div class="more-line"><button class="btn plain" data-act="toast" data-arg="Showing ${nOthers - others.length} more changes">Show ${nOthers - others.length} more</button></div>` : ''}</section>
  </div><aside>${bits}${rcs}${facts}</aside></div></div>`;
}

// ── Task panel: the Story tab leads with the task's builds ──
const _storyTab = storyTab;
storyTab = function (ref) {
  if (!RT[ref]) return _storyTab(ref);
  const t = RT[ref]; const lines = Object.keys(t.in);
  const builds = lines.length ? lines.map(ln => { const m = t.in[ln]; const f = furthest(ref, ln);
    return `<div class="pb-line"><h4>${LINES[ln].project} · ${ln}</h4>${LINES[ln].ch.map(c => `<div class="pb-row">${m[c] ? ic('done', 'i c-done') : ic('planned', 'i var')}<span class="ch">${CH[c]}</span>${m[c] ? bBtn(m[c], 'nock' + (c === f ? ' far' : '')) + (c === f ? '<span class="far-l">Furthest</span>' : '') : '<span class="none">Not yet</span>'}</div>`).join('')}</div>`; }).join('')
    : `<p class="var">In no build yet. The next nightly runs ${NEXT_NIGHTLY}.</p>`;
  const oth = OTHERS.filter(o => o[4].includes(ref));
  return `<section aria-label="Builds"><h3 class="sub">Builds</h3><div class="pb">${builds}</div></section>
  <section aria-label="Files it changed"><h3 class="sub">Files it changed</h3><ul class="files-l">${t.files.map(f => `<li>${f}</li>`).join('')}</ul></section>
  ${oth.length ? `<section aria-label="Changed since by others"><h3 class="sub">Changed since by others</h3><ul class="files-l">${oth.map(([pr, tt, who, files]) => `<li><button class="lnk" data-act="toast" data-arg="Opened PR ${pr} in the browser">${pr}</button>&nbsp;<span class="var">${who} · ${files.filter(f => t.files.includes(f)).join(', ')}</span></li>`).join('')}</ul></section>` : ''}
  <section aria-label="Pull request"><h3 class="sub">Pull request</h3><p><button class="lnk" data-act="toast" data-arg="Opened PR ${t.pr} in the browser">PR ${t.pr}</button> <span class="var">· merged ${t.merged}</span></p></section>`;
};

// ── Lookups in Search: which builds have a task, what's in a build ──
const _palette = palette;
palette = function () {
  if (!S.find) return _palette();
  const q = S.find; let i = 0;
  const opt = (inner, act, arg, cls = '') => `<div role="option" id="pal-${i}" aria-selected="${i++ === 0}" data-act="${act}" data-arg="${arg}" class="${cls}">${inner}</div>`;
  let res = '';
  if (/^MOB-/.test(q)) {
    const r = 'T812'; const m = RT[r].in.mobile; const f = furthest(r, 'mobile');
    res = `<h3>Task</h3>${opt(`${glyph('done')}<span class="ref">${r}</span><span class="pal-2"><span>${RT[r].title}</span><span class="lbl-s">${RT[r].key} · furthest on mobile: ${CH[f]} ${B[m[f]].short}</span></span><span class="lbl-s">studio</span>`, 'open', r)}
      <h3>Builds with ${q}</h3>${CH_ORDER.filter(c => m[c]).reverse().map(c => opt(`${ic('release', 'i var')}<span class="pal-2"><span>${B[m[c]].name}</span><span class="lbl-s">mobile · ${CH[c]} · ${B[m[c]].when}</span></span><span class="lbl-s">studio</span>`, 'build', m[c], 'b')).join('')}`;
  } else {
    res = `<h3>Builds</h3>${['ea-1.88-3', 'ea-1.88-2', 'ea-1.88-1'].map(id => opt(`${ic('release', 'i var')}<span class="pal-2"><span>${B[id].name}</span><span class="lbl-s">mobile · ${CH[B[id].ch]} · ${B[id].when} · ${B[id].changes} changes${nYours(B[id]) ? `, ${nYours(B[id])} yours` : ''}</span></span><span class="lbl-s">studio</span>`, 'build', id, 'b')).join('')}`;
  }
  return `<div class="pal" role="dialog" aria-label="Search" data-k="pal">
  <div class="pal-in">${ic('search')}<input type="search" value="${esc(q)}" aria-label="Search tasks, builds, goals, issues and ideas" role="combobox" aria-expanded="true" aria-controls="pal-list" aria-activedescendant="pal-0"><span class="chip">All projects</span></div>
  <div class="pal-r" role="listbox" id="pal-list" aria-label="Results">${res}</div>
  <div class="pal-f"><span><span class="kbd">↑↓</span> move</span><span><span class="kbd">↩</span> open</span><span><span class="kbd">esc</span> close</span></div>
</div>`;
};

// ── Menus ──
const _menuHtml = menuHtml;
menuHtml = function (m) {
  const radio = (on, label, act, arg, k) => `<button role="menuitemradio" aria-checked="${on}" data-act="${act}" data-arg="${arg}">${on ? ic('check') : '<span class="i"></span>'}<span class="lbl">${label}</span>${k ? `<span class="k">${k}</span>` : ''}</button>`;
  let items = null;
  if (m.id === 'rel-ch') { const l = LINES[S.relLine]; items = `<h3>Channels</h3>${radio(S.relCh === 'all', 'All channels', 'rch', 'all')}<hr>${l.ch.map(c => radio(S.relCh === c, CH[c], 'rch', c, String(l.total[c]))).join('')}`; }
  else if (m.id === 'rel-line') items = `<h3>studio</h3>${Object.keys(LINES).map(ln => radio(S.relLine === ln, ln, 'line', ln, LINES[ln].ch.length === 1 ? CH[LINES[ln].ch[0]] + ' only' : LINES[ln].ch.length + ' channels')).join('')}`;
  else if (m.id === 'rel-since') items = `<h3>Changed in the last</h3>${[7, 14, 30].map(d => radio(S.since === d, d + ' days', 'since', d)).join('')}`;
  else if (m.id.startsWith('build:')) { const id = m.id.slice(6); const b = B[id]; items = `${MI('Open', 'build', id, '↩')}${b.tag ? MI('Copy the tag', 'copy', b.tag) : ''}${MI('Copy the name', 'copy', b.name)}${MI('Open the CI run', 'toast', `Opened CI run ${b.run} in the browser`)}`; }
  if (items == null) return _menuHtml(m);
  return `<div class="menu" role="menu" aria-label="${m.label || 'Menu'}" data-k="menu">${items}</div>`;
};
const _onContext = onContext;
onContext = function (e) {
  const c = e.target.closest('[data-act="build"][data-ref]');
  if (!c) return _onContext(e);
  e.preventDefault();
  const sec = C.root.querySelector(`[data-screen="${S.screen}"]`); const winEl = sec.querySelector('.win');
  const wr = winEl.getBoundingClientRect(); const sc = wr.width / winEl.offsetWidth || 1;
  S.menu = { id: 'build:' + c.dataset.ref, at: [(e.clientX - wr.left) / sc, (e.clientY - wr.top) / sc], label: B[c.dataset.ref].name, ret: retSel(c) };
  S.lastAnchor = null; render();
};

const retSel = (c) => { if (c.dataset.k) return `[data-k="${c.dataset.k}"]`; const r = c.closest('tr[data-ref], .row[data-ref]'); return (r ? `[data-ref="${r.dataset.ref}"] ` : '') + `[data-act="build"][data-arg="${c.dataset.arg}"]`; };
const _onKey = onKey;
onKey = function (e) {
  const k = e.key;
  if (k === 'Escape' && S.menu && S.menu.ret) { const r = S.menu.ret; S.menu = null; S.focusNext = r; e.preventDefault(); render(); return; }
  if ((k === 'F10' && e.shiftKey) || k === 'ContextMenu') {
    const c = e.target.closest && e.target.closest('[data-act="build"][data-ref]');
    if (c) { e.preventDefault(); const sec = C.root.querySelector(`[data-screen="${S.screen}"]`); const winEl = sec.querySelector('.win');
      const wr = winEl.getBoundingClientRect(); const cr = c.getBoundingClientRect(); const sc = wr.width / winEl.offsetWidth || 1;
      S.menu = { id: 'build:' + c.dataset.ref, at: [(cr.left - wr.left) / sc, (cr.bottom - wr.top) / sc], label: B[c.dataset.ref].name, ret: retSel(c), focusFirst: true };
      S.lastAnchor = null; render(); const first = sec.querySelector('.menu [role^="menuitem"]'); if (first) first.focus(); return; }
  }
  return _onKey(e);
};

// ── Wiring: pages, context from each screen, actions ──
const BUILD_SCREEN = { 'ea-1.88-3': 'build', 'of-1.87-rc1': 'build-rc', 'n-1229': 'build-failed' };
const _defaults = defaults;
defaults = function (screen) {
  const d = _defaults(screen); const sec = C.root.querySelector(`[data-screen="${screen}"]`); const x = sec ? sec.dataset : {};
  return Object.assign(d, { relLine: x.line || 'mobile', relView: x.rview || 'builds', relCh: x.ch || 'all', build: x.build || 'ea-1.88-3', find: x.find || null });
};
const _page = page;
page = function (ds) { return S.page === 'line' ? pgLine(ds) : S.page === 'build' ? pgBuild(ds) : _page(ds); };
const _sidebar = sidebar;
sidebar = function (ds) { const p = S.page; if (p === 'line' || p === 'build') S.page = 'releases'; const h = _sidebar(ds); S.page = p; return h; };
const _run = run;
run = function (act, arg, t) {
  switch (act) {
    case 'go': if (!C.root.querySelector(`[data-screen="${arg}"]`)) { closeAll(); toast(`Showing ${PAGE_NAMES[arg] || arg}`); render(); return; } break;
    case 'line': { closeAll(); const ln = arg || S.relLine; const scr = ln === 'desktop' ? 'line-desktop' : S.relView === 'mine' && S.page === 'line' ? 'mine' : 'line';
      return go(scr, { page: 'line', relLine: ln, relView: scr === 'mine' ? 'mine' : 'builds', relCh: ln === S.relLine ? S.relCh : 'all', panel: null, find: null, overlay: null }); }
    case 'rview': S.relView = arg; S.focusNext = `[data-act="rview"][data-arg="${arg}"]`; render(); return;
    case 'rch': S.relCh = arg; S.menu = null; S.focusNext = '[data-act="menu"][data-arg="rel-ch"]'; render(); return;
    case 'since': S.since = +arg; S.menu = null; S.focusNext = '[data-act="menu"][data-arg="rel-since"]'; render(); return;
    case 'build': { if (!arg || !B[arg]) return; closeAll(); return go(BUILD_SCREEN[arg] || 'build', { page: 'build', build: arg, panel: null, find: null, overlay: null }); }
    case 'search': S.find = null; break;
  }
  return _run(act, arg, t);
};

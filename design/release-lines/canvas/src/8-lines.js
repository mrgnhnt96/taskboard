
// ── Release lines: a project's lines, each line's channels and builds, your work, lookups ──
// Channels in pipeline order. A line has one or more of them.
const CH = { nightly: 'Nightly beta', ea: 'Early access', official: 'Official' };
const CH_ORDER = ['nightly', 'ea', 'official'];
const NEXT_NIGHTLY = 'tonight at 2:00 AM';

// Builds by id. who: refs of your tasks in it; others: PRs by other people.
const B = {
  'n-1234': { ch: 'nightly', line: 'mobile', name: 'nightly 20261203.1', short: 'nightly 20261203.1', when: 'Today, 2:04 AM', changes: 6, yours: ['T821'], run: '1234', branch: 'main', commit: 'c41e9a0', since: 'n-1229' },
  'n-1229': { ch: 'nightly', line: 'mobile', name: 'nightly 20261202.1', short: 'nightly 20261202.1', when: 'Yesterday, 2:03 AM', failed: 'The build step failed: a signing profile expired. Its 4 changes went into nightly 20261203.1.', inIt: [['#2280', 'Fix the onboarding skip button', 'Dana K.'], ['#2277', 'Larger tap targets on the cart', 'Lee M.'], ['#2276', 'Update the push SDK', 'Ravi P.'], ['#2272', 'Remove the old rating prompt', 'Sam O.']], run: '1229', branch: 'main', commit: '7d02b19' },
  'n-1225': { ch: 'nightly', line: 'mobile', name: 'nightly 20261201.1', short: 'nightly 20261201.1', when: 'Dec 1, 2:05 AM', changes: 5, yours: ['T812', 'T815', 'T818'], run: '1225', branch: 'main', commit: '19be3f4' },
  'n-1221': { ch: 'nightly', line: 'mobile', name: 'nightly 20261130.1', short: 'nightly 20261130.1', when: 'Nov 30, 2:04 AM', changes: 3, yours: [], run: '1221', branch: 'main', commit: 'a90c7d2' },
  'n-1213': { ch: 'nightly', line: 'mobile', name: 'nightly 20261128.1', short: 'nightly 20261128.1', when: 'Nov 28, 2:04 AM', changes: 4, yours: ['T809'], run: '1213', branch: 'main', commit: '5e21f08' },
  'ea-1.88-3': { ch: 'ea', line: 'mobile', name: '1.88 build 3', short: '1.88 build 3', when: 'Dec 2, 4:10 PM', changes: 202, counts: { new: [38, 164], all: [412, 1826] }, yours: ['T812', 'T815', 'T818'], everything: ['T809'], tag: 'mobile_earlyaccess_1.88-build.3', branch: 'release/1.88', commit: '8f3c21a', run: '5521', since: 'ea-1.88-2', bits: ['offline_sync', 'new_paywall'] },
  'ea-1.88-2': { ch: 'ea', line: 'mobile', name: '1.88 build 2', short: '1.88 build 2', when: 'Nov 28, 3:30 PM', changes: 7, yours: ['T809'], tag: 'mobile_earlyaccess_1.88-build.2', branch: 'release/1.88', commit: '2b7e011', run: '5490', since: 'ea-1.88-1' },
  'ea-1.88-1': { ch: 'ea', line: 'mobile', name: '1.88 build 1', short: '1.88 build 1', when: 'Nov 25, 11:15 AM', changes: 11, yours: [], tag: 'mobile_earlyaccess_1.88-build.1', branch: 'release/1.88', commit: 'e0a4c55', run: '5462', since: 'ea-1.87-4' },
  'ea-1.87-4': { ch: 'ea', line: 'mobile', name: '1.87 build 4', short: '1.87 build 4', when: 'Dec 1, 10:05 AM', changes: 4, yours: ['T812'], picked: { T812: 'cherry-picked to release/1.87' }, tag: 'mobile_earlyaccess_1.87-build.4', branch: 'release/1.87', commit: 'b6f1d93', run: '5506', since: 'ea-1.87-3' },
  'ea-1.87-3': { ch: 'ea', line: 'mobile', name: '1.87 build 3', short: '1.87 build 3', when: 'Nov 21, 2:40 PM', changes: 6, yours: [], tag: 'mobile_earlyaccess_1.87-build.3', branch: 'release/1.87', commit: '3aa91c0', run: '5440' },
  'of-1.87-rc1': { ch: 'official', line: 'mobile', name: '1.87 RC 1', short: '1.87 RC 1', pre: true, when: 'Dec 1, 11:30 AM', changes: 14, yours: ['T812', 'T809'], counts: { new: [2, 12], all: [236, 1102] }, picked: { T812: 'cherry-picked to release/1.87' }, tag: 'mobile_production_1.87-RC.1', branch: 'release/1.87', commit: 'b6f1d93', run: '5507', since: 'of-1.86', bits: ['new_paywall'] },
  'of-1.86': { ch: 'official', line: 'mobile', name: '1.86', short: '1.86', when: 'Shipped Nov 18', changes: 22, yours: ['T806'], rcs: [['1.86 RC 1', 'Nov 12'], ['1.86 RC 2', 'Nov 15']], tag: 'mobile_production_1.86', branch: 'release/1.86', commit: 'f02ac19', run: '5401' },
  'of-1.85': { ch: 'official', line: 'mobile', name: '1.85', short: '1.85', when: 'Shipped Nov 4', changes: 18, yours: [], rcs: [['1.85 RC 1', 'Oct 31']], tag: 'mobile_production_1.85', branch: 'release/1.85', commit: '9c3b7e2', run: '5322' },
  'of-1.84': { ch: 'official', line: 'mobile', name: '1.84', short: '1.84', when: 'Shipped Oct 21', changes: 25, yours: [], rcs: [['1.84 RC 1', 'Oct 14'], ['1.84 RC 2', 'Oct 16'], ['1.84 RC 3', 'Oct 18']], tag: 'mobile_production_1.84', branch: 'release/1.84', commit: '0d1e6a4', run: '5250' },
  'ea-1.86-6': { ch: 'ea', line: 'mobile', name: '1.86 build 6', short: '1.86 build 6', when: 'Nov 14, 3:20 PM', changes: 9, yours: ['T806'], tag: 'mobile_earlyaccess_1.86-build.6', branch: 'release/1.86', commit: 'f02ac19', run: '5385' },
  'n-1172': { ch: 'nightly', line: 'mobile', name: 'nightly 20261111.1', short: 'nightly 20261111.1', when: 'Nov 11, 2:04 AM', changes: 7, yours: ['T806'], run: '1172', branch: 'main', commit: 'e7c2a10' },
  'd-2.75': { ch: 'official', line: 'desktop', name: '2.75', short: '2.75', when: 'Shipped Nov 30', changes: 9, yours: ['T806'], tag: 'desktop_v2.75.0', branch: 'main', commit: '71ac0b3', run: '5480' },
  'd-2.74': { ch: 'official', line: 'desktop', name: '2.74', short: '2.74', when: 'Shipped Nov 16', changes: 12, yours: [], tag: 'desktop_v2.74.0', branch: 'main', commit: '4e5d9a1', run: '5390' },
  'd-2.73.1': { ch: 'official', line: 'desktop', name: '2.73.1', short: '2.73.1', when: 'Shipped Nov 6', changes: 2, yours: [], tag: 'desktop_v2.73.1', branch: 'main', commit: 'c9a2f17', run: '5340' },
  'd-2.73': { ch: 'official', line: 'desktop', name: '2.73', short: '2.73', when: 'Shipped Oct 30', changes: 15, yours: [], tag: 'desktop_v2.73.0', branch: 'main', commit: 'aa04e68', run: '5301' },
  'd-2.72': { ch: 'official', line: 'desktop', name: '2.72', short: '2.72', when: 'Shipped Oct 14', changes: 11, yours: [], tag: 'desktop_v2.72.0', branch: 'main', commit: '6b38d0c', run: '5214' }
};
const LINES = {
  mobile: { project: 'studio', ch: ['nightly', 'ea', 'official'], builds: { nightly: ['n-1234', 'n-1229', 'n-1225', 'n-1221', 'n-1213'], ea: ['ea-1.88-3', 'ea-1.87-4', 'ea-1.88-2', 'ea-1.88-1'], official: ['of-1.87-rc1', 'of-1.86', 'of-1.85', 'of-1.84'] }, total: { nightly: 31, ea: 16, official: 13 }, unbuilt: [['T824', 'Cart badge count', true], ['#2279', 'Cart refactor · Lee M.'], ['#2296', 'Bump the analytics SDK · Ravi P.']] },
  desktop: { project: 'studio', ch: ['official'], builds: { official: ['d-2.75', 'd-2.74', 'd-2.73.1', 'd-2.73', 'd-2.72'] }, total: { official: 41 }, unbuilt: [] }
};
// Your tasks on these lines: where each one got to, per channel
const RT = {
  T821: { title: 'Sync conflict toast', key: 'MOB-430', merged: 'Dec 2, 6:12 PM', pr: '#2288', in: { mobile: { nightly: 'n-1234' } }, files: ['lib/sync/conflict_toast.dart'] },
  T812: { title: 'Retry the sync queue after a reconnect', key: 'MOB-412', merged: 'Nov 30, 3:12 PM', pr: '#2270', in: { mobile: { nightly: 'n-1225', ea: 'ea-1.87-4', official: 'of-1.87-rc1' } }, files: ['lib/sync/queue.dart', 'lib/sync/reconnect.dart', 'test/sync/queue_test.dart'] },
  T815: { title: 'Offline banner copy', key: 'MOB-418', merged: 'Nov 30, 5:40 PM', pr: '#2273', in: { mobile: { nightly: 'n-1225', ea: 'ea-1.88-3' } }, files: ['lib/offline/banner.dart'] },
  T818: { title: 'Crash on an empty cart', key: 'MOB-425', merged: 'Nov 30, 6:05 PM', pr: '#2275', keyMatch: true, in: { mobile: { nightly: 'n-1225', ea: 'ea-1.88-3' } }, files: ['lib/cart/cart_model.dart'] },
  T809: { title: 'Round paywall prices to the cent', key: 'MOB-401', merged: 'Nov 27, 1:20 PM', pr: '#2261', in: { mobile: { nightly: 'n-1213', ea: 'ea-1.88-2', official: 'of-1.87-rc1' } }, files: ['lib/paywall/price.dart'] },
  T806: { title: 'Settings screen spacing', key: 'MOB-397', merged: 'Nov 10, 10:02 AM', pr: '#2214', in: { mobile: { nightly: 'n-1172', ea: 'ea-1.86-6', official: 'of-1.86' }, desktop: { official: 'd-2.75' } }, files: ['lib/settings/settings_page.dart'] },
  T824: { title: 'Cart badge count', key: 'MOB-433', merged: 'Today, 10:40 AM', pr: '#2297', in: {}, files: ['lib/cart/badge.dart'] }
};
// The same commit under several tags: an early-access build promoted to an RC, an RC renamed when it ships
const PROMO = [[['ea', '1.87 build 4', 'Dec 1, 10:05 AM', 'ea-1.87-4'], ['official', '1.87 RC 1', 'Dec 1, 11:30 AM', 'of-1.87-rc1']], [['ea', '1.86 build 6', 'Nov 14', 'ea-1.86-6'], ['official', '1.86 RC 2', 'Nov 15'], ['official', '1.86', 'Shipped Nov 18', 'of-1.86']]];
PROMO.forEach(p => p.forEach(x => { if (x[3]) B[x[3]].promo = p; }));
B['of-1.86'].rcs = [['1.86 RC 1', 'Nov 12']];
// A build's lists run to hundreds of rows: your tasks are grouped by goal, other people's changes paged
const GOAL_OF = { T812: 'Offline sync', T815: 'Offline sync', T821: 'Offline sync', T818: 'Cart and checkout', T824: 'Cart and checkout', T809: 'New paywall', T806: 'Settings cleanup' };
const GEN = {
  'Offline sync': ['Queue writes while offline', 'Show the last synced time', 'Resolve edit conflicts on reconnect', 'Retry failed uploads with backoff', 'Sync settings across devices', 'Pause sync on low battery', 'Clear the queue after sign-out', 'Offline search for saved items', 'Sync progress in the status bar', 'Drop stale cache entries', 'Background sync on iOS', 'Limit sync to Wi-Fi'],
  'Cart and checkout': ['Apple Pay button sizing', 'Keep the cart after sign-in', 'Clearer promo code errors', 'Shipping estimate on the cart', 'Swipe to remove an item', 'Cart total rounding', 'Saved cards list', 'Checkout loading state'],
  'New paywall': ['Paywall trial copy', 'Annual plan badge', 'Restore purchases button', 'Track paywall dismissals', 'Price per week label', 'Paywall in dark mode', 'Intro offer eligibility', 'Paywall test flag'],
  'Settings cleanup': ['Group the notification settings', 'Move sign-out to the bottom', 'Search in settings', 'Version number in About'],
  'No goal': ['Bigger image cache', 'Fix a typo on the welcome screen', 'New app icons']
};
const GT = {}; let gn = 760;
Object.entries(GEN).forEach(([g, ts]) => ts.forEach(t => { const r = 'T' + gn; GT[r] = { title: t, key: 'MOB-' + (gn - 400), goal: g }; gn++; }));
Object.keys(GT).forEach(r => { TASKS[r] = T({ ref: r, title: GT[r].title, goal: null, project: 'studio', status: 'done', line: 'Merged Dec 1', pr: '#' + (1400 + +r.slice(1)) + ' merged' }); PSTATUS[r] = ['done', 'Merged']; JIRA[r] = GT[r].key + ' · Done'; PRN[r] = '#' + (1400 + +r.slice(1)); });
B['ea-1.88-3'].gen = Object.keys(GT);
// Everything in 1.88 build 3: your 412 tasks by goal
const ALL_GOALS = [['Offline sync', 61], ['New paywall', 48], ['Cart and checkout', 44], ['Push notifications', 39], ['Settings cleanup', 37], ['Accessibility pass', 33], ['Onboarding v2', 31], ['Crash fixes', 29], ['Tablet layouts', 27], ['Localization', 22], ['No goal', 41]];
// Other people's changes touching files your tasks changed lately, in 1.88 build 3
const TOUCH = { '#2287': ['lib/sync/queue.dart', 'T812'], '#2284': ['lib/paywall/price.dart', 'T809'], '#2283': ['lib/cart/cart_model.dart', 'T818'] };
const MORE_PRS = [['#2287', 'Sync queue metrics', 'Dana K.'], ['#2283', 'Cart model null safety', 'Lee M.'], ['#2260', 'Faster cold start', 'Ravi P.'], ['#2258', 'Analytics for share sheet', 'Sam O.'], ['#2257', 'Replace the date picker', 'Lee M.'], ['#2255', 'Fix the badge on iPad', 'Dana K.'], ['#2254', 'Retry image downloads', 'Ravi P.'], ['#2252', 'Trim the splash animation', 'Sam O.'], ['#2251', 'Haptics on add to cart', 'Lee M.'], ['#2249', 'Fix deep links from email', 'Dana K.'], ['#2248', 'Order history paging', 'Ravi P.'], ['#2246', 'Update the privacy labels', 'Sam O.'], ['#2245', 'Voice-over labels on tabs', 'Lee M.'], ['#2243', 'Fewer re-renders in the feed', 'Dana K.'], ['#2242', 'Remove unused fonts', 'Ravi P.'], ['#2240', 'Login with passkeys', 'Sam O.'], ['#2239', 'Bigger tap area on close', 'Lee M.'], ['#2237', 'Crash in the photo picker', 'Dana K.'], ['#2236', 'Cache the home feed', 'Ravi P.'], ['#2234', 'Translate the error toasts', 'Sam O.'], ['#2233', 'Smaller release build', 'Lee M.'], ['#2231', 'Rate limit the search box', 'Dana K.']];
const MERGED_ON = ['Dec 2', 'Dec 2', 'Dec 1', 'Dec 1', 'Nov 30', 'Nov 29'];
const MINE_ORDER = ['T824', 'T821', 'T812', 'T815', 'T818', 'T809', 'T806'];
// Other people's PRs that changed files your tasks changed in the last 14 days
const OTHERS = [
  ['#2291', 'Tune the retry backoff', 'Dana K.', ['lib/sync/queue.dart'], ['T812'], 'Merged Dec 2', 'n-1234'],
  ['#2279', 'Cart refactor', 'Lee M.', ['lib/cart/cart_model.dart', 'lib/cart/badge.dart'], ['T818', 'T824'], 'Merged today, 9:15 AM', null],
  ['#2284', 'Paywall layout for tablets', 'Ravi P.', ['lib/paywall/price.dart'], ['T809'], 'Merged Nov 29', 'ea-1.88-3']
];
const OTHER_PRS_A = [['#2284', 'Paywall layout for tablets', 'Ravi P.'], ['#2280', 'Fix the onboarding skip button', 'Dana K.'], ['#2277', 'Larger tap targets on the cart', 'Lee M.'], ['#2276', 'Update the push SDK', 'Ravi P.'], ['#2272', 'Remove the old rating prompt', 'Sam O.'], ['#2269', 'Dark mode for receipts', 'Lee M.'], ['#2266', 'Crash reporting breadcrumbs', 'Dana K.'], ['#2263', 'Localize the paywall terms', 'Sam O.']];
const OTHER_PRS = [...OTHER_PRS_A.slice(0, 1), ...MORE_PRS.slice(0, 2), ...OTHER_PRS_A.slice(1), ...MORE_PRS.slice(2)];

Object.keys(RT).forEach(r => {
  TASKS[r] = T({ ref: r, title: RT[r].title, goal: null, project: 'studio', status: 'done', line: 'Merged ' + RT[r].merged, pr: RT[r].pr + ' merged' });
  PSTATUS[r] = ['done', 'Merged'];
  JIRA[r] = RT[r].key + ' · Done';
  PRN[r] = RT[r].pr;
});
Object.assign(PAGE_NAMES, { line: 'Release line', build: 'Build' });
CTX.push('relLine', 'relView', 'relCh', 'build', 'find', 'bTab', 'bScope', 'bq', 'bTouch');
Object.assign(S, { relLine: 'mobile', relView: 'builds', relCh: 'all', build: 'ea-1.88-3', find: null, since: 14, bTab: 'yours', bScope: 'new', bq: '', bTouch: false });

const furthest = (ref, line) => { const m = (RT[ref].in || {})[line] || {}; for (let i = CH_ORDER.length - 1; i >= 0; i--) if (m[CH_ORDER[i]]) return CH_ORDER[i]; return null; };
const trk = (ref, line) => { const m = (RT[ref].in || {})[line] || {}; const chs = LINES[line].ch; const on = chs.filter(c => m[c]); const t = chs.map(c => `${CH[c]} ${m[c] ? '✓' : '–'}`).join(' · '); return `<span class="trk" role="img" title="${t}" aria-label="${on.length ? 'Reached ' + on.map(c => CH[c]).join(', ') : 'In no build yet'}">${chs.map(c => `<i class="${m[c] ? 'on' : ''}"></i>`).join('')}</span>`; };
const shownCh = (line) => { const l = LINES[line]; return S.relCh === 'all' || !l.ch.includes(S.relCh) ? l.ch : [S.relCh]; };
// Beside a channel label a nightly shows its bare number: "Nightly beta 20261203.1".
const bare = (id) => B[id].short.replace(/^nightly /, '');
const bBtn = (id, cls = '', label) => `<button class="cellb ${cls}" data-act="build" data-arg="${id}" data-ref="${id}"${label ? ` aria-label="${label}"` : ''}>${cls.includes('nock') ? '' : ic('done', 'i c-done')}<span>${bare(id)}</span></button>`;
const nYours = (b) => b.counts ? b.counts.new[0] : (b.yours || []).length;
const yoursTxt = (b) => nYours(b) ? ` · <span class="yours">${nYours(b)} of yours</span>` : '';
const wbr = (t) => t.replace(/([_-])/g, '$1<wbr>');

// ── Overview: each project's lines, newest build per channel ──
pgReleases = function (ds) {
  if (ds === 'loading') return loadingCol('Releases');
  if (ds === 'empty') return `<div class="col"><div class="ph"><div class="t"><h1>Releases</h1></div></div><div class="empty">${ic('release', 'i var')}<b>No release lines yet</b><span class="var">Add one with <span class="mono">tb release line add &lt;project&gt; &lt;line&gt; --tags &lt;pattern&gt;</span>.</span></div></div>`;
  const STAGES = ['un', ...CH_ORDER];
  const head = { un: 'In no build yet', ...CH };
  // the newest build in a channel; Official also names the release that is live when a prerelease is newer
  const cell = (ln, c) => {
    const l = LINES[ln];
    if (c === 'un') { const u = l.unbuilt; if (!l.ch.includes('nightly') && !u.length) return '<span class="none">None</span>'; const mine = u.filter(x => x[2]).length;
      return `<button class="cellb" data-act="line" data-arg="${ln}" aria-label="${ln}: ${u.length} changes in no build yet"><span>${u.length} changes</span></button><div class="km">${mine ? `<span class="yours">${mine} of yours</span>` : ''}<span>next nightly ${NEXT_NIGHTLY}</span></div>`; }
    if (!l.ch.includes(c)) return '<span class="none">Not used</span>';
    const ids = l.builds[c]; const b = B[ids[0]]; const live = b.pre ? ids.find(x => !B[x].pre) : null;
    return `${bBtn(ids[0], 'nock', `${ln}, ${CH[c]}: ${bare(ids[0])}`)}${b.pre ? ' <span class="tagq">Prerelease</span>' : ''}${b.failed ? ' ' + st('failed', 'Failed') : ''}
      <div class="km"><span>${b.when.replace('Shipped ', '')}</span>${nYours(b) ? `<span class="yours">${nYours(b)} of yours</span>` : ''}</div>${live ? `<div class="km"><span>Live: ${bBtn(live, 'nock')}</span></div>` : ''}`;
  };
  const PROJ = [['studio', ['mobile', 'desktop']], ['webapp', ['web']]];
  const lineName = (ln) => ln === 'web' ? `<button class="tt" data-act="toast" data-arg="Showing web’s releases" data-k="ov-web">web</button><div class="km"><span>Official only</span></div>`
    : `<button class="tt" data-act="line" data-arg="${ln}" data-k="ov-${ln}">${ln}</button><div class="km"><span>${LINES[ln].ch.length === 1 ? CH[LINES[ln].ch[0]] + ' only' : LINES[ln].ch.length + ' channels'}</span></div>`;
  const webCell = (c) => c === 'official' ? `<button class="cellb" data-act="toast" data-arg="Showing web v2.8.0"><span>v2.8.0</span></button><div class="km"><span>Nov 26</span></div>` : c === 'un' ? '<span class="none">None</span>' : '<span class="none">Not used</span>';
  const tbl = `<table class="wk ov"><thead><tr><th scope="col">Line</th>${STAGES.map(c => `<th scope="col">${head[c]}</th>`).join('')}</tr></thead>
    ${PROJ.map(([pj, lns]) => `<tbody><tr class="ov-pj"><th scope="colgroup" colspan="${STAGES.length + 1}">${pj}</th></tr>${lns.map(ln => `<tr data-ref="${ln}"><th scope="row">${lineName(ln)}</th>${STAGES.map(c => `<td>${ln === 'web' ? webCell(c) : cell(ln, c)}</td>`).join('')}</tr>`).join('')}</tbody>`).join('')}</table>`;
  // narrow panes: each line a block, its stages stacked
  const list = `<div class="ov-list">${PROJ.map(([pj, lns]) => `<section class="grp" aria-label="${pj}">${grpH(pj, null)}<ul class="rows">${lns.map(ln => `<li class="ov-l"><div>${lineName(ln)}</div><dl>${STAGES.filter(c => ln === 'web' ? ['un', 'official'].includes(c) && c === 'official' : c === 'un' ? LINES[ln].ch.includes('nightly') : LINES[ln].ch.includes(c)).map(c => `<dt>${head[c]}</dt><dd>${ln === 'web' ? webCell(c) : cell(ln, c)}</dd>`).join('')}</dl></li>`).join('')}</ul></section>`).join('')}</div>`;
  return `<div class="col lines lp"><div class="ph"><div class="t"><h1>Releases</h1><p class="sum">3 lines in 2 projects</p></div></div><div class="ov-w">${tbl}${list}</div></div>`;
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
  return `<div class="unbuilt"><button data-act="expand" data-arg="unbuilt" aria-expanded="${open}">${ic('chev')}<span><b>In no build yet</b> · ${u.length} changes${mine ? ` · <span class="yours">${mine} of yours</span>` : ''}</span><span class="grow"></span><span class="var">next nightly ${NEXT_NIGHTLY}</span></button>
  ${open ? `<ul>${u.map(([r, t, y]) => `<li>${y ? `<button class="lnk" data-act="open" data-arg="${r}">${r} ${t}</button>` : `<span class="mono">${r}</span> <span>${t}</span>`}</li>`).join('')}</ul>` : ''}</div>`;
}
// A build that was tagged again under another name: promoted to the next channel, or renamed when it shipped
function promoTxt(b, id) {
  if (!b.promo) return ''; const k = b.promo.findIndex(x => x[3] === id); const nx = b.promo[k + 1], pv = b.promo[k - 1];
  if (nx) return nx[0] !== b.ch ? `Promoted to ${nx[1]}` : `Shipped as ${nx[1]}`;
  if (pv) return pv[0] === b.ch ? `Was ${pv[1]}${b.promo[k - 2] ? ` · from ${b.promo[k - 2][1]}` : ''}` : `From ${pv[1]}`;
  return '';
}
function buildCard(id, top) {
  const b = B[id];
  const status = b.failed ? st('failed', 'Failed') : b.pre ? '<span class="tagq">Prerelease</span>' : '';
  return `<li><button class="bc${top ? ' top' : ''}" data-act="build" data-arg="${id}" data-ref="${id}" data-k="bc-${id}"><span class="nm"><b>${b.short !== b.name ? `<span class="nm-l">${b.name}</span><span class="nm-s">${b.short}</span>` : b.name}</b>${status}</span><span class="ml">${b.when}${b.failed ? ' · no build' : ` · ${fmtN(b.changes)} changes${yoursTxt(b)}`}</span>${promoTxt(b, id) ? `<span class="ml pm">${promoTxt(b, id)}</span>` : ''}</button></li>`;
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
  return `<section aria-label="${CH[c]}"><div class="bl-g">${groups.map(([m, gs]) => `<div class="grp">${grpH(m, null)}<ul class="rows bl-rows">${gs.map(id => { const b = B[id]; return `<li class="row" data-ref="${id}"><div class="mid"><div class="ti"><button class="tt" data-act="build" data-arg="${id}" data-ref="${id}" data-k="row-${id}"><b>${b.name}</b></button>${b.pre ? '<span class="tagq">Prerelease</span>' : ''}</div><div class="meta">${b.failed ? st('failed', 'Failed · no build') : `<span>${fmtN(b.changes)} changes${yoursTxt(b)}</span>`}${promoTxt(b, id) ? `<span class="sep"></span><span class="pm">${promoTxt(b, id)}</span>` : ''}<span class="sep"></span><span class="mono">${b.tag || 'run ' + b.run}</span></div></div><div class="end"><span class="age">${b.when}</span></div></li>`; }).join('')}</ul></div>`).join('')}</div>
  <div class="more-line"><button class="btn plain" data-act="toast" data-arg="Showing ${l.total[c] - ids.length} earlier builds">Show ${l.total[c] - ids.length} earlier</button></div></section>`;
}

// ── Your work: your tasks and the build each reached in every channel, then others' changes in your files ──
function mineView(ln) {
  const chs = shownCh(ln); const one = chs.length === 1 && LINES[ln].ch.length > 1 ? chs[0] : null;
  const all = MINE_ORDER.filter(r => r === 'T824' ? ln === 'mobile' : (RT[r].in || {})[ln]);
  const inCh = (r, c) => ((RT[r].in || {})[ln] || {})[c];
  const refs = one ? all.filter(r => inCh(r, one)) : all; const notIn = one ? all.filter(r => !inCh(r, one)) : [];
  const farTxt = (r) => { const f = furthest(r, ln); return f ? `${CH[f]} ${bare(inCh(r, f))}` : ''; };
  const cell = (r, c) => { const id = inCh(r, c); const far = furthest(r, ln) === c;
    if (id) return bBtn(id, far ? 'far' : '', `${CH[c]}: ${bare(id)}${far ? ', furthest' : ''}`) + (far && !one ? '<span class="far-l" aria-hidden="true">Furthest</span>' : '');
    if (!furthest(r, ln) && c === 'nightly') return `<span class="none">Next nightly, ${NEXT_NIGHTLY}</span>`;
    return `<span class="none" aria-label="Not yet">–</span>`; };
  const farCell = (r) => { const f = furthest(r, ln); return f ? `<button class="cellb far" data-act="build" data-arg="${inCh(r, f)}" data-ref="${inCh(r, f)}" aria-label="Furthest: ${farTxt(r)}">${ic('done', 'i c-done')}<span>${farTxt(r)}</span></button>` : `<span class="none">In no build yet</span>`; };
  const cols = one ? [CH[one], 'Furthest'] : chs.map(c => CH[c]);
  const trow = (r) => `<tr class="${S.panel === r ? 'sel' : ''}" data-ref="${r}"><td><button class="tt" data-act="open" data-arg="${r}" data-k="row-${r}">${RT[r].title}</button><div class="km"><span class="mono">${r}</span><span>${RT[r].key}</span><span>Merged ${RT[r].merged}</span></div></td>${one ? `<td>${cell(r, one)}</td><td>${furthest(r, ln) === one ? '<span class="none">This channel</span>' : farCell(r)}</td>` : chs.map(c => `<td>${cell(r, c)}</td>`).join('')}</tr>`;
  const tbl = `<table class="wk"><thead><tr><th scope="col">Task</th>${cols.map(c => `<th scope="col">${c}</th>`).join('')}</tr></thead><tbody>${refs.map(trow).join('')}</tbody></table>`;
  const lrow = (r) => { const f = furthest(r, ln); const m = (RT[r].in || {})[ln] || {};
    const here = one && m[one] && f !== one ? [`${CH[one]}: ${bare(m[one])}`] : [];
    const also = one ? [] : chs.filter(c => c !== f && m[c]).map(c => B[m[c]].short);
    return row({ ref: r, title: RT[r].title, meta: [...here, f ? `${trk(r, ln)} Furthest: <b>${CH[f]} ${bare(m[f])}</b>` : `In no build yet · next nightly ${NEXT_NIGHTLY}`, ...(also.length ? ['also ' + also.join(', ')] : [])], later: false, more: false }); };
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
  bDs = ds;
  const ver = (x) => x.ch === 'ea' ? x.name.split(' ')[0] : null;
  const vk = (x) => { const [a, c] = ver(x).split('.').map(Number); return a * 1e6 + c * 1e3 + parseInt(x.name.split(' ').pop()); };
  const sib = ver(b) ? Object.keys(B).filter(k => B[k].line === b.line && B[k].ch === 'ea').sort((x, y) => vk(B[y]) - vk(B[x])) : l.builds[b.ch]; const i = sib.indexOf(id);
  const newer = sib[i - 1], older = sib[i + 1];
  const head = `<div class="lp-h"><div class="t"><button class="sw-back" data-act="line" data-arg="${b.line}">${ic('back')}${l.project} · ${b.line}</button>
    <h1>${b.name}${b.pre ? ' <span class="tagq">Prerelease</span>' : ''}</h1>
    <p class="sum">${CH[b.ch]} · ${b.when}${b.failed ? '' : ` · ${fmtN(b.changes)} changes${b.since ? ` since ${B[b.since].short}` : ''}`}${b.promo && b.promo[0][3] !== id && b.promo[0][3] ? ` · same code as ${B[b.promo[0][3]].short}` : ''}</p></div>
    <div class="acts bnav"><button class="btn plain" data-act="build" data-arg="${older || ''}" ${older ? '' : 'aria-disabled="true"'} title="${older ? B[older].name : 'No older build'}">${ic('back')}Older</button><button class="btn plain" data-act="build" data-arg="${newer || ''}" ${newer ? '' : 'aria-disabled="true"'} title="${newer ? B[newer].name : 'This is the newest'}">Newer${ic('fwd')}</button>
    <button class="ib" data-act="menu" data-arg="build:${id}" aria-haspopup="menu" aria-label="More for ${b.name}" title="More">${ic('more')}</button></div></div>`;
  const facts = `<section aria-label="Where it came from"><h3 class="sub">Where it came from</h3><dl class="kv">${b.tag ? `<dt>Tag</dt><dd class="mono">${wbr(b.tag)}</dd>` : '<dt>Run</dt><dd>Scheduled, every night</dd>'}<dt>Branch</dt><dd class="mono">${b.branch}</dd><dt>Commit</dt><dd class="mono">${b.commit}</dd><dt>CI run</dt><dd><button class="lnk ext" data-act="toast" data-arg="Opened CI run ${b.run} in the browser"><span>#${b.run}</span>${ic('ext')}</button></dd></dl></section>`;
  const promo = b.promo ? `<section aria-label="Also released as"><h3 class="sub">Also released as</h3><ul class="rcs">${b.promo.filter(x => x[3] !== id).map(([c, n, d, pid]) => `<li><span>${pid ? `<button class="lnk" data-act="build" data-arg="${pid}">${n}</button>` : n}</span><span class="grow"></span><span class="var">${CH[c]} · ${d.replace('Shipped ', '')}</span></li>`).join('')}</ul></section>` : '';
  const rcs = b.rcs ? `<section aria-label="Release candidates"><h3 class="sub">${b.promo ? 'Earlier candidates' : 'Shipped from'}</h3><ul class="rcs">${b.rcs.map(([n, d], k) => `<li><span>${n}</span><span class="grow"></span><span class="var">${d}${k === b.rcs.length - 1 && !b.promo ? ' · shipped' : ''}</span></li>`).join('')}</ul></section>` : '';
  const bits = b.bits ? `<section aria-label="Bits on"><h3 class="sub">Bits on</h3><ul class="bits">${b.bits.map(n => `<li>${n}</li>`).join('')}</ul></section>` : '';
  if (b.failed) return `<div class="col lines lp">${head}<div class="bp"><div><p class="err">${ic('failed')}${b.failed}</p><div class="btnrow"><button class="btn" data-act="toast" data-arg="Opened CI run ${b.run} in the browser">${ic('ext')}Open run ${b.run}</button><button class="btn plain" data-act="build" data-arg="n-1234">Go to nightly 20261203.1</button></div>
    <section class="grp was" aria-label="Was in it">${grpH('Was in it', b.inIt.length, '<span class="var">None of yours</span>')}<ul class="rows">${b.inIt.map(([pr, t, who]) => `<li class="row" data-ref="${pr}"><div class="g">${ic('pr', 'i var')}</div><div class="mid"><div class="ti"><button class="tt" data-act="toast" data-arg="Opened PR ${pr} in the browser" data-k="row-${pr}">${t}</button><span class="ref">${pr}</span></div><div class="meta"><span>${who}</span></div></div><div class="end"></div></li>`).join('')}</ul></section></div><aside>${facts}</aside></div></div>`;
  return `<div class="col lines lp">${head}<div class="bp"><aside aria-label="Build facts"><button class="btn plain bf-t" data-act="expand" data-arg="bf:${id}" aria-expanded="${!!S.open['bf:' + id]}" aria-controls="bf-${id}">${ic('down')}<span>Build details</span><span class="var">${b.branch} · ${b.commit}${b.bits ? ` · ${b.bits.length} bits on` : ''}</span></button><div class="bf-b" id="bf-${id}" data-open="${!!S.open['bf:' + id]}">${bits}${promo}${rcs}${facts}</div></aside><div class="bp-m">${inBuild(b, id)}</div></div></div>`;
}

// What's in a build: one list at a time, scoped to what's new, filtered, grouped by goal, paged as you scroll
const fmtN = (n) => n.toLocaleString('en-US');
function bCounts(b) {
  const y = (b.yours || []).length + (b.gen || []).length; const o = Math.max(0, b.changes - y);
  return { new: b.counts ? b.counts.new : [y, o], all: b.counts ? b.counts.all : [y, o] };
}
function inBuild(b, id) {
  const sc = b.counts ? S.bScope : 'new'; const n = bCounts(b)[sc]; const q = (S.bq || '').trim().toLowerCase();
  const tab = (k, l, c, m) => `<button role="tab" id="bt-${k}" aria-selected="${S.bTab === k}" aria-controls="bpanel" tabindex="${S.bTab === k ? 0 : -1}" data-act="btab" data-arg="${k}">${l}<span class="n">${m == null ? fmtN(c) : bDs === 'down' ? fmtN(m) : `${fmtN(m)} of ${fmtN(c)}`}</span></button>`;
  const scope = b.counts ? `<button class="pick" data-act="menu" data-arg="b-scope" aria-haspopup="menu" aria-label="Changes: ${sc === 'new' ? 'new since ' + B[b.since].short : 'everything in it'}">${sc === 'new' ? `New since ${B[b.since].short}` : 'Everything in it'}${ic('down')}</button>`
    : b.since ? `<span class="var">New since <button class="lnk" data-act="build" data-arg="${b.since}">${B[b.since].short}</button></span>` : '';
  const pool = DAYS[id] ? OTHER_PRS : OTHER_PRS.slice(0, n[1]);
  const nTouch = pool.filter(x => TOUCH[x[0]]).length;
  const shownN = [q ? yMatch(b, sc, q).n : null, q || S.bTouch ? othersCount(b, sc, q, n[1]) : null];
  const touch = S.bTab === 'others' && nTouch ? `<button class="chip-t" aria-pressed="${!!S.bTouch}" data-act="btouch">${S.bTouch ? ic('check') : ''}Touches your files<span class="n">${nTouch}</span></button>` : '';
  const ph = 'Filter'; const phL = S.bTab === 'yours' ? 'Filter your tasks by title, key or goal' : 'Filter changes by title, author or file';
  const bar = `<div class="bl-anchor" aria-hidden="true"></div><div class="bl-bar"><div class="tabs" role="tablist" aria-label="In ${b.name}">${tab('yours', 'Your tasks', n[0], shownN[0])}${tab('others', 'Other people’s changes', n[1], shownN[1])}</div>
    <div class="bl-ctl">${scope}${touch}<span class="grow"></span><label class="bq">${ic('search')}<input class="in" type="search" data-k="bq" data-bq="1" placeholder="${ph}" aria-label="${phL}" value="${S.bq || ''}"></label></div></div>`;
  const yt = S.bTab === 'yours'; const tot = yt ? n[0] : n[1]; const noun = yt ? 'tasks' : 'changes'; const m = yt ? shownN[0] : shownN[1];
  const loaded = yt ? yMatch(b, sc, '').loaded : oRows(b, sc, n[1]).length;
  const st = !q ? '' : S.bqBusy ? `Searching ${fmtN(tot)} ${noun}…` : bDs === 'down' ? `Board offline · searched the ${fmtN(loaded)} loaded ${noun}, not all ${fmtN(tot)}` : `${fmtN(m)} of ${fmtN(tot)} ${noun} match “${S.bq.trim()}”`;
  const list = q && S.bqBusy ? `<ul class="rows" aria-busy="true">${sk(3, [48, 18])}</ul>` : yt ? yoursList(b, id, sc, q) : othersList(b, sc, q, n[1]);
  return `${bar}<p class="bq-st var" role="status">${st}</p><div id="bpanel" role="tabpanel" aria-labelledby="bt-${S.bTab}">${list}</div>`;
}
const noMatch = (q) => `<div class="nomatch"><span class="var">${bDs === 'down' ? `Nothing loaded matches “${q}”. The rest can be searched when the board is back.` : `Nothing here matches “${q}”.`}</span><button class="btn plain" data-act="bq-clear">Clear the filter</button></div>`;
let bDs = 'default';
const tail = (left, what = 'more') => !(left > 0) ? '' : bDs === 'down' ? `<p class="tail-off var">${fmtN(left)} ${what} load when the board is back.</p>`
  : `<ul class="rows" aria-busy="true"><li class="vh">Loading ${fmtN(left)} ${what}</li>${sk(2, [48, 18])}</ul>`;
// your tasks in the whole build, by goal (the daemon sends each goal's count; rows page in when a goal opens)
const spread = (n) => { let left = n; return ALL_GOALS.map(([g, c], i) => { const k = i === ALL_GOALS.length - 1 ? left : Math.min(left, Math.round(c * n / 412)); left -= k; return [g, k]; }).filter(x => x[1] > 0); };
function tRowOf(b, id, x) {
  const chs = LINES[b.line].ch;
    if (!x.real) return row({ ref: x.r, g: 'done', title: x.t, meta: [x.k, `<span class="trk" role="img" aria-label="Reached ${chs.filter(c => c !== 'official').map(c => CH[c]).join(', ')}" title="${chs.map(c => `${CH[c]} ${c === 'official' ? '–' : '✓'}`).join(' · ')}">${chs.map(c => `<i class="${c === 'official' ? '' : 'on'}"></i>`).join('')}</span>`], later: false, more: false });
    const r = x.r; const f = furthest(r, b.line); const m = RT[r].in[b.line]; const why = b.picked && b.picked[r] ? b.picked[r] : RT[r].keyMatch ? `matched by ${RT[r].key} in a commit` : '';
    return row({ ref: r, g: 'done', title: RT[r].title, meta: [RT[r].key, `${trk(r, b.line)}${f === b.ch && m[f] === id ? '' : `<span class="fz">Furthest: ${CH[f]} ${bare(m[f])}</span>`}`, ...(why ? [why] : []), ...(m[b.ch] !== id ? ['first in ' + B[m[b.ch]].short] : [])], later: false, more: false });
}
// The service filters the whole scope: a goal whose name matches brings its whole group, rows page in as it opens
function yMatch(b, sc, q) {
  const real = [...(b.yours || []), ...(sc === 'all' ? b.everything || [] : [])];
  const items = [...real.map(r => ({ r, t: RT[r].title, k: RT[r].key, g: GOAL_OF[r] || 'No goal', real: true })), ...(b.gen || []).map(r => ({ r, t: GT[r].title, k: GT[r].key, g: GT[r].goal }))];
  const order = sc === 'all' ? spread(bCounts(b).all[0]) : [...new Set(items.map(x => x.g))].map(g => [g, items.filter(x => x.g === g).length]);
  const groups = order.map(([g, total]) => {
    const all = items.filter(x => x.g === g); const whole = q && bDs !== 'down' && g.toLowerCase().includes(q);
    const rows = !q || whole ? all : all.filter(x => (x.t + ' ' + x.k + ' ' + x.r).toLowerCase().includes(q));
    return { g, rows, total: !q || whole ? total : rows.length };
  }).filter(x => x.total > 0);
  return { items, groups, n: groups.reduce((a, x) => a + x.total, 0), loaded: items.length };
}
function yoursList(b, id, sc, q) {
  const { items, groups } = yMatch(b, sc, q);
  if (!items.length && !b.gen) return '<p class="var nomatch">None of your tasks are in this build.</p>';
  if (!groups.length) return noMatch(S.bq.trim());
  const tRow = (x) => tRowOf(b, id, x);
  if (items.length <= 12 && sc === 'new') return `<ul class="rows">${groups.flatMap(x => x.rows).map(tRow).join('')}</ul>`;
  return groups.map(({ g, rows, total }) => {
    const key = `bg:${id}:${q ? 'q' : sc}:${g}`; const open = sc === 'all' && !q ? !!S.open[key] : !S.open[key];
    return `<section class="grp bg" aria-label="${g}"><div class="grp-h"><button class="btn plain fold" data-act="expand" data-arg="${key}" aria-expanded="${open}">${ic('down')}<span>${g}</span><span class="n">${fmtN(total)}</span></button></div>
      ${open ? `${rows.length ? `<ul class="rows">${rows.map(tRow).join('')}</ul>` : ''}${tail(total - rows.length)}` : ''}</section>`;
  }).join('');
}
// changes per merge day since the previous build (the service sends the day counts; rows page in)
const DAYS = { 'ea-1.88-3': [['Dec 2', 38], ['Dec 1', 41], ['Nov 30', 35], ['Nov 29', 27], ['Nov 28', 23]], 'of-1.87-rc1': [['Dec 1', 5], ['Nov 30', 4], ['Nov 29', 3]] };
const oRow = (x) => `<li class="row" data-ref="${x.pr}"><div class="g">${ic('pr', 'i var')}</div><div class="mid"><div class="ti"><button class="tt" data-act="toast" data-arg="Opened PR ${x.pr} in the browser" data-k="row-${x.pr}">${x.t}</button><span class="ref">${x.pr}</span></div><div class="meta"><span>${x.who}</span>${x.f ? `<span class="sep" aria-hidden="true"></span><span class="tf">${ic('file', 'i var')}<span class="mono">${x.f[0]}</span><span class="var">· also in your <button class="lnk" data-act="open" data-arg="${x.f[1]}">${x.f[1]}</button></span></span>` : ''}</div></div>${x.when ? `<div class="end"><span class="age">${x.when}</span></div>` : ''}</li>`;
const PAGE_D = 6;
function oDays(b, sc, total) {
  const days = DAYS[S.build]; const day0 = b.when.replace(/^(Shipped |Today|Yesterday)/, m => m === 'Today' ? 'Dec 3' : m === 'Yesterday' ? 'Dec 2' : '').split(',')[0];
  return days ? (sc === 'all' ? [...days, [`Before ${B[b.since].short}`, total - days.reduce((a, d) => a + d[1], 0)]] : days) : [[day0, Math.min(total, OTHER_PRS.length)]];
}
// the rows already loaded: the first page of each day (the service sends each day's count up front)
function oRows(b, sc, total) {
  const days = DAYS[S.build]; const pool = days ? OTHER_PRS : OTHER_PRS.slice(0, total); let k = 0; const rows = [];
  oDays(b, sc, total).forEach(([d, c], i, all) => { const open = !(sc === 'all' && i === all.length - 1 && days) || S.open[`dg:${S.build}:${d}`]; const cap = days ? Math.min(c, PAGE_D) : c;
    if (open) for (let j = 0; j < cap && k < pool.length; j++, k++) { const [pr, t, who] = pool[k]; rows.push({ pr, t, who, day: d, f: TOUCH[pr] }); } });
  return rows;
}
const oMatch = (x, q) => (!S.bTouch || x.f) && (!q || (x.pr + ' ' + x.t + ' ' + x.who + ' ' + (x.f ? x.f[0] : '')).toLowerCase().includes(q));
function othersCount(b, sc, q, total) {
  if (bDs === 'down') return oRows(b, sc, total).filter(x => oMatch(x, q)).length;
  const pool = DAYS[S.build] ? OTHER_PRS : OTHER_PRS.slice(0, total);
  return pool.filter(([pr, t, who]) => oMatch({ pr, t, who, f: TOUCH[pr] }, q)).length;
}
function othersList(b, sc, q, total) {
  const id = S.build; const days = DAYS[id];
  if (!(days ? OTHER_PRS : OTHER_PRS.slice(0, total)).length) return '<p class="var nomatch">Only your tasks are in this build.</p>';
  const dayList = oDays(b, sc, total);
  let rows = oRows(b, sc, total);
  const filtered = S.bTouch || q;
  if (filtered) rows = rows.filter(x => oMatch(x, q));
  if (!rows.length) return noMatch(S.bq.trim());
  if (filtered || !days) return `<ul class="rows oth-b">${rows.map(x => oRow({ ...x, when: days ? x.day : '' })).join('')}</ul>${filtered ? '' : tail(total - rows.length, 'changes')}`;
  return dayList.map(([d, c], i) => {
    const key = `dg:${id}:${d}`; const before = sc === 'all' && i === dayList.length - 1; const open = before ? !!S.open[key] : !S.open[key];
    const rs = rows.filter(x => x.day === d);
    return `<section class="grp bg dg" aria-label="${d}"><div class="grp-h"><button class="btn plain fold" data-act="expand" data-arg="${key}" aria-expanded="${open}">${ic('down')}<span>${d}</span><span class="n">${fmtN(c)}</span></button></div>${open ? `${rs.length ? `<ul class="rows oth-b">${rs.map(oRow).join('')}</ul>` : ''}${tail(c - rs.length, `from ${d.startsWith('Before') ? 'before ' + B[b.since].short : d}`)}` : ''}</section>`;
  }).join('');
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
    res = `<h3>Task</h3>${opt(`${glyph('done')}<span class="ref">${r}</span><span class="pal-2"><span>${RT[r].title}</span><span class="lbl-s">${RT[r].key} · furthest on mobile: ${CH[f]} ${bare(m[f])}</span></span><span class="lbl-s">studio</span>`, 'open', r)}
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
  else if (m.id === 'b-scope') { const b = B[S.build]; const n = bCounts(b); items = `<h3>Changes</h3>${radio(S.bScope === 'new', 'New since ' + B[b.since].short, 'bscope', 'new', fmtN(n.new[0] + n.new[1]))}${radio(S.bScope === 'all', 'Everything in it', 'bscope', 'all', fmtN(n.all[0] + n.all[1]))}`; }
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
const _setup = setup;
setup = function (c) {
  _setup(c);
  const ro = new ResizeObserver(es => es.forEach(e => { e.target.dataset.short = e.contentRect.height < 560 ? '1' : ''; }));
  c.root.querySelectorAll('[data-screen]').forEach(sec => ro.observe(sec));
  c.root.addEventListener('input', (e) => {
    if (!e.target.matches || !e.target.matches('[data-bq]')) return;
    const refocus = () => { const f = C.root.querySelector(`[data-screen="${S.screen}"] [data-bq]`); if (f) { f.focus({ preventScroll: true }); const n = f.value.length; f.setSelectionRange(n, n); } };
    S.bq = e.target.value; S.bqBusy = bDs !== 'down' && !!S.bq.trim(); render(); refocus();
    clearTimeout(window.__bqT); window.__bqT = setTimeout(() => { if (!S.bqBusy) return; S.bqBusy = false; render(); refocus(); }, 450);
  });
};
const _onKey = onKey;
onKey = function (e) {
  const k = e.key;
  if ((k === 'ArrowRight' || k === 'ArrowLeft') && e.target.dataset && e.target.dataset.act === 'btab') { e.preventDefault(); return run('btab', e.target.dataset.arg === 'yours' ? 'others' : 'yours'); }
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
  return Object.assign(d, { relLine: x.line || 'mobile', relView: x.rview || 'builds', relCh: x.ch || 'all', build: x.build || 'ea-1.88-3', find: x.find || null, bTab: x.btab || 'yours', bScope: 'new', bq: '', bTouch: false });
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
    case 'build': { if (!arg || !B[arg]) return; closeAll(); S.focusNext = '.lp-h h1'; return go(BUILD_SCREEN[arg] || 'build', { page: 'build', build: arg, panel: null, find: null, overlay: null, bTab: 'yours', bScope: 'new', bq: '', bTouch: false }); }
    case 'btab': { S.bTab = arg; S.bTouch = false; S.focusNext = `[data-act="btab"][data-arg="${arg}"]`; render();
      const sec = C.root.querySelector(`[data-screen="${S.screen}"]`); const m = sec && sec.querySelector('.main'); const a = m && m.querySelector('.bl-anchor');
      if (a) { const z = m.getBoundingClientRect().height / (m.offsetHeight || 1) || 1; const d = (a.getBoundingClientRect().top - m.getBoundingClientRect().top) / z; if (d < 0) m.scrollTop += d; } return; }
    case 'bscope': S.bScope = arg; S.menu = null; S.focusNext = '[data-act="menu"][data-arg="b-scope"]'; render(); return;
    case 'btouch': S.bTouch = !S.bTouch; S.focusNext = '[data-act="btouch"]'; render(); return;
    case 'bq-clear': S.bq = ''; S.focusNext = '[data-bq]'; render(); return;
    case 'search': S.find = null; break;
  }
  return _run(act, arg, t);
};

// ── Icons ──
const ICONS = {
  side: '<rect x="2" y="3" width="12" height="10" rx="2"/><path d="M6 3v10"/>',
  back: '<path d="M10 3.5L5.5 8l4.5 4.5"/>',
  fwd: '<path d="M6 3.5L10.5 8 6 12.5"/>',
  down: '<path d="M4 6l4 4 4-4"/>',
  search: '<circle cx="7" cy="7" r="4.25"/><path d="M10.2 10.2l3.3 3.3"/>',
  plus: '<path d="M8 3v10M3 8h10"/>',
  more: '<circle cx="3.5" cy="8" r=".9" fill="currentColor"/><circle cx="8" cy="8" r=".9" fill="currentColor"/><circle cx="12.5" cy="8" r=".9" fill="currentColor"/>',
  close: '<path d="M4.5 4.5l7 7M11.5 4.5l-7 7"/>',
  inbox: '<path d="M2.5 9.5l1.8-5.5h7.4l1.8 5.5V13h-11z"/><path d="M2.5 9.5H6l.8 1.5h2.4l.8-1.5h3.5"/>',
  goal: '<circle cx="8" cy="8" r="6"/><circle cx="8" cy="8" r="3"/><circle cx="8" cy="8" r=".7" fill="currentColor"/>',
  backlog: '<path d="M2.5 5.5L8 2.5l5.5 3L8 8.5z"/><path d="M2.5 8.5L8 11.5l5.5-3M2.5 11L8 14l5.5-3"/>',
  idea: '<path d="M6 12.3h4M6.6 14h2.8M8 2a4 4 0 0 0-2.5 7.1c.6.5 1 1.2 1 1.9h3c0-.7.4-1.4 1-1.9A4 4 0 0 0 8 2z"/>',
  project: '<path d="M2 4.5a1 1 0 0 1 1-1h3l1.5 1.5H13a1 1 0 0 1 1 1V12a1 1 0 0 1-1 1H3a1 1 0 0 1-1-1z"/>',
  days: '<rect x="2.5" y="3.5" width="11" height="10" rx="1.5"/><path d="M2.5 6.5h11M5.5 2v3M10.5 2v3"/>',
  release: '<path d="M2.5 2.5h5l6 6-5 5-6-6z"/><circle cx="5.5" cy="5.5" r=".9" fill="currentColor"/>',
  gear: '<circle cx="8" cy="8" r="2.2"/><path d="M8 1.8v1.7M8 12.5v1.7M1.8 8h1.7M12.5 8h1.7M3.6 3.6l1.2 1.2M11.2 11.2l1.2 1.2M3.6 12.4l1.2-1.2M11.2 4.8l1.2-1.2"/>',
  pulse: '<path d="M1.5 8.5h3l1.5-3.5 3 7 1.5-3.5h4"/>',
  gauge: '<path d="M2.5 11.5a5.5 5.5 0 1 1 11 0"/><path d="M8 11.5l2.6-3.4"/>',
  moon: '<path d="M13 9.6A5.5 5.5 0 1 1 6.4 3a4.4 4.4 0 0 0 6.6 6.6z"/>',
  check: '<path d="M3.5 8.5l3 3 6-6.5"/>',
  failed: '<circle cx="8" cy="8" r="6.25"/><path d="M5.9 5.9l4.2 4.2M10.1 5.9l-4.2 4.2"/>',
  needs: '<circle cx="8" cy="8" r="6.25"/><path d="M8 4.75v3.6M8 11v.25"/>',
  grip: '<circle cx="6" cy="4" r=".9" fill="currentColor" stroke="none"/><circle cx="10" cy="4" r=".9" fill="currentColor" stroke="none"/><circle cx="6" cy="8" r=".9" fill="currentColor" stroke="none"/><circle cx="10" cy="8" r=".9" fill="currentColor" stroke="none"/><circle cx="6" cy="12" r=".9" fill="currentColor" stroke="none"/><circle cx="10" cy="12" r=".9" fill="currentColor" stroke="none"/>',
  corner: '<path d="M14 6L6 14M14 10.5L10.5 14" stroke-width="1.6"/>',
  layout: '<rect x="2" y="2.5" width="7" height="6" rx="1"/><rect x="10.5" y="2.5" width="3.5" height="11" rx="1"/><rect x="2" y="10" width="7" height="3.5" rx="1"/>'
};
const ic = (n, cls = 'i', label) => `<svg class="${cls}" viewBox="0 0 16 16" ${label ? `role="img" aria-label="${label}"` : 'aria-hidden="true"'}>${ICONS[n] || ''}</svg>`;
const esc = (v) => String(v).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');

// ── Card types: what each shows, and its smallest and largest size (columns × rows on the 12-column grid) ──
const TYPES = {
  number: { name: 'number', min: [3, 2], max: [8, 8], presets: { Small: [3, 2], Medium: [4, 3], Large: [6, 6], Wide: [8, 4] } },
  line: { name: 'line', min: [3, 3], max: [12, 8], presets: { Small: [3, 3], Medium: [4, 4], Large: [6, 6], Wide: [8, 4] } },
  bars: { name: 'bars', min: [3, 3], max: [12, 10], presets: { Small: [3, 3], Medium: [4, 5], Large: [6, 7], Wide: [8, 4] } },
  list: { name: 'list', min: [3, 3], max: [12, 12], presets: { Small: [3, 3], Medium: [4, 5], Large: [6, 8], Wide: [8, 5] } },
  week: { name: 'Agent time', min: [4, 4], max: [12, 6], presets: { Small: [4, 4], Medium: [6, 5], Large: [8, 6], Wide: [12, 4] } },
  timeline: { name: 'Timeline', min: [6, 5], max: [12, 14], presets: { Small: [6, 5], Medium: [8, 7], Large: [12, 9], Wide: [12, 6] } }
};

// ── Sample data: today, Mon Dec 14 ──
const PRS = [
  ['#1340', 'Stop showing an old dropped cut once a later release goes out', 'webapp · merged 11:12 AM'],
  ['#1339', 'Keep the header and Plan review inside the waves column', 'webapp · merged 10:48 AM'],
  ['#1337', 'Design approval with notes', 'api · merged 10:02 AM'],
  ['#1336', 'Retry webhook delivery with backoff', 'api · in review'],
  ['#1335', 'Cache session lookups', 'api · merged 9:40 AM'],
  ['#1333', 'Passkey registration on the settings page', 'webapp · changes asked'],
  ['#1331', 'Key usage counters', 'api · merged 9:15 AM'],
  ['#1330', 'Trace the sign-in path', 'webapp · in review'],
  ['#1328', 'Rate-limit password reset emails', 'api · merged 8:58 AM'],
  ['#1327', 'Show the release line on Days', 'webapp · merged 8:31 AM'],
  ['#1325', 'Fix flaky upload test', 'webapp · in review'],
  ['#1324', 'Paginate the backlog API', 'api · merged 8:05 AM'],
  ['#1322', 'Dark mode for the review page', 'webapp · changes asked'],
  ['#1321', 'Bump GPUI', 'taskboard · merged 7:52 AM'],
  ['#1320', 'Drop the old layout pref', 'taskboard · in review']
];
const FINISHED = [
  ['T4159', 'Fix goal header clipping', 'webapp · 1 h 10 m'], ['T4160', 'Release status drops old cuts', 'taskboard · 48 m'],
  ['T4152', 'Design approval with notes', 'api · 2 h 5 m'], ['T4149', 'Cache session lookups', 'api · 2 h 10 m'],
  ['T4147', 'Key usage counters', 'api · 1 h 35 m'], ['T4144', 'Passkey registration', 'webapp · 1 h 15 m'],
  ['T4141', 'Trace the sign-in path', 'webapp · 48 m'], ['T4138', 'Rate-limit reset emails', 'api · 52 m'],
  ['T4135', 'Release line on Days', 'webapp · 1 h 20 m'], ['T4131', 'Paginate backlog API', 'api · 40 m'],
  ['T4129', 'Fix flaky upload test', 'webapp · 35 m'], ['T4127', 'Dark review page', 'webapp · 1 h 5 m'],
  ['T4124', 'Bump GPUI', 'taskboard · 22 m'], ['T4120', 'Drop the old layout pref', 'taskboard · 30 m']
];
const TOOK = [['T4149 Cache session lookups', 100, '2 h 10 m'], ['T4152 Design approval with notes', 96, '2 h 5 m'], ['T4147 Key usage counters', 73, '1 h 35 m'], ['T4135 Release line on Days', 62, '1 h 20 m'], ['T4144 Passkey registration', 58, '1 h 15 m'], ['T4159 Fix goal header clipping', 54, '1 h 10 m'], ['T4127 Dark review page', 50, '1 h 5 m'], ['T4138 Rate-limit reset emails', 40, '52 m']];
const NOTABLE = [['T4149', 'took 2.1× its estimate', 'api · Cache session lookups'], ['T4152', 'waited 40 m on your answer', 'api · Design approval'], ['#1333', 'changes asked twice', 'webapp · Passkey registration'], ['G341', 'three fixes merged', 'Taskboard app fixes'], ['T4131', 'finished in half its estimate', 'api · Paginate backlog API']];
const WAITS = [['T4169', 'Arrange cards on Days', 'design · 12 m'], ['T4152', 'Design approval with notes', 'answered · 40 m'], ['B2011', 'Flaky upload test', 'backlog · 6 m'], ['T4137', 'Pick a reviewer', 'answered · 4 m']];
const SPLIT = [['webapp', 100, '3 h 10 m'], ['api', 66, '2 h 5 m'], ['taskboard', 45, '1 h 25 m']];
const WEEK = [['Mon', 6.6, true], ['Tue', 6.8], ['Wed', 4.1], ['Thu', 7.3], ['Fri', 6.0], ['Sat', 1.2], ['Sun', 0]];
const LANES = [['webapp', [[2, 18], [24, 41, 1], [50, 77]]], ['api', [[0, 22], [30, 58], [64, 70, 1]]], ['taskboard', [[10, 26], [44, 60]]], ['midna', [[6, 14], [70, 88]]], ['docs', [[36, 48]]], ['infra', [[12, 20], [80, 92]]], ['mobile', [[55, 68]]]];
const LINE14 = [512, 540, 528, 566, 571, 590, 580, 602, 598, 611, 620, 615, 630, 639];
const LINE30 = [72, 75, 70, 74, 78, 77, 80, 76, 79, 81, 83, 80, 78, 82, 84, 85, 81, 83, 86, 84, 82, 85, 83, 81, 84, 86, 85, 83, 84, 82];
const ACC30 = [1.6, 1.5, 1.6, 1.4, 1.5, 1.4, 1.5, 1.3, 1.4, 1.4, 1.3, 1.4, 1.3, 1.2, 1.3, 1.4, 1.3, 1.3, 1.2, 1.3, 1.4, 1.3, 1.2, 1.3, 1.3, 1.2, 1.3, 1.3, 1.2, 1.3];

// Every card: built-ins first, then widgets (w: prefix in the pref)
const CARDS = {
  week: { title: 'Agent time', type: 'week', builtin: true, value: '37 h 48 m', ch: 'this week' },
  timeline: { title: 'Timeline', type: 'timeline', builtin: true },
  tasks: { title: 'How long tasks took', type: 'bars', builtin: true, bars: TOOK, total: 8 },
  finished: { title: 'Done on the day', type: 'list', builtin: true, items: FINISHED },
  notes: { title: 'Notable', type: 'list', builtin: true, items: NOTABLE },
  waits: { title: 'Waiting on you', type: 'list', builtin: true, value: '52 m', items: WAITS },
  split: { title: 'Agent time by project', type: 'bars', builtin: true, bars: SPLIT },
  saved: { title: 'Hours saved', type: 'number', builtin: true, value: '11 h 20 m', ch: '+1 h 40 m since yesterday' },
  done: { title: 'Tasks done', type: 'number', builtin: true, value: '14', ch: '+3 since yesterday' },
  planning: { title: 'Planning, last 30 days', type: 'line', builtin: true, value: '82%', goalTxt: 'on time', line: LINE30, from: 'Nov 15' },
  accuracy: { title: 'Agent estimates, last 30 days', type: 'line', builtin: true, value: '1.3×', goalTxt: 'of the estimate', line: ACC30, from: 'Nov 15' },
  'w:donetoday': { title: 'Done today', type: 'number', at: '11:41 AM', value: '6', ch: '+2 since yesterday', goalTxt: 'Goal 5' },
  'w:prs': { title: "Reviews: today's PRs", type: 'number', at: '11:41 AM', value: '15', ch: '+4 since yesterday', items: PRS },
  'w:comments': { title: 'Reviews: comments by category today', type: 'bars', at: '11:40 AM', bars: [['Correctness', 100, 7], ['Naming', 71, 5], ['Tests', 57, 4], ['Style', 43, 3], ['Docs', 29, 2], ['Performance', 14, 1], ['Security', 14, 1]] },
  'w:reviewed': { title: 'Reviews: PRs reviewed today', type: 'number', at: '11:40 AM', value: '15', ch: '+15 since yesterday' },
  'w:verdicts': { title: 'Reviews: verdicts today', type: 'bars', at: '11:40 AM', bars: [['Approved', 100, 9], ['Changes asked', 44, 4], ['Comment only', 22, 2]] },
  'w:rereviews': { title: 'Reviews: re-reviews and failed runs', type: 'bars', at: '11:40 AM', bars: [['Re-reviews', 100, 5], ['Failed runs', 40, 2], ['Timed out', 20, 1]] },
  'w:lens': { title: 'Lens: caught vs missed (14d)', type: 'line', at: '11:30 AM', value: '639', goalTxt: 'caught', line: LINE14, from: 'Dec 1', failed: true }
};
// "Many widgets": 14 more, each landing where the page is shortest
const MANY = [
  ['w:open', 'Open PRs', 'number', { value: '23', ch: '−2 since yesterday' }],
  ['w:ci', 'CI failures today', 'number', { value: '4', goalTxt: 'Goal under 3', over: true, ch: '+3 since yesterday' }],
  ['w:deploys', 'Deploys this week', 'bars', { bars: [['Mon', 100, 6], ['Tue', 67, 4], ['Wed', 83, 5], ['Thu', 33, 2], ['Fri', 50, 3]] }],
  ['w:flaky', 'Flaky tests', 'list', { items: [['upload', 'uploads a 2 GB file', '3 fails in 20'], ['session', 'renews a session after sleep', '2 fails in 20'], ['passkey', 'registers a second passkey', '1 fail in 20'], ['search', 'pages past 1,000 results', '1 fail in 20']] }],
  ['w:lint', 'Lint warnings', 'number', { value: '128', ch: '−12 since yesterday' }],
  ['w:bundle', 'Bundle size (KB)', 'line', { value: '412', goalTxt: 'Goal under 450', line: [380, 384, 390, 395, 392, 401, 404, 399, 410, 412, 409, 412, 415, 412], from: 'Dec 1' }],
  ['w:p95', 'p95 API latency', 'line', { value: '182 ms', line: [210, 205, 199, 220, 190, 185, 188, 192, 180, 176, 181, 179, 184, 182], from: 'Dec 1' }],
  ['w:jira', 'Jira: tickets in review', 'list', { items: [['WEB-412', 'Passkey onboarding copy', 'Ana · 2 d'], ['WEB-409', 'Settings page layout', 'Lee · 1 d'], ['API-88', 'Webhook retries', 'Sam · 4 h'], ['API-87', 'Key usage export', 'Ana · 2 h']] }],
  ['w:deps', 'Dependabot PRs', 'number', { value: '7', ch: '+1 since yesterday' }],
  ['w:crash', 'Crash-free sessions', 'number', { value: '99.6%', goalTxt: 'Goal over 99.5%' }],
  ['w:cov', 'Coverage', 'line', { value: '81%', line: [78, 78, 79, 79, 80, 80, 80, 81, 80, 81, 81, 81, 82, 81], from: 'Dec 1' }],
  ['w:build', 'Build time', 'number', { value: '6 m 40 s', ch: '−20 s since yesterday' }],
  ['w:who', 'Reviews waiting by person', 'bars', { bars: [['Ana', 100, 5], ['Lee', 60, 3], ['Sam', 40, 2], ['Kai', 20, 1]] }],
  ['w:rel', 'Releases this month', 'list', { items: [['v0.14.0', 'webapp', 'Dec 12'], ['v0.13.2', 'webapp', 'Dec 8'], ['v2.3.0', 'api', 'Dec 5'], ['v0.13.1', 'webapp', 'Dec 2']] }]
];
MANY.forEach(([id, title, type, d]) => { CARDS[id] = Object.assign({ title, type, at: '11:30 AM' }, d); });

// Built-ins have their own limits where the type's would be too big or too small for what they show
const OWN = {
  tasks: { min: [4, 3], max: [12, 10] }, finished: { min: [4, 3], max: [12, 12] },
  notes: { min: [3, 3], max: [8, 10] }, waits: { min: [3, 3], max: [8, 10] }, split: { min: [3, 3], max: [8, 8] },
  saved: { min: [3, 2], max: [6, 6] }, done: { min: [3, 2], max: [6, 6] },
  planning: { min: [3, 3], max: [8, 6] }, accuracy: { min: [3, 3], max: [8, 6] }
};
const limitsOf = (id) => Object.assign({}, TYPES[CARDS[id].type], OWN[id] || {});
const typeName = (id) => CARDS[id].builtin && (CARDS[id].type === 'week' || CARDS[id].type === 'timeline') ? CARDS[id].title : `${TYPES[CARDS[id].type].name} card`;

// Default 12-column layout: today's two columns (main 8 wide, side 4 wide), then the widgets, each where the page is shortest
const BASE12 = [
  ['week', 0, 0, 8, 5], ['timeline', 0, 5, 8, 7], ['tasks', 0, 12, 8, 5], ['finished', 0, 17, 8, 6],
  ['waits', 8, 0, 4, 4], ['notes', 8, 4, 4, 4], ['split', 8, 8, 4, 4], ['saved', 8, 12, 4, 2], ['done', 8, 14, 4, 2], ['planning', 8, 16, 4, 4], ['accuracy', 8, 20, 4, 3]
];
const WIDGETS = [['w:prs', 6, 6], ['w:comments', 6, 5], ['w:reviewed', 3, 2], ['w:donetoday', 3, 2], ['w:verdicts', 4, 4], ['w:lens', 4, 4], ['w:rereviews', 4, 4]];
const MANY_SIZES = { number: [3, 2], line: [4, 4], bars: [4, 4], list: [4, 5] };

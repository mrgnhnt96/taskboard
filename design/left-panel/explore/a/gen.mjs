// Writes screen.html for concept A ("Work only, pages on top").
// node gen.mjs
import { readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const here = dirname(fileURLToPath(import.meta.url));
const theme = readFileSync(join(here, '../../theme.css'), 'utf8');

// ref, name, done, review, needs, total, kind, line, ago, stuck
const GOALS = [
  ['G349', 'Put The Alleyway logo everywhere we brand', 0, 0, 1, 11, 'ask', '? Needs your answer', '4m ago'],
  ['G341', 'Taskboard app fixes', 2, 0, 1, 7, 'ask', '? Needs your answer', '8m ago'],
  ['G344', 'Booth iPads install new app releases on their own through MDM', 8, 0, 1, 9, 'fail', '× Failed', '22m ago'],
  ['G345', "Clear sip's open backlog", 3, 0, 1, 7, 'held', '‖ Held', '1h ago'],
  ['G338', 'Get thealleyway.info measured, indexed and listed, with Addison doing the repeat work', 19, 1, 0, 20, 'review', '1 in review', '3m ago'],
  ['G336', 'Put the new landing page on thealleyway.info', 3, 0, 0, 5, 'run', 'Running', '1m ago'],
  ['G17', 'Reminders and daily summary', 9, 1, 0, 11, 'review', '1 in review', '12m ago'],
  ['G225', 'Gmail unsubscribe button for cold email', 2, 0, 0, 3, 'run', 'Running', '48m ago', true],
  ['G15', 'Family calendar', 0, 0, 0, 3, 'run', 'Running', '6m ago'],
  ['G20', 'iPhone and iPad app', 0, 0, 0, 2, 'wait', 'Starts after G15', ''],
  ['G222', 'The desktop app', 99, 0, 0, 100, 'run', 'Running', '2m ago'],
  ['G101', 'Tasks page filters on fewer lines', 1, 0, 0, 2, 'run', 'Running', '15m ago'],
  ['G193', 'Picto: take payments through Stripe instead of Lemon Squeezy', 11, 1, 0, 12, 'review', '1 in review', '30m ago'],
  ['G81', 'Apple Card spending from the iPhone', 6, 0, 0, 7, 'run', 'Running', '9m ago'],
];
const GLYPH = { ask: '?', fail: '×', held: '‖' };

// key, label, shortcut, counts by state, note
const PAGES = [
  ['projects', 'Projects', '⌘2'],
  ['goals', 'Goals', '⌘3'],
  ['backlog', 'Backlog', '⌘4'],
  ['ideas', 'Ideas', '⌘5'],
  ['days', 'Days', '⌘6'],
  ['releases', 'Releases', '⌘7'],
];

const esc = (s) => s.replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;');
const slug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, '');

function bar(g, cls = 'mbar') {
  const [, , done, review, needs, total] = g;
  const seg = (n, c) => (n ? `<i class="${c}" style="flex-grow:${n}"></i>` : '');
  const rest = total - done - review - needs;
  return `<span class="${cls}" aria-hidden="true">${seg(done, 'b-done')}${seg(review, 'b-rev')}${seg(needs, 'b-needs')}${seg(rest, 'b-rest')}</span>`;
}

function goalRow(screen, g, i, openRef) {
  const [ref, name, done, , , total, kind, line, ago, stuck] = g;
  const stopped = !!GLYPH[kind];
  const states = i < 6 ? 'default many problem' : 'many';
  const open = ref === openRef;
  const nav = ref === 'G341' ? ' data-nav="goal" data-nav-replace' : '';
  const label = `${ref} ${name}. ${done} of ${total}, ${line}${ago ? `, updated ${ago}` : ''}${stuck ? ', looks stuck' : ''}`;
  return `<li data-show-state="${states}"><button type="button" class="grow${stopped ? ' stopped' : ''}" data-member="row" data-uh="${screen}.panel.goals.row.${ref.toLowerCase()}" data-goal="${ref}"${nav}${open ? ' aria-current="page"' : ''} tabindex="-1" aria-label="${esc(label)}" data-tip="${esc(name)}">
  <span class="l1"><span class="ref">${ref}</span><span class="gname">${esc(name)}</span>${stopped ? `<span class="glyph g-${kind}" aria-hidden="true">${GLYPH[kind]}</span>` : ''}</span>
  <span class="l2">${bar(g)}<span class="gline${stopped ? ' warn' : ''}">${done} of ${total} · ${esc(line)}</span><span class="ago${stuck ? ' stuck' : ''}">${ago}</span></span>
</button></li>`;
}

const ICON = {
  search: '<svg viewBox="0 0 16 16" width="14" height="14" aria-hidden="true"><circle cx="7" cy="7" r="4.5" fill="none" stroke="currentColor" stroke-width="1.5"/><path d="M10.5 10.5 14 14" stroke="currentColor" stroke-width="1.5" stroke-linecap="round"/></svg>',
  gear: '<svg viewBox="0 0 16 16" width="16" height="16" aria-hidden="true"><path fill="none" stroke="currentColor" stroke-width="1.3" stroke-linejoin="round" d="M6.8 1.8h2.4l.4 1.8 1.2.7 1.8-.6 1.2 2.1-1.4 1.2v1.4l1.4 1.2-1.2 2.1-1.8-.6-1.2.7-.4 1.8H6.8l-.4-1.8-1.2-.7-1.8.6-1.2-2.1L3.6 8.7V7.3L2.2 6.1l1.2-2.1 1.8.6 1.2-.7z"/><circle cx="8" cy="8" r="2" fill="none" stroke="currentColor" stroke-width="1.3"/></svg>',
  chev: '<svg viewBox="0 0 10 10" width="10" height="10" aria-hidden="true"><path d="M2 3.5 5 6.5 8 3.5" fill="none" stroke="currentColor" stroke-width="1.4" stroke-linecap="round" stroke-linejoin="round"/></svg>',
};

function panel(screen, openRef) {
  const homeCurrent = openRef ? '' : ' aria-current="page"';
  return `<nav class="panel" data-section="Panel" data-uh="${screen}.panel" aria-label="Current work">
  <div class="ptop">
    <span class="lights" aria-hidden="true"><i></i><i></i><i></i></span>
    <label class="search" data-tip="Search tasks, goals, T14…" data-key="⌘K">${ICON.search}<input type="search" class="search-in" placeholder="Search" aria-label="Search tasks, goals, T14…" aria-keyshortcuts="Meta+K" data-member="field" data-uh="${screen}.panel.search"><kbd>⌘K</kbd></label>
  </div>
  <div class="plist" role="list" aria-label="Needs you and active goals">
    <div role="listitem" class="homewrap"><button type="button" class="home" data-member="row" data-uh="${screen}.panel.needs-you"${openRef ? ' data-nav="needs-you" data-nav-replace' : ''}${homeCurrent} tabindex="-1" data-tip="Needs you" data-key="⌘1" aria-keyshortcuts="Meta+1">
      <span class="hdot" aria-hidden="true" data-show-state="default many problem"></span><span class="hdot calm" aria-hidden="true" data-show-state="clear"></span><span class="hlabel">Needs you</span><span class="hcount" data-show-state="default many problem">8</span>
    </button></div>
    <div role="listitem" class="ghead"><span>Active goals</span><span class="gcount" data-show-state="default problem">6</span><span class="gcount" data-show-state="many">14</span></div>
    <div role="listitem" class="gscroll">
      <ul class="goals" aria-label="Active goals">
${GOALS.map((g, i) => goalRow(screen, g, i, openRef)).join('\n')}
      </ul>
      <p class="none" data-show-state="clear">No goals running</p>
    </div>
  </div>
</nav>`;
}

function pageTab(screen, [key, label, sc]) {
  let count = '';
  if (key === 'projects') count = '<span class="cnt">17</span>';
  if (key === 'goals') count = '<span class="cnt" data-show-state="default problem">6</span><span class="cnt" data-show-state="many">14</span><span class="stop" data-show-state="default many problem">4 stopped</span>';
  if (key === 'backlog') count = '<span class="cnt">315</span>';
  if (key === 'days') count = '<span class="cnt hot">5</span>';
  return `<button type="button" class="tab" data-page="${key}" data-member="tab" data-uh="${screen}.page-bar.nav.${key}" tabindex="-1" data-tip="${label}" data-key="${sc}">${label}${count}</button>`;
}

function moreItem(screen, [key, label, sc]) {
  let count = '';
  if (key === 'projects') count = '<span class="cnt">17</span>';
  if (key === 'goals') count = '<span class="cnt" data-show-state="default problem">6</span><span class="cnt" data-show-state="many">14</span><span class="stop" data-show-state="default many problem">4 stopped</span>';
  if (key === 'backlog') count = '<span class="cnt">315</span>';
  if (key === 'days') count = '<span class="cnt hot">5</span>';
  return `<button type="button" role="menuitem" class="mi" data-page="${key}" data-member="menu-item" data-uh="${screen}.page-bar.more-menu.${key}" tabindex="-1" hidden><span class="mil">${label}${count}</span><kbd>${sc}</kbd></button>`;
}

function topbar(screen) {
  return `<header class="bar" data-section="Page bar" data-uh="${screen}.page-bar">
  <nav class="pages" aria-label="Pages" role="toolbar">
    ${PAGES.map((p) => pageTab(screen, p)).join('\n    ')}
  </nav>
  <span class="anchor more-anchor">
    <button type="button" class="tab more" data-member="button" data-uh="${screen}.page-bar.more" aria-haspopup="menu" aria-expanded="false" tabindex="-1" data-tip="More pages" hidden>More${ICON.chev}</button>
    <div class="pop menu more-menu" role="menu" aria-label="More pages" hidden>
      ${PAGES.map((p) => moreItem(screen, p)).join('\n      ')}
    </div>
  </span>
  <span class="fill"></span>
  <div class="status" role="group" aria-label="Board status">
    <span class="anchor">
      <button type="button" class="ro health" data-member="button" data-uh="${screen}.page-bar.health" aria-haspopup="dialog" aria-expanded="false" data-tip="Board health">
        <span data-show-state="default many clear" class="hok"><span class="dot up" aria-hidden="true"></span><span class="rlabel">Midna running</span></span>
        <span data-show-state="problem" class="hbad"><span class="dot down" aria-hidden="true"></span><span class="rlabel">The board is slow</span><span class="more-n">+2 more</span></span>
      </button>
      <div class="pop health-pop" role="dialog" aria-label="Board health" hidden>
        <div data-show-state="problem">
          <div class="prob">
            <div class="pt"><span class="dot down" aria-hidden="true"></span>The board is slow</div>
            <div class="pd">Replies from the board take 4 to 9 seconds</div>
            <div class="pb"><button type="button" class="btn" data-member="button" data-uh="${screen}.page-bar.health.try-again">Try again</button><button type="button" class="btn" data-member="button" data-uh="${screen}.page-bar.health.copy-details">Copy details…</button></div>
          </div>
          <div class="prob">
            <div class="pt"><span class="dot warn" aria-hidden="true"></span>GitHub events stopped</div>
            <div class="pd">Last event at 10:52 AM</div>
            <div class="pb"><button type="button" class="btn" data-member="button" data-uh="${screen}.page-bar.health.try-again-2">Try again</button><button type="button" class="btn" data-member="button" data-uh="${screen}.page-bar.health.copy-details-2">Copy details…</button></div>
          </div>
          <div class="prob">
            <div class="pt"><span class="dot warn" aria-hidden="true"></span>Jira sync is behind</div>
            <div class="pd">Last sync at 10:40 AM</div>
            <div class="pb"><button type="button" class="btn" data-member="button" data-uh="${screen}.page-bar.health.copy-details-3">Copy details…</button></div>
          </div>
        </div>
        <div data-show-state="default many clear" class="pt"><span class="dot up" aria-hidden="true"></span>Midna running</div>
        <div class="streams">
          <div class="sh">Streams</div>
          <ul>
            <li><span class="dot up" aria-hidden="true"></span>Midna terminals<span class="sv">11:31 AM</span></li>
            <li data-show-state="default many clear"><span class="dot up" aria-hidden="true"></span>GitHub<span class="sv">11:30 AM</span></li>
            <li data-show-state="problem"><span class="dot warn" aria-hidden="true"></span>GitHub<span class="sv">10:52 AM</span></li>
            <li data-show-state="default many clear"><span class="dot up" aria-hidden="true"></span>Jira<span class="sv">11:28 AM</span></li>
            <li data-show-state="problem"><span class="dot warn" aria-hidden="true"></span>Jira<span class="sv">10:40 AM</span></li>
            <li><span class="dot up" aria-hidden="true"></span>Agent hooks<span class="sv">11:31 AM</span></li>
          </ul>
        </div>
      </div>
    </span>
    <span class="anchor">
      <button type="button" class="ro usage" data-member="button" data-uh="${screen}.page-bar.usage" aria-haspopup="dialog" aria-expanded="false" data-tip="Usage as of 11:31 AM" aria-label="Usage: 5 hours 23%, 7 days 87%, today 0% left">
        <span class="meters" aria-hidden="true"><i style="--v:23%"></i><i class="m-warn" style="--v:87%"></i><i class="m-down" style="--v:100%"></i></span>
        <span class="u-full"><span>5h 23%</span><span class="warnt">7d 87%</span></span><span class="downt">Today 0% left</span>
      </button>
      <div class="pop usage-pop" role="dialog" aria-label="Usage" hidden>
        <div class="urow"><span>5h</span><span class="ubar"><i style="width:23%"></i></span><span class="uv">23%</span></div>
        <div class="urow"><span>7d</span><span class="ubar"><i class="m-warn" style="width:87%"></i></span><span class="uv warnt">87%</span></div>
        <div class="urow"><span>Today</span><span class="ubar"><i class="m-down" style="width:100%"></i></span><span class="uv downt">0% left</span></div>
        <div class="ufoot"><span class="asof">As of 11:31 AM</span><button type="button" class="btn" data-member="button" data-uh="${screen}.page-bar.usage.open-settings">Usage settings</button></div>
      </div>
    </span>
    <button type="button" class="ro hours" data-member="button" data-uh="${screen}.page-bar.hours" data-tip="Work hours · Settings › Hours"><span class="dot up" aria-hidden="true"></span>8a–2:30p</button>
    <button type="button" class="ro gear" data-member="button" data-uh="${screen}.page-bar.settings" aria-label="Settings" aria-keyshortcuts="Meta+," data-tip="Settings" data-key="⌘,">${ICON.gear}</button>
  </div>
</header>`;
}

const NEEDS = [
  ['ask', 'G341', 'T4165', 'asks:', 'Which layout for the left panel?', '8m ago'],
  ['fail', 'G344', 'T4120', 'failed:', 'MDM profile rejected', '22m ago'],
  ['ask', 'G349', 'T4201', 'asks:', 'Which logo file is the master?', '4m ago'],
  ['held', 'G345', 'T4098', 'held:', 'Waiting on the sip 2.4 release', '1h ago'],
  ['ask', 'G349', 'T4204', 'asks:', 'Put the logo on the booth iPads too?', '11m ago'],
  ['ask', '', 'T4188', 'asks:', 'Keep the old export format?', '26m ago'],
  ['ask', 'G341', 'T4172', 'asks:', 'Approve the Settings gear design', '41m ago'],
  ['fail', '', 'T4159', 'failed:', 'Release build timed out', '1h ago'],
];

function needsPage() {
  const rows = NEEDS.map(([k, g, t, verb, text, ago], i) => {
    const gref = g ? (g === 'G341' ? `<button type="button" class="ref link" data-nav="goal" data-nav-replace data-member="link" data-uh="needs-you.page.list.${t.toLowerCase()}.goal" data-tip="Taskboard app fixes">${g}</button>` : `<span class="ref">${g}</span>`) : '';
    return `<li class="nrow"><span class="glyph g-${k}" aria-hidden="true">${GLYPH[k]}</span>${gref}<button type="button" class="nmain" data-member="row" data-uh="needs-you.page.list.${t.toLowerCase()}" data-task="${t}"><span class="tref">${t}</span><span class="verb">${verb}</span><span class="ntext">${esc(text)}</span><span class="ago">${ago}</span></button></li>`;
  }).join('\n');
  return `<main class="page" data-section="Page" data-uh="needs-you.page" aria-labelledby="nh">
  <div class="pin">
    <h1 id="nh" class="ptitle">Needs you<span class="tcount" data-show-state="default many problem">8</span></h1>
    <ul class="cards" data-show-state="default many problem">
${rows}
    </ul>
    <p class="none big" data-show-state="clear">Nothing needs you</p>
  </div>
</main>`;
}

const TASKS = [
  ['ask', 'T4165', 'Which layout for the left panel?', '? Needs your answer', '8m ago'],
  ['done', 'T4150', 'Settings button becomes an icon', 'Done', '2h ago'],
  ['done', 'T4148', 'Goal names wrap instead of clipping in the panel', 'Done', '3h ago'],
  ['run', 'T4170', 'Day recaps mark themselves seen when opened', 'Running', '1m ago'],
  ['run', 'T4172', 'Settings gear design', 'Running', '5m ago'],
  ['todo', 'T4174', 'Usage meters read as one line', 'Not started', ''],
  ['todo', 'T4175', 'Health popover keeps its place on resize', 'Not started', ''],
];

function goalPage() {
  const g = GOALS[1];
  const rows = TASKS.map(([k, t, text, st, ago]) => `<li class="nrow"><span class="tdot t-${k}" aria-hidden="true">${k === 'ask' ? '?' : ''}</span><button type="button" class="nmain" data-member="row" data-uh="goal.page.tasks.${t.toLowerCase()}" data-task="${t}"><span class="tref">${t}</span><span class="ntext">${esc(text)}</span><span class="tst t-${k}">${st}</span><span class="ago">${ago}</span></button></li>`).join('\n');
  return `<main class="page" data-section="Page" data-uh="goal.page" aria-labelledby="gh">
  <div class="pin">
    <h1 id="gh" class="ptitle"><span class="ref big">G341</span>Taskboard app fixes</h1>
    <div class="gprog">${bar(g, 'gbar')}<span class="gline warn">2 of 7 · ? Needs your answer</span><span class="ago">8m ago</span></div>
    <ul class="cards">
${rows}
    </ul>
  </div>
</main>`;
}

function screen(id, title, openRef, page) {
  return `<section data-screen="${id}" data-uh="${id}" data-title="${title}">
<div class="tb win">
${panel(id, openRef)}
<div class="col">
${topbar(id)}
${page}
</div>
<div class="tip" role="tooltip" hidden><span class="tipt"></span><kbd class="tipk"></kbd></div>
</div>
</section>`;
}

const css = readFileSync(join(here, 'screen.css'), 'utf8');
const js = readFileSync(join(here, 'screen.js'), 'utf8');

const out = `<template id="uh-screen">
<style>
${theme}
${css}
</style>
${screen('needs-you', 'Needs you', null, needsPage())}
${screen('goal', 'Goal', 'G341', goalPage())}
</template>

<script>
${js}
</script>
`;
writeFileSync(join(here, 'screen.html'), out);
console.log('wrote screen.html');

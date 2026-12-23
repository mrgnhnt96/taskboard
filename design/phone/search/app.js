  var $ = canvas.$, $$ = canvas.$$;
  var P = {
    question: 'M4 5h16v11H11l-4 4v-4H4zM10 9a2 2 0 1 1 2.6 1.9c-.4.2-.6.5-.6.9M12 13.6v.1', stop: 'M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 8v5M12 16v.1', closed: 'M3 5h18v14H3zM7 9l3 3-3 3M14 9.5l4 5M18 9.5l-4 5',
    flag: 'M6 21V4h12l-3 4 3 4H6', design: 'M4 4h16v16H4zM4 9h16M10 9v11', todo: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8.5 12.2l2.4 2.4 4.6-5', clock: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.5V12l3 2',
    mac: 'M5 5h14v10H5zM2.5 19h19', warn: 'M12 4l9 16H3zM12 10v4.500M12 17v.1', phone: 'M7 3h10v18H7zM11 18h2', wifi: 'M3 9.5c5-4.600 13-4.600 18 0M6.500 13c3-2.800 8-2.800 11 0M10 16.500c1.200-1 2.800-1 4 0M12 19.500v.01', away: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M3 12h18M12 3c3.500 3 3.500 15 0 18M12 3c-3.500 3-3.500 15 0 18', face: 'M4 8V4h4M16 4h4v4M20 16v4h-4M8 20H4v-4M9 9.5v1M15 9.5v1M12 9.5v3h-1M9.3 15.2c1.6 1.2 3.8 1.2 5.4 0', back: 'M15 5l-7 7 7 7', go: 'M9 5l7 7-7 7', down: 'M6 9l6 6 6-6',
    plus: 'M12 5v14M5 12h14', more: 'M5.5 12h.1M12 12h.1M18.5 12h.1', tick: 'M5 12.5l4.5 4.5L19 7.5', goals: 'M3 17h4M10 17h4M10 13h4M17 17h4', ideas: 'M9 18h6M10 21h4M12 3a6 6 0 0 0-3.6 10.8c.6.5.9 1.2.9 2h5.4c0-.8.3-1.5.9-2A6 6 0 0 0 12 3z', releases: 'M4 4h8l8 8-8 8-8-8zM8 8v.1',
    needs: 'M4 5h16v14H4zM4 13h5l1.5 2.5h3L15 13h5', task: 'M5 5h14v14H5zM9 12h6', backlog: 'M5 6h14M5 12h14M5 18h8', off: 'M4 4l16 16M8.5 15.5a5 5 0 0 1 5-1.3M5 12a10 10 0 0 1 5-2.7M14 9.2A10 10 0 0 1 19 12M12 19v.1', wait: 'M12 12a4 4 0 1 0 0-8 4 4 0 0 0 0 8zM5 20c.8-3.4 3.500-5 7-5s6.200 1.600 7 5', no: 'M6 6l12 12M18 6L6 18', shield: 'M12 3l8 3v6c0 4.500-3.200 7.600-8 9-4.800-1.400-8-4.500-8-9V6z', open: 'M9 5H5v14h14v-4M13 5h6v6M19 5l-9 9', again: 'M20 12a8 8 0 1 1-2.500-5.800M20 4v4h-4'
  ,
    work: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 8.500l5.500 3.500-5.500 3.500z', pause: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 9v6M14 9v6', ring: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18z', hour: 'M7 3h10M7 21h10M8 3c0 5 8 6 8 9s-8 4-8 9M16 3c0 5-8 6-8 9s8 4 8 9', search: 'M10.500 4a6.500 6.500 0 1 0 0 13 6.500 6.500 0 0 0 0-13zM15.500 15.500L20 20', pr: 'M7 4a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM7 8v12M17 16a2 2 0 1 0 0 4 2 2 0 0 0 0-4zM17 16V9a3 3 0 0 0-3-3h-3', doc: 'M6 3h8l4 4v14H6zM9 11h6M9 15h6', bug: 'M8 9h8v6a4 4 0 0 1-8 0zM9.500 9a2.500 2.500 0 0 1 5 0M4 8l4 2M20 8l-4 2M3.500 13.500H8M16 13.500h4.500M5 19l3.500-2M19 19l-3.500-2', gap: 'M4 6h6v12H4M20 6h-6v12h6', follow: 'M5 5v7a3 3 0 0 0 3 3h11M15 11l4 4-4 4', clean: 'M14 4l-3 8M8 12h7l2 8H5zM10 16v4M13.500 16v4'
  };
  function ic(n, s) { s = s || 24; return '<svg width="' + s + '" height="' + s + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="' + (n === 'more' ? 3 : 2) + '" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' + P[n] + '"/></svg>'; }
  function hap(name) { canvas.toast('Haptic: ' + name, 1100); }
  function is() { return [].slice.call(arguments).indexOf(canvas.state) >= 0; }
  /* state: [word, icon, tone] */
  var ST = { d: ['Done', 'tick', 'done'], w: ['Working', 'work', 'working'], b: ['Starting', 'work', 'working'], n: ['Needs you', 'question', 'needs'], g: ['Design ready', 'design', 'needs'], f: ['Failed', 'stop', 'failed'], c: ['Terminal closed', 'closed', 'failed'], q: ['Queued', 'hour', 'idle'], p: ['Planned', 'ring', 'idle'], s: ['Stopped', 'pause', 'idle'], k: ['Skipped', 'no', 'idle'], v: ['Review stop', 'flag', 'goal'], u: ['Paused', 'pause', 'idle'], r: ['Ready', 'goals', 'idle'], a: ['Starts', 'clock', 'idle'], h: ['Held until 11:10 PM', 'clock', 'idle'] };
  var KIND = { bug: ['Bug', 'bug'], gap: ['Gap', 'gap'], follow: ['Follow-up', 'follow'], clean: ['Clean-up', 'clean'] };
  /* What failed, and the name of the button that does that same thing again. */
  var FAIL = { run: ['Not started', 'Run again'], start: ['Not started', 'Start again'], time: ['Start time not set', 'Set it again'], drop: ['Start time not removed', 'Remove it again'], pause: ['Not paused', 'Pause again'], resume: ['Not resumed', 'Resume again'], stop: ['Not stopped', 'Stop again'], stopall: ['Not stopped', 'Stop all again'], retry: ['Not started again', 'Start again'], restart: ['Not restarted', 'Restart again'], skip: ['Not skipped', 'Skip again'], cont: ['Not continued', 'Continue again'], anyway: ['Not started early', 'Run now again'], promote: ['Not started', 'Start again'], shut: ['Not dropped', 'Drop again'], reopen: ['Not reopened', 'Reopen again'] };
  var ELSE = { run: 'Already started', start: 'Already started', time: 'Already started', drop: 'Already started', pause: 'Already paused', resume: 'Already resumed', stop: 'Already stopped', stopall: 'Already stopped', retry: 'Already started again', restart: 'Already restarted', skip: 'Already skipped', cont: 'Already continued', anyway: 'Already started', promote: 'Already started', shut: 'Already dropped', reopen: 'Already reopened' };
  var LONGQ = ', in every room and every speaker group, without touching the rooms where someone is still listening to something else', HOME = { goal: 'roon', task: '3119', item: '3090', need: 'q1', idea: 'i1', release: 'r2' }, pick = {}, text = {}, R, I, relProject, W, cur = Object.assign({}, HOME), fail, told, undos, mac, project, sect, openW, openMore, query, qmac, shut, held, fromList = {}, offered;
  function reset() {
    W = WORLD(); if (is('long')) LONGER(W);
    if (is('one-mac')) [W.G, W.T, W.B].forEach(function (o) { Object.keys(o).forEach(function (k) { o[k].mac = 'Mac Studio'; }); });
    if (is('empty')) { W.B = { 3090: W.B[3090] }; W.B[3090].st = 'hidden'; }
    cur = Object.assign({}, HOME); pick = {}; text = {}; fillReleases(); I = JSON.parse(JSON.stringify(IDEAS)); if (is('one-mac')) [I, R].forEach(function (L) { Object.keys(L).forEach(function (k) { L[k].mac = 'Mac Studio'; }); });
    if (is('long')) { I.i3.title += LONGQ; I.i1.title += LONGQ; }
    fail = {}; told = {}; undos = []; mac = qmac = 'All Macs'; project = ''; sect = {}; openW = {}; openMore = {}; query = is('none') ? 'holiday hours' : is('found', 'one-mac', 'loading', 'mac-down', 'offline', 'away', 'no-permission', 'long') ? 'release' : ''; shut = []; held = {}; offered = false;
    Object.keys(W.G).forEach(function (k) { W.G[k].paused = W.G[k].st === 'u'; W.G[k].review1 = W.G[k].st === 'v'; });
    /* At the usage limit nothing runs on any Mac until it resets. */
    if (is('limit')) { Object.keys(W.T).forEach(function (k) { var t = W.T[k]; if ('wbq'.indexOf(t.st) >= 0) { t.st = 'h'; t.line = ''; } }); Object.keys(W.G).forEach(function (k) { if (W.G[k].st === 'w') W.G[k].st = 'h'; }); }
  }
  reset();

  /* Nothing can be sent: the Macs don't answer, the phone is on another network, or iOS keeps Taskboard off this one. */
  function cut() { return is('offline', 'away', 'no-permission'); }
  /* Search keeps its own Mac, so narrowing one search changes nothing on the page it was opened from. */
  function onMacNow() { return canvas.screen === 'search' ? qmac : mac; }
  function many() { return !is('one-mac'); }
  function unreachable(it) { return cut() || (is('mac-down') && it && it.mac === 'Mac mini'); }
  function esc(t) { return String(t).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;'); }
  function where(it, bare) { return [bare && project ? '' : it.project, many() && !(bare && mac !== 'All Macs') ? it.mac : ''].filter(Boolean).join(' · '); }
  function shows(it) { return (mac === 'All Macs' || !many() || it.mac === mac) && (!project || it.project === project); }

  function tasks(g) { return [].concat.apply([], g.waves.map(function (w) { return w.ids; })).map(function (i) { return W.T[i]; }); }
  function count(g) { var L = tasks(g); return { of: L.length, done: L.filter(function (t) { return t.st === 'd' || t.st === 'k'; }).length, live: L.filter(function (t) { return 'wbng'.indexOf(t.st) >= 0; }), run: L.filter(function (t) { return t.st === 'w' || t.st === 'b'; }), stopped: L.filter(function (t) { return t.st === 's' || t.st === 'c'; }) }; }
  /* Some of its tasks were started one by one, and the goal itself hasn't been run. */
  function part(g) { return !!g.waves && 'ra'.indexOf(g.st) >= 0 && count(g).run.length > 0; }
  function look(g) { return part(g) ? ST.w : ST[g.st]; }
  function word(x) { return part(x) ? plural(count(x).run.length, 'task') + ' working' : ST[x.st][0] + (x.st === 'a' ? ' ' + x.at : '') + (x.paused && x.st !== 'u' ? ' · Paused' : ''); }
  function plural(n, w) { return n + ' ' + w + (n === 1 ? '' : 's'); }
  /* One sentence on what is stuck, else what is running, else what it is for. */
  function sentence(g, short) {
    var c = count(g), k = W.T[g.key];
    if (g.st === 'v') return g.review + (c.run.length ? ' ' + plural(c.run.length, 'task') + ' working.' : '');
    if (part(g) && !short) return g.st === 'a' ? 'The rest starts at ' + g.at + '.' : 'The rest hasn’t been run.';
    if (g.st === 'd') return g.result;
    if ('ngfc'.indexOf(g.st) >= 0 && k) return short || g.st === 'g' ? k.title : k.line;
    if (g.st === 'u') return c.run.length ? plural(c.run.length, 'task') + ' working' : c.stopped.length ? plural(c.stopped.length, 'task') + ' stopped partway' : 'No new tasks start';
    if (g.st === 'h') return short ? plural(tasks(g).filter(function (t) { return t.st === 'h'; }).length, 'task') + ' waiting' : 'The usage limit is reached. Its tasks start when it resets.';
    if (c.run.length) return c.run[0].title + (c.run.length > 1 ? ', and ' + (c.run.length - 1) + ' more' : '');
    return short ? plural(c.of, 'task') + (g.waves.length > 1 ? ' in ' + g.waves.length + ' waves' : '') : g.tldr;
  }

  function thread(g, at, cls) {
    var L = tasks(g), c = count(g);
    return '<div class="thread ' + (L.length > 24 ? 'many ' : '') + (cls || '') + '" role="img" aria-label="' + c.done + ' of ' + c.of + ' tasks done, ' + c.run.length + ' working" data-member="thread">' + L.map(function (t) { return '<i class="' + (t.id === at ? 'y' : t.st === 'd' || t.st === 'k' ? 'd' : t.st === 'w' || t.st === 'b' ? 'r' : t.st === 'f' || t.st === 'c' ? 'x' : '') + '"></i>'; }).join('') + '</div>';
  }
  function btn(label, act, o) { o = o || {}; return '<button class="btn ' + (o.cls || '') + '" data-act="' + act + '"' + (o.id ? ' data-id="' + o.id + '"' : '') + (o.off ? ' aria-disabled="true"' : '') + (o.aria ? ' aria-label="' + esc(o.aria) + '"' : '') + ' data-member="action" data-uh="' + canvas.screen + '.actions.' + act + '">' + (o.icon ? ic(o.icon, 20) : '') + (label ? '<span>' + label + '</span>' : '') + '</button>'; }
  function notice(tone, icon, words, act, label, cls, id) { return '<div class="notice ' + (cls || '') + '" data-tone="' + tone + '" role="status">' + ic(icon) + '<span>' + words + '</span>' + (act ? '<button class="linkbtn" data-act="' + act + '"' + (id != null ? ' data-id="' + id + '"' : '') + '>' + label + '</button>' : '') + '</div>'; }
  function failed(key, on) { var f = fail[key]; return f ? notice('failed', 'stop', FAIL[f.key][0] + '. ' + on + ' didn’t answer in time.', 'redo', FAIL[f.key][1], '', key) : told[key] ? notice('idle', 'mac', told[key]) : ''; }
  var SEEN = ' Last updated 9:12 PM.';
  /* On Search the line says how old the results are: what the phone last saved is searched instead. */
  function lost(it) {
    var SEEN = canvas.screen === 'search' ? (is('mac-down') ? ' Its results are from 9:12 PM.' : ' Results are from 9:12 PM.') : ' Last updated 9:12 PM.';
    if (canvas.screen === 'search') return (is('no-permission') ? 'Local Network is off.' : is('away') ? 'Away from your Macs.' : is('offline') ? 'Lost connection to both Macs.' : 'Can’t reach Mac mini.') + SEEN;
    if (is('no-permission')) return 'Local Network is off for Taskboard, so it can’t find your Macs.' + (it ? '' : SEEN);
    if (is('away')) return it ? 'You’re away from ' + it.mac + '’s network, so this can’t be sent.' : 'You’re away from your Macs’ network, so nothing can be sent.' + SEEN;
    return (is('offline') ? 'Lost connection to both Macs.' : 'Can’t reach Mac mini.') + SEEN;
  }
  function lostNotice(it, cls) {
    var set = is('no-permission'), offer = is('away') && !it && !offered && canvas.screen !== 'search', tone = is('away') || (is('mac-down') && !it) ? 'idle' : 'failed';
    if (!offer) return notice(tone, 'off', lost(it), set ? 'openlink' : 'retry', set ? 'Open Settings' : 'Try again', cls);
    return '<div class="notice offer ' + cls + '" data-tone="' + tone + '" role="status">' + ic('off') + '<span>' + lost() + '</span><div class="links"><button class="linkbtn" data-act="reach">Set up Tailscale</button><button class="linkbtn" data-act="reach-no">Not now</button></div></div>';
  }
  function banner() { if (is('limit') && canvas.screen === 'goals') return '<div class="bannerwrap">' + notice('idle', 'clock', 'Usage limit reached. Work starts again at 11:10 PM.', '', '', 'banner') + '</div>'; return cut() || (is('mac-down') && !(canvas.screen === 'search' && qmac === 'Mac Studio')) ? '<div class="bannerwrap">' + lostNotice(null, 'banner') + '</div>' : ''; }

  /* ---- Frame ---- */
  function macButton() {
    if (!many()) return '<button class="barbtn pill" data-act="macs" aria-label="Mac Studio" data-uh="frame.macs">' + ic('mac', 20) + '</button>';
    return '<button class="barbtn pill" data-act="macs" aria-haspopup="dialog" data-uh="frame.macs">' + ic('mac', 20) + '<span>' + onMacNow() + '</span>' + ic('down', 16) + '</button>';
  }
  /* Search is always one tap away at the bottom right: beside New where the tab bar shows, at the end of the action bar on a page
     that has one, else on its own. Sideways it stands in the rail's place on every page. */
  var FIND = '<button class="find" data-act="search" aria-label="Search" data-uh="frame.search">' + ic('search', 26) + '</button>', INNER = ['goal', 'task', 'need', 'idea', 'item', 'release'];
  function addFind(el) {
    var a = el.querySelector('.dock > .actions'), end = el.querySelector('.tail'); if (end) end.remove();
    if (a) a.insertAdjacentHTML('beforeend', FIND);
    el.querySelector('.page').insertAdjacentHTML('beforeend', '<div class="finddock' + (a ? ' side' : '') + '">' + FIND + '</div>');
  }
  function tabs(on) {
    var snack = canvas.screen === 'backlog' && undos[undos.length - 1], n = is('empty') || is('loading') ? 0 : 7;
    var s = snack ? '<div class="snack" role="status"><span>' + snack.text + '</span><button data-act="undo">Undo</button><button class="drop" data-act="dismiss" aria-label="Dismiss">' + ic('no', 20) + '</button></div>' : '';
    return '<div class="dock tabdock">' + s + '<div class="tabrow"><nav class="tabs" aria-label="Tabs" data-section="Tabs" data-uh="frame.tabs">' +
      [['needs', 'Needs me'], ['goals', 'Goals'], ['ideas', 'Ideas']].map(function (t) { return '<button class="tab" data-tab="' + t[0] + '"' + (on === t[0] ? ' aria-current="page"' : '') + (t[0] === 'needs' && n ? ' aria-label="Needs me, ' + n + ' items"' : '') + '>' + ic(t[0]) + '<span>' + t[1] + '</span>' + (t[0] === 'needs' && n ? '<b aria-hidden="true">' + n + '</b>' : '') + '</button>'; }).join('') +
      '</nav>' + FIND + '<button class="new" data-act="new" aria-label="New" aria-haspopup="menu" data-uh="frame.new">' + ic('plus', 28) + '</button></div></div>';
  }
  function put(id, html, cls) { var el = $('[data-screen="' + id + '"]'), y = el.scrollTop; el.innerHTML = html; if (INNER.indexOf(id) >= 0) addFind(el); el.scrollTop = y; if (cls) { el.classList.add(cls); setTimeout(function () { el.classList.remove(cls); }, 400); } canvas.refresh(); }
  function sk(w, h) { return '<span class="sk" style="width:' + w + ';height:' + h + 'px"></span>'; }
  function skeleton(n) { var s = ''; while (n--) s += '<div class="row" aria-hidden="true">' + sk('24px', 24) + '<span class="stack">' + sk(n % 2 ? '84%' : '66%', 20) + sk('44%', 16) + '</span></div>'; return s; }
  function backBtn(to) { return '<button class="barbtn back" data-act="back" aria-label="Back' + (to ? ' to ' + to : '') + '">' + ic('back') + '</button>'; }

  /* A project pop-up, only when there is more than one project to pick from. */
  function projects(kind) { var seen = {}; [].concat(kind === 'backlog' ? items() : Object.keys(W.G).map(function (k) { return W.G[k]; })).forEach(function (x) { if (mac === 'All Macs' || !many() || x.mac === mac) seen[x.project] = 1; }); return Object.keys(seen).sort(); }
  function filters(kind) {
    if (is('loading')) return '';
    var one = is('empty') || (projects(kind).length < 2 && !project), rel = kind === 'goals' ? releaseLink() : '';
    return one && !rel ? '' : '<div class="filters" data-section="' + (rel ? 'Filter and Releases' : 'Filter') + '" data-uh="' + kind + '.filter">' + (one ? '' : '<button class="barbtn pill" data-act="projects" data-id="' + kind + '" aria-haspopup="dialog" aria-label="Project: ' + (project || 'All projects') + '"><span>' + (project || 'All projects') + '</span>' + ic('down', 16) + '</button>') + rel + '</div>';
  }
  function none(what) { return '<div class="quiet" data-section="Nothing here" data-uh="' + canvas.screen + '.empty"><p class="title">No ' + what + (project ? ' in ' + project : '') + (mac !== 'All Macs' && many() ? ' on ' + mac : '') + '</p>' + (project || (mac !== 'All Macs' && many()) ? '<div>' + btn('Show all', 'showall', { cls: 'small' }) + '</div>' : '') + '</div>'; }

  /* ---- Rows ---- */
  function goalRow(k) {
    var g = W.G[k], s = look(g), c = count(g), live = 'dra'.indexOf(g.st) < 0 || part(g);
    return '<li><button class="row" data-goal="' + k + '" data-tone="' + s[2] + '" data-member="goal" data-uh="' + canvas.screen + '.row-goal">' + ic(s[1]) + '<span><span class="strong">' + g.name + '</span><span class="line">' + (g.st === 'd' ? '' : '<span class="state">' + word(g) + '</span> · ') + sentence(g, true) + '</span><span class="meta">' + [g.st === 'd' ? g.at : '', where(g, true)].filter(Boolean).join(' · ') + '</span>' + (live ? '<span class="progress">' + thread(g, g.key, 'inline') + '<span class="meta">' + c.done + ' of ' + c.of + '</span></span>' : '') + '</span><span class="go">' + ic('go', 16) + '</span></button></li>';
  }
  function why(t) { var w = t.wait.filter(function (i) { return W.T[i] && 'dk'.indexOf(W.T[i].st) < 0; }); return w; }
  function prWords(p) { return p.m ? 'Merged' : p.c === 'fail' ? 'Checks failing' : p.v === 'changes' ? 'Changes asked for' : p.c === 'pending' ? 'Checks running' : p.v === 'approved' ? 'Approved' : 'Waiting for review'; }
  function taskLine(t) {
    if (t.st === 'd') return '';
    if (t.st === 'p') { var w = why(t); return w.length ? 'After ' + W.T[w[0]].title + (w.length > 1 ? ', and ' + (w.length - 1) + ' more' : '') : ''; }
    return t.line || '';
  }
  function taskRow(t, full) {
    var s = ST[t.st], l = taskLine(t);
    return '<li><button class="row" data-task="' + t.id + '" data-tone="' + s[2] + '" data-member="task" data-uh="' + canvas.screen + '.row-task">' + ic(s[1]) + '<span><span class="strong">' + t.title + '</span>' + '<span class="line"><span class="state">' + word(t) + '</span>' + (l ? ' · ' + l : '') + '</span>' + (full ? '<span class="meta">' + [t.goal ? W.G[t.goal].name : '', where(t)].filter(Boolean).join(' · ') + '</span>' : t.pr && 'dk'.indexOf(t.st) < 0 ? '<span class="meta">#' + t.pr.n + ' · ' + prWords(t.pr) + '</span>' : '') + '</span><span class="go">' + ic('go', 16) + '</span></button></li>';
  }
  function items() { return Object.keys(W.B).map(function (k) { return W.B[k]; }).filter(function (b) { return b.st === 'open'; }); }
  function itemRow(b, full) {
    var k = KIND[b.kind], row = '<button class="row kindicon" data-item="' + b.id + '" data-tone="plain" data-member="item" data-uh="' + canvas.screen + '.row-item">' + ic(k[1]) + '<span><span class="strong">' + b.title + '</span><span class="meta">' + [k[0], b.age + ' ago', full ? where(b) : many() && mac === 'All Macs' ? b.mac : ''].filter(Boolean).join(' · ') + '</span></span><span class="go">' + ic('go', 16) + '</span></button>';
    if (full) return '<li>' + row + '</li>';
    return '<li class="rowwrap" data-row="' + b.id + '"><button class="under shut" data-act="shut" data-id="' + b.id + '" tabindex="-1">' + ic('no') + '<span>Drop</span></button>' + row + '</li>' + (fail['item:' + b.id] && !fail['item:' + b.id].first && canvas.screen === 'backlog' && fail['item:' + b.id].key === 'shut' ? '<li class="rowfail">' + failed('item:' + b.id, b.mac) + '</li>' : '');
  }
  function group(name, list, id, extra) { return list.length ? '<section class="group" data-section="' + name + '" data-uh="' + canvas.screen + '.' + id + '"><h2>' + name + '</h2><ul>' + list.join('') + '</ul>' + (extra || '') + '</section>' : ''; }

  /* ---- Goals ---- */
  function goals(cls) {
    var h = '<div class="page" data-tone="plain"><header class="bar main"><h1 class="headline">Goals</h1>' + macButton() + '</header>' + banner() + filters('goals') + '<div class="grow">';
    var pickG = function (f) { return Object.keys(W.G).filter(function (k) { return f(W.G[k].st) && shows(W.G[k]); }); };
    if (is('loading')) h += '<div class="group" aria-busy="true" aria-label="Loading">' + skeleton(6) + '</div>';
    else {
      var all = pickG(function () { return true; }), by = function (f, rank) { return all.filter(function (k) { return f(W.G[k]); }).sort(function (a, b) { var at = function (k) { return rank ? rank.indexOf(part(W.G[k]) ? 'w' : W.G[k].st) : 0; }; return at(a) - at(b); }); };
      if (is('empty')) all = [];
      var stuck = by(function (g) { return 'ngfcv'.indexOf(g.st) >= 0; }, 'ngfcv'), run = by(function (g) { return 'wbhu'.indexOf(g.st) >= 0 || part(g); }, 'wbhu'), ready = by(function (g) { return 'ra'.indexOf(g.st) >= 0 && !part(g); }), fin = by(function (g) { return g.st === 'd'; });
      if (!all.length) h += is('empty') ? '<div class="quiet" data-section="Nothing here" data-uh="goals.empty"><p class="title">No goals yet</p><p class="prose">Goals group tasks that run in order.</p><div><button class="linkbtn" data-act="elsewhere" data-id="Opens the form for a new goal">New goal</button></div></div>' : none('goals');
      var some = openMore.fin ? fin : fin.slice(0, 3);
      h += group('Stuck', stuck.map(goalRow), 'stuck') + group('Running', run.map(goalRow), 'running') + group('Ready to start', ready.map(goalRow), 'ready') + group('Finished', some.map(goalRow), 'finished', fin.length > some.length ? '<button class="linkbtn" data-act="more" data-id="fin">Show ' + (fin.length - some.length) + ' older</button>' : '');
    }
    put('goals', h + '</div><div style="height:var(--space-gutter)"></div>' + tabs('goals') + '</div>', cls);
  }

  /* ---- One goal ---- */
  var SECT = [['tasks', 'Tasks'], ['about', 'About'], ['atts', 'Attachments']];
  function att(a) { return '<li><button class="row kindicon" data-act="openlink" data-tone="plain">' + ic(a[0] === 'design' ? 'design' : 'doc') + '<span><span class="strong">' + a[1] + '</span><span class="meta">' + { design: 'Design', doc: 'Document', proposal: 'Proposal', results: 'Results', evidence: 'Proof' }[a[0]] + ' · ' + a[2] + '</span></span><span class="go">' + ic('open', 16) + '</span></button></li>'; }
  function waveOpen(g, i) { var k = g.id + ':' + i; if (openW[k] != null) return openW[k]; var L = g.waves[i].ids.map(function (x) { return W.T[x].st; }), small = count(g).of <= 20; return !L.every(function (s) { return s === 'd' || s === 'k'; }) && (small || L.some(function (s) { return s !== 'p' && s !== 'd'; })); }
  function wave(g, i) {
    var w = g.waves[i], L = w.ids.map(function (x) { return W.T[x]; }), n = L.filter(function (t) { return t.st === 'd' || t.st === 'k'; }).length, open = waveOpen(g, i), all = n === L.length;
    if (g.waves.length === 1) return '<ul>' + L.map(function (t) { return taskRow(t); }).join('') + '</ul>';
    return '<section class="wave" data-wave="' + i + '" data-section="Wave ' + (i + 1) + '" data-uh="goal.tasks.wave-' + (i + 1) + '"><h2><button class="wavehead" data-act="wave" data-id="' + i + '" aria-expanded="' + open + '"><b>Wave ' + (i + 1) + ' · ' + w.name + '</b><span class="meta">' + (all ? ic('tick', 16) + '<span>' + plural(L.length, 'task') + '</span>' : '<span>' + (n ? n + ' of ' + L.length : plural(L.length, 'task')) + '</span>') + '</span><span class="go">' + ic('go', 16) + '</span></button></h2>' + (open ? '<ul>' + L.map(function (t) { return taskRow(t); }).join('') + '</ul>' : '') + '</section>' +
      (g.stopAfter === i + 1 && !all ? '<p class="stopline">' + ic('flag') + '<span>Stops here for your review</span></p>' : '');
  }
  /* The first wave that isn't finished. */
  function waveNow(g) { var i = 0, n = g.waves.length; while (i < n - 1 && g.waves[i].ids.every(function (x) { return 'dk'.indexOf(W.T[x].st) >= 0; })) i++; return i; }
  function jumps(g) { return g.waves.length > 4 && (sect[g.id] || 'tasks') === 'tasks' && !is('empty', 'loading'); }
  function goalTasks(g) {
    var n = g.waves.length, h = '', done = 0, i;
    while (done < n && g.waves[done].ids.every(function (x) { return 'dk'.indexOf(W.T[x].st) >= 0; })) done++;
    if (is('empty')) return '<div class="quiet" data-section="No tasks" data-uh="goal.tasks.empty"><p class="title">No tasks planned yet</p></div>';
    if (g.check && 'ra'.indexOf(g.st) >= 0) h += '<div style="padding:var(--space-item) var(--in-r) 0 var(--in-l)" data-section="Plan check" data-uh="goal.tasks.check">' + '<div class="notice check" data-tone="needs" role="status">' + ic('warn') + '<span>Two tasks change the same file, so one may undo the other. On your Mac, make one wait for the other.</span><div class="links">' + g.check.map(function (i) { return '<button class="linkbtn" data-task="' + i + '">' + W.T[i].title + '</button>'; }).join('') + '</div></div>' + '</div>';
    if (n > 4) { var at = waveNow(g); h += '<div class="wavepick" data-section="Go to a wave" data-uh="goal.tasks.pick"><button class="barbtn" data-act="waves" aria-haspopup="dialog"><span>Wave ' + (at + 1) + ' of ' + n + '</span>' + ic('down', 16) + '</button></div>'; }
    if (done > 2 && done < n) {
      var open = !!openMore['done' + g.id], sum = 0; for (i = 0; i < done; i++) sum += g.waves[i].ids.length;
      h += '<section class="wave" data-section="Finished waves" data-uh="goal.tasks.finished"><h2><button class="wavehead" data-act="more" data-id="done' + g.id + '" aria-expanded="' + open + '"><b>Waves 1 to ' + done + '</b><span class="meta">' + ic('tick', 16) + '<span>' + plural(sum, 'task') + '</span></span><span class="go">' + ic('go', 16) + '</span></button></h2>';
      if (open) for (i = 0; i < done; i++) h += wave(g, i);
      h += '</section>';
    } else done = 0;
    for (i = done; i < n; i++) h += wave(g, i);
    return h;
  }
  function goalAbout(g) {
    var o = g.waves.length > 1 ? 'One wave at a time' : 'All at once, as places free up';
    return '<div class="body cols"><div class="col">' + (g.st === 'd' ? '' : '<section data-section="What it’s for" data-uh="goal.about.why"><h2>What it’s for</h2><p class="prose">' + g.tldr + '</p></section>') + '<section data-section="Done when" data-uh="goal.about.done"><h2>Done when</h2><p class="prose">' + g.outcome + '</p></section></div><div class="col"><section data-section="How it runs" data-uh="goal.about.settings"><h2>How it runs</h2><dl class="facts">' + [['Order', o], ['When it’s done', g.done], ['Jira tickets', g.jira]].map(function (f) { return '<div><dt>' + f[0] + '</dt><dd>' + f[1] + '</dd></div>'; }).join('') + '</dl></section></div></div>';
  }
  function goalActs(g) {
    var id = g.id, off = unreachable(g), o = function (x) { return Object.assign({ id: id, off: off }, x); }, main = function (l, a, face, x) { return btn(l, a, o(Object.assign({ cls: 'main', icon: face ? 'face' : '' }, x))); };
    if (is('empty')) return '';
    var hold = g.paused ? btn('Resume', 'resume', o({ icon: 'face' })) : btn('Pause', 'pause', o());
    switch (g.st) {
      case 'n': return hold + (off ? btn('Read the question', 'answer', { id: id }) : main('Answer', 'answer', 0, { off: false }));
      case 'g': return hold + (off ? btn('See the design', 'answer', { id: id }) : main('See the design', 'answer', 0, { off: false }));
      case 'f': return hold + main('See what failed', 'key', 0, { off: false });
      case 'c': return hold + main('Restart', 'restart', 1);
      case 'v': return main('Continue', 'cont');
      case 'w': case 'b': return hold;
      case 'h': return hold + main('Run now anyway', 'anyway', 1);
      case 'u': return main('Resume', 'resume', 1);
      case 'r': return btn('Run later', 'later', o()) + main(part(g) ? 'Run the rest' : 'Run now', 'run', 1);
      case 'a': return btn('Change time', 'later', o()) + main(part(g) ? 'Run the rest' : 'Run now', 'run', 1);
    }
    return '';
  }
  function dock(key, it, acts, uh) {
    var n = unreachable(it) ? (acts ? lostNotice(it, '') : '') : failed(key, it.mac);
    return n || acts ? '<div class="dock"><div class="actions" data-section="Actions" data-uh="' + uh + '.actions">' + n + (acts ? '<div class="buttons">' + acts + '</div>' : '') + '</div></div>' : '<div class="tail" style="height:max(var(--space-group), var(--uh-safe-bottom))"></div>';
  }
  function head(sc, title, right, jump) { return '<header class="bar">' + backBtn() + '<span class="mid"><span aria-hidden="true">' + title + '</span>' + (jump || '') + '</span>' + (right || '<span style="width:44px"></span>') + '</header>'; }
  function waiting(sc) { put(sc, '<div class="page" data-tone="plain">' + head(sc, '') + '<div class="field"><div class="ask" aria-busy="true" aria-label="Loading">' + sk('30%', 20) + sk('90%', 28) + sk('60%', 20) + '</div></div><div class="body"><div class="stack">' + sk('100%', 20) + sk('92%', 20) + sk('70%', 20) + '</div></div><div class="grow"></div></div>'); }
  function goal(cls) {
    if (is('loading')) return waiting('goal');
    var g = W.G[cur.goal], s = look(g), c = count(g), on = sect[g.id] || 'tasks', ran = 'dra'.indexOf(g.st) < 0 || part(g), stop = c.live.length;
    var h = '<div class="page" data-tone="' + (g.st === 'd' ? 'done' : s[2]) + '">' + head('goal', g.name, stop && !is('empty') ? '<button class="barbtn pill" data-act="askstop" data-id="' + g.id + '"' + (unreachable(g) ? ' aria-disabled="true"' : '') + '>Stop all</button>' : '', jumps(g) ? '<button class="barbtn jump" data-act="waves" data-id="bar" aria-haspopup="dialog" data-uh="goal.tasks.jump"><span></span>' + ic('down', 16) + '</button>' : '') +
      '<div class="field"><div class="ask" data-section="What it is" data-uh="goal.head"><div class="kind">' + ic(s[1], 20) + '<span role="status">' + word(g) + '</span>' + (is('empty') ? '' : '<span class="count">' + (ran ? c.done + ' of ' + c.of : plural(c.of, 'task')) + '</span>') + '</div><h1 class="title">' + g.name + '</h1><p class="prose">' + sentence(g) + '</p><p class="meta">' + g.ref + ' · ' + where(g) + (g.st === 'd' ? ' · ' + g.at : '') + '</p></div>' + (is('empty') ? '' : thread(g, 'ngfc'.indexOf(g.st) >= 0 ? g.key : '')) + '</div>' +
      '<div class="sects" role="tablist" aria-label="Goal" data-section="Sections" data-uh="goal.sections">' + SECT.map(function (x) { return '<button class="sect" role="tab" data-act="sect" data-id="' + x[0] + '" aria-selected="' + (on === x[0]) + '" tabindex="' + (on === x[0] ? 0 : -1) + '">' + x[1] + '</button>'; }).join('') + '</div><div class="grow" role="tabpanel" data-uh="goal.' + on + '">';
    h += on === 'tasks' ? goalTasks(g) : on === 'about' ? goalAbout(g) : g.atts.length && !is('empty') ? '<ul style="padding-top:var(--space-related)" data-section="Attachments" data-uh="goal.atts.list">' + g.atts.map(att).join('') + '</ul>' : '<div class="quiet"><p class="title">No attachments</p></div>';
    put('goal', h + '</div>' + dock('goal:' + g.id, g, goalActs(g), 'goal') + '</div>', cls); waveBar();
  }

  /* ---- One task ---- */
  function taskActs(t) {
    var id = t.id, off = unreachable(t), o = function (x) { return Object.assign({ id: id, off: off }, x); }, main = function (l, a, face, x) { return btn(l, a, o(Object.assign({ cls: 'main', icon: face ? 'face' : '' }, x))); };
    switch (t.st) {
      case 'n': return (off ? btn('Read the question', 'answer', { id: id }) : main('Answer', 'answer', 0, { off: false }));
      case 'g': return (off ? btn('See the design', 'answer', { id: id }) : main('See the design', 'answer', 0, { off: false }));
      case 'f': return btn('Go on without it', 'skip', o({ icon: 'face' })) + main('Try again', 'retry', 1);
      case 'c': return btn('Go on without it', 'skip', o({ icon: 'face' })) + main('Restart', 'trestart', 1);
      case 's': return btn('Start again', 'retry', o({ icon: 'face' })) + main('Resume', 'trestart', 1);
      case 'k': return main('Start again', 'retry', 1);
      case 'h': return main('Start now anyway', 'tanyway', 1);
      case 'a': return btn('Change time', 'tlater', o()) + main('Start now', 'tstart', 1);
      case 'p': if (why(t).length) return '';
      case 'q': return btn('Start later', 'tlater', o()) + main('Start now', 'tstart', 1);
    }
    return '';
  }
  function clip(key, text) { var first = text.split('\n\n')[0], long = text.length > 260, open = openMore[key]; return '<div class="prose' + (long && !open ? ' cut' : '') + '" style="white-space:pre-line">' + (open ? text : first) + '</div>' + (long && !open ? '<button class="linkbtn" data-act="more" data-id="' + key + '">Read the rest</button>' : ''); }
  function prBlock(p) {
    var L = [], add = function (tone, i, w) { L.push('<li data-tone="' + tone + '">' + ic(i) + '<span>' + w + '</span></li>'); };
    if (p.m) add('done', 'tick', 'Merged');
    else {
      add(p.c === 'pass' ? 'done' : p.c === 'fail' ? 'failed' : 'working', p.c === 'pass' ? 'tick' : p.c === 'fail' ? 'stop' : 'work', p.c === 'pass' ? 'Checks passed' : p.c === 'fail' ? 'Check failed: ' + p.f : 'Checks running');
      if (p.v !== 'none') add(p.v === 'approved' ? 'done' : p.v === 'changes' ? 'needs' : 'idle', p.v === 'approved' ? 'tick' : p.v === 'changes' ? 'again' : 'hour', p.v === 'approved' ? 'Approved' : p.v === 'changes' ? 'Changes asked for' : 'Waiting for review');
    }
    return '<section data-section="Pull request" data-uh="task.pr"><h2>Pull request</h2><ul class="prfacts">' + L.join('') + '</ul><button class="linkbtn" data-act="openlink" aria-label="Open #' + p.n + ' ' + p.t + ' on GitHub" style="text-align:start"><span>#' + p.n + ' ' + p.t + '</span>' + ic('open', 20) + '</button></section>';
  }
  function hist(t) { var g = t.goal && W.G[t.goal]; return t.hist || (t.hist = t.st === 'p' ? [['Dec 21, 4:10 PM', 'Taskboard', 'Added' + (g ? ' to ' + g.name : '') + '.']] : [[t.st === 'd' ? 'Dec 21, 6:30 PM' : '9:10 PM', 'Taskboard', t.st === 'd' ? 'Merged and done.' : 'Started on ' + t.mac + '.']]); }
  function log(t, words) { hist(t).unshift(['9:38 PM', 'You', words]); }
  function task(cls) {
    if (is('loading')) return waiting('task');
    var t = W.T[cur.task], g = t.goal && W.G[t.goal], s = ST[t.st], w = t.st === 'p' ? why(t) : [], live = 'wbng'.indexOf(t.st) >= 0;
    var line = w.length ? 'Starts after ' + (w.length === 1 ? 'one other task' : w.length + ' other tasks') : t.st === 'p' ? (g && g.st === 'a' ? 'Starts when its goal does, at ' + g.at : g && g.st === 'r' ? 'Its goal hasn’t been run' : g && g.st === 'u' ? 'Its goal is paused' : g && g.st === 'd' ? 'Its goal has finished' : '') : t.st === 'q' ? 'Next when an agent is free' : t.st === 'h' ? 'The usage limit is reached. It starts when the limit resets.' : t.st === 'd' ? '' : t.line || '';
    var h = '<div class="page" data-tone="' + s[2] + '">' + head('task', t.title, live ? '<button class="barbtn pill" data-act="asktstop" data-id="' + t.id + '"' + (unreachable(t) ? ' aria-disabled="true"' : '') + '>Stop</button>' : '') +
      '<div class="field"><div class="ask" data-section="What it is" data-uh="task.head"><div class="kind">' + ic(s[1], 20) + '<span role="status">' + word(t) + (t.age && 'wngfc'.indexOf(t.st) >= 0 ? ' ' + t.age + ('fc'.indexOf(t.st) >= 0 ? ' ago' : '') : '') + '</span></div><h1 class="title">' + t.title + '</h1>' + (line ? '<p class="prose">' + line + '</p>' : '') + '<div><p class="meta">' + t.ref + ' · ' + where(t) + '</p>' + (g ? '<button class="goallink" data-goal="' + g.id + '" data-member="goal link" data-uh="' + canvas.screen + '.goal-link">' + ic('goals', 16) + '<span>' + g.name + '</span>' + ic('go', 16) + '</button>' : '') + '</div></div>' + (g ? thread(g, t.id) : '') + '</div><div class="body cols"><div class="col">';
    if (w.length) h += '<section data-section="Waiting for" data-uh="task.waiting"><h2>Waiting for</h2><ul class="rows">' + w.map(function (i) { return taskRow(W.T[i]); }).join('') + '</ul></section>';
    if (t.why && 'fk'.indexOf(t.st) >= 0) h += '<section data-section="What stopped it" data-uh="task.why"><h2>What stopped it</h2><p class="why">' + t.why + '</p></section>';
    if (t.st === 'd') h += '<section data-section="Result" data-uh="task.result"><h2>Result</h2><p class="prose">' + (t.result || 'Done and merged. Nothing else changed.') + '</p></section>';
    if (t.pr) h += prBlock(t.pr);
    h += '<section data-section="What to do" data-uh="task.detail"><h2>What to do</h2>' + clip('detail' + t.id, t.detail || t.title + '. Hand it in as its own pull request, checked on a real screen.') + '</section></div><div class="col">';
    if (t.atts.length && !is('empty')) h += '<section data-section="Attachments" data-uh="task.atts"><h2>Attachments</h2><ul class="rows">' + t.atts.map(att).join('') + '</ul></section>';
    var H = hist(t), key = 'hist' + t.id, some = openMore[key] ? H : H.slice(0, 3);
    h += '<section data-section="History" data-uh="task.history"><h2>History</h2><ol class="events">' + some.map(function (e) { return '<li><p>' + e[2] + '</p><p class="meta">' + e[1] + ' · ' + e[0] + '</p></li>'; }).join('') + '</ol>' + (H.length > some.length ? '<button class="linkbtn" data-act="more" data-id="' + key + '">Show ' + (H.length - some.length) + ' older</button>' : '') + '</section></div></div><div class="grow"></div>';
    put('task', h + dock('task:' + t.id, t, taskActs(t), 'task') + '</div>', cls);
  }

  /* ---- Search ---- */
  var KB = '<div class="dock kbdock"><div class="kb" aria-hidden="true">' + ['qwertyuiop', 'asdfghjkl', 'zxcvbnm'].map(function (r) { return '<div>' + r.split('').map(function (c) { return '<span>' + c + '</span>'; }).join('') + '</div>'; }).join('') + '<div><span class="m">123</span><span class="w">space</span><span class="m">search</span></div></div></div>';
  var RECENT = ['release', 'quiet hour', 'volume', 'T3098'];
  /* One result. It shows only what the board's search returns (kind, title, state, project, goal), so no progress, age or latest line. */
  function hit(kind, id, icon, tone, title, state, meta, goal) { return '<li><button class="row" data-' + kind + '="' + id + '" data-tone="' + tone + '" data-member="result" data-uh="search.row-' + kind + '">' + ic(icon) + '<span><span class="strong">' + title + '</span>' + (goal ? '<span class="line"><span class="state">' + state + '</span> · ' + goal + '</span>' : '') + '<span class="meta">' + [state && !goal ? '<span class="state">' + state + '</span>' : ''].concat(meta).filter(Boolean).join(' · ') + '</span></span><span class="go">' + ic('go', 16) + '</span></button></li>'; }
  var IST = { reported: ['Report ready', 'needs'], ready: ['Plan ready', 'needs'], digging: ['Researching', 'working'], planning: ['Planning', 'working'], planned: ['Planned', 'idle'], 'new': ['Not looked into', 'idle'] };
  var KINDS4 = {
    goals: ['Goals', function () { return W.G; }, function (g) { var s = look(g); return hit('goal', g.id, s[1], s[2], g.name, word(g), [where(g)]); }],
    tasks: ['Tasks', function () { return W.T; }, function (t) { var s = ST[t.st]; return hit('task', t.id, s[1], s[2], t.title, word(t), [where(t)], t.goal ? W.G[t.goal].name : ''); }],
    backlog: ['Backlog', function () { return W.B; }, function (b) { return hit('item', b.id, KIND[b.kind][1], 'plain', b.title, '', [KIND[b.kind][0], where(b)]); }],
    ideas: ['Ideas', function () { return I; }, function (i) { return hit('idea', i.id, 'ideas', IST[i.state][1], i.title, IST[i.state][0], [where(i)]); }]
  };
  /* Every word matches the start of a word, the way the board's search does it; a number such as T3098 matches its own item. */
  function found(kind) {
    var words = query.trim().toLowerCase().split(/\s+/), all = KINDS4[kind][1]();
    return Object.keys(all).map(function (k) { all[k].id = all[k].id || k; return all[k]; }).filter(function (x) {
      if (kind === 'backlog' && x.st !== 'open') return false;
      if (many() && qmac !== 'All Macs' && x.mac !== qmac) return false;
      var T = ((x.name || x.title) + ' ' + x.ref).toLowerCase().split(/[^a-z0-9’]+/);
      return words.every(function (w) { return T.some(function (t) { return t.indexOf(w) === 0; }); });
    }).sort(function (a, b) { return ('dk'.indexOf(a.st || 'x') >= 0) - ('dk'.indexOf(b.st || 'x') >= 0); });
  }
  function results() {
    var q = query.trim();
    if (q.length < 2) return is('empty') ? '' : '<section class="group" data-section="Recent searches" data-uh="search.recent"><h2>Recent</h2><ul>' + RECENT.map(function (r) { return '<li><button class="choice" style="padding-inline:var(--in-l) var(--in-r)" data-act="recent" data-id="' + r + '">' + ic('clock') + '<span>' + r + '</span></button></li>'; }).join('') + '</ul></section>';
    if (is('loading')) return '<div class="group" aria-busy="true" aria-label="Searching">' + skeleton(5) + '</div>';
    /* The kind you came from is first. */
    var from = { backlog: 'backlog', item: 'backlog', ideas: 'ideas', idea: 'ideas' }[fromList.search], order = Object.keys(KINDS4), h = '';
    if (from) order = [from].concat(order.filter(function (k) { return k !== from; }));
    if (!is('empty')) order.forEach(function (k) { var L = found(k), n = openMore['s' + k] ? Math.min(100, 24 * openMore['s' + k]) : 4; h += group(KINDS4[k][0], L.slice(0, n).map(KINDS4[k][2]), k, L.length > n && n < 100 ? '<button class="linkbtn" data-act="more" data-id="s' + k + '">Show more</button>' : ''); });
    var one = qmac !== 'All Macs' && many();
    return h || '<div class="quiet" data-section="No match" data-uh="search.none"><p class="title">Nothing matches “' + esc(q) + '”' + (one ? ' on ' + qmac : '') + '</p>' + (one ? '<div>' + btn('Search every Mac', 'showall', { cls: 'small' }) + '</div>' : '') + '</div>' +
      (/^v\d|^\d+\.\d/i.test(q) || /^releases?$/.test(fromList.search) ? '<button class="disc" data-act="releases" data-uh="search.releases">' + ic('releases') + '<span>Look in Releases</span><span class="go">' + ic('go', 16) + '</span></button>' : '');
  }
  /* The long hint doesn't fit at the largest text sizes. */
  function hint() { return canvas.size.textScale === 2 && canvas.size.widthClass === 'compact' ? 'Search' : 'Goals, tasks, backlog, ideas'; }
  function search(cls) {
    put('search', '<div class="page" data-tone="plain"><header class="bar findbar" data-section="Search field" data-uh="search.bar">' + backBtn() + '<h1 class="hush">Search</h1><div class="searchbar">' + ic('search') + '<input id="q" type="search" enterkeyhint="search" autocomplete="off" autocapitalize="none" spellcheck="false" aria-label="Search goals, tasks, backlog and ideas" placeholder="' + hint() + '" value="' + esc(query) + '"><button data-act="clear" aria-label="Clear"' + (query ? '' : ' style="visibility:hidden"') + '>' + ic('no', 20) + '</button></div>' + (many() ? '<div class="macline">' + macButton() + '</div>' : '') + '</header>' + banner() + '<div class="grow" id="results" style="padding-bottom:var(--space-group)">' + results() + '</div><p class="hush" role="status" id="heard"></p>' + KB + '</div>', cls);
  }

  /* ---- Needs me and one of its items, as approved in the first phone design ---- */
  function item(id) { var it = Object.assign({ id: id }, ITEMS[id]); if (is('one-mac')) it.mac = 'Mac Studio'; if (is('long') && id === 'q1') it.title += LONGQ; return it; }
  function needThread(it) { var s = '', n, done = it.at - 1 - (it.run || 0); for (n = 1; n <= it.of; n++) s += '<i class="' + (n === it.at ? 'y' : n <= done ? 'd' : n < it.at ? 'r' : '') + '"></i>'; return '<div class="thread" role="img" aria-label="Task ' + it.at + ' of ' + it.of + ' is waiting on you. ' + done + ' done." data-member="thread">' + s + '</div>'; }
  function sendRow(it) { var off = unreachable(it); return '<div class="buttons">' + btn('Send at 8:00 AM', 'elsewhere', { id: 'Works as in the approved Needs me', off: off, cls: canvas.screen === 'needs' ? 'raised' : '' }) + btn('Send now', 'elsewhere', { id: 'Works as in the approved Needs me', off: off, cls: 'main' }) + '</div>'; }
  function needs(cls) {
    var L = is('empty') ? [] : ['q1', 'q2', 'f1', 'c1', 'r1', 'd1', 't1'].filter(function (id) { return mac === 'All Macs' || !many() || ITEMS[id].mac === mac; }), it = L.length && item(L[0]), load = is('loading');
    var h = '<div class="page" data-tone="' + (load || !it ? 'plain' : it.tone) + '"><header class="bar main"><h1 class="headline">Needs me</h1>' + macButton() + '</header>' + banner() + '<div class="field">';
    if (load) h += '<div class="ask" aria-busy="true" aria-label="Loading">' + sk('30%', 20) + sk('90%', 28) + sk('60%', 28) + sk('100%', 52) + sk('100%', 52) + '</div>';
    else if (it) h += '<div class="ask" data-section="Most urgent" data-uh="needs.lead"><div class="kind">' + ic(it.icon, 20) + '<span>' + it.kind + ' ' + it.age + '</span></div><div><button class="asklink" data-need="' + it.id + '"><span class="title">' + it.title.replace(/\S+$/, '<span class="last">$&' + ic('go', 20) + '</span>') + '</span></button>' + holds(it) + '<p class="meta">' + where(it) + '</p></div>' + (it.options ? optionRows(it, true) + (pick[it.id] != null ? '<div class="reveal">' + sendRow(it) + '</div>' : '') : '') + '</div>' + needThread(it);
    h += '</div><div class="grow">';
    if (load) h += '<div class="group">' + skeleton(4) + '</div>';
    else if (!it) h += '<div class="quiet" data-section="Nothing waiting" data-uh="needs.empty"><p class="title">No agents are waiting on you</p></div>';
    else ['Agents waiting', 'Stopped', 'Decide', 'Your to-dos'].forEach(function (g) { h += group(g, L.slice(1).filter(function (id) { return ITEMS[id].group === g; }).map(function (id) { var x = item(id); return '<li><button class="row" data-need="' + id + '" data-tone="' + x.tone + '" data-member="item">' + ic(x.icon) + '<span><span class="strong">' + x.title + '</span><span class="meta">' + x.kind + ' ' + x.age + ' · ' + where(x) + '</span></span><span class="go">' + ic('go', 16) + '</span></button></li>'; }), g.toLowerCase().replace(/[^a-z]+/g, '-')); });
    put('needs', h + '</div><div style="height:var(--space-gutter)"></div>' + tabs('needs') + '</div>', cls);
  }
  function needPage(cls) {
    if (is('loading')) return waiting('need');
    var it = item(cur.need), off = unreachable(it), A = { question: '', design: ['Send back', 'Approve'], todo: ['', 'Done'], review: ['', 'Continue'], broke: ['Go on without it', 'Try again'], closed: ['', 'Restart'] }[it.screen], say = 'Works as in the approved Needs me';
    var h = '<div class="page" data-tone="' + it.tone + '">' + head('need', it.title, '<button class="barbtn pill" data-act="elsewhere" data-id="' + say + '"' + (off ? ' aria-disabled="true"' : '') + '>' + ic('clock', 20) + '<span>Later</span></button>') +
      '<div class="field"><div class="ask" data-section="What it is" data-uh="need.head"><div class="kind">' + ic(it.icon, 20) + '<span>' + it.kind + ' ' + it.age + '</span></div><h1 class="title">' + it.title + '</h1>' + holds(it) + '<p class="meta">' + it.ref + ' · ' + where(it) + '</p>' + (it.goal ? '<p class="meta goalname">' + ic('goals', 16) + '<span>' + it.goal + '</span></p>' : '') + '</div>' + needThread(it) + '</div>' + BODY[it.screen](it) + '<div class="grow"></div>';
    put('need', h + '<div class="dock"><div class="actions" data-section="Actions" data-uh="need.actions">' + (off ? lostNotice(it, '') : '') + (A ? '<div class="buttons">' + (A[0] ? btn(A[0], 'elsewhere', { id: say, off: off }) : '') + btn(A[1], 'elsewhere', { id: say, off: off, cls: 'main' }) + '</div>' : sendRow(it)) + '</div></div></div>', cls);
  }

  /* ---- Ideas and one idea, as approved in the third phone design ---- */
  function ideas(cls) {
    var L = Object.keys(I).filter(function (k) { return mac === 'All Macs' || I[k].mac === mac; }), n = items().filter(function (b) { return mac === 'All Macs' || !many() || b.mac === mac; }).length;
    var rows = function (st) { return L.filter(function (k) { return st.indexOf(I[k].state) >= 0; }).map(function (k) { var x = I[k], s = IST[x.state]; return '<li><button class="row" data-idea="' + k + '" data-tone="' + s[1] + '" data-member="item">' + ic('ideas') + '<span><span class="strong">' + x.title + '</span><span class="meta"><span class="state">' + s[0] + '</span> · ' + where(x) + '</span></span><span class="go">' + ic('go', 16) + '</span></button></li>'; }); };
    var h = '<div class="page" data-tone="plain"><header class="bar main"><h1 class="headline">Ideas</h1>' + macButton() + '</header>' + banner() + '<div class="grow">';
    if (is('loading')) h += '<div class="group" aria-busy="true" aria-label="Loading">' + skeleton(6) + '</div>';
    else h += (is('empty') ? '<div class="quiet" data-section="No ideas" data-uh="ideas.empty"><p class="title">No ideas yet</p></div>' : group('Ready to decide', rows(['reported']), 'ready') + group('With Claude', rows(['digging', 'planning']), 'busy') + group('Not looked into', rows(['new']), 'new')) +
      '<section class="rest" data-section="Backlog" data-uh="ideas.rest"><button class="disc" data-act="backlog">' + ic('backlog') + '<span>Backlog</span><span class="meta">' + (n ? n + ' open' : 'Empty') + '</span><span class="go">' + ic('go', 16) + '</span></button></section>';
    put('ideas', h + '</div>' + tabs('ideas') + '</div>', cls);
  }
  function ideaPage(cls) {
    if (is('loading')) return waiting('idea');
    var it = I[cur.idea], s = IST[it.state], off = unreachable(it), say = 'Works as in the approved Ideas';
    var h = '<div class="page" data-tone="' + (it.state === 'new' ? 'plain' : s[1]) + '">' + head('idea', it.title) + '<div class="field"><div class="ask" data-section="The idea" data-uh="idea.head"><div class="kind">' + ic('ideas', 20) + '<span role="status">' + s[0] + '</span></div><h1 class="title">' + it.title + '</h1>' + (it.detail ? '<p class="prose">' + it.detail + '</p>' : '') + '<p class="meta">' + it.ref + ' · ' + where(it) + '</p></div>' + (it.state === 'digging' ? '<div class="thread" role="img" aria-label="Researching"><i class="r"></i></div>' : '') + '</div>';
    if (it.gist) h += '<div class="body report"><section class="stack" data-section="Verdict" data-uh="idea.verdict"><p class="gist">' + it.gist + '</p><p class="facts"><span>' + ic({ fits: 'tick', partly: 'question' }[it.verdict], 20) + { fits: 'Fits', partly: 'Partly fits' }[it.verdict] + '</span><span>' + it.size + ' size</span><span>' + it.risk + '</span></p></section><section data-section="Ways to do it" data-uh="idea.ways"><h2>Ways to do it</h2><ul class="ways">' + it.ways.map(function (w) { return '<li><p class="strong"><span>' + w[0] + '</span>' + (w[1] ? '<span class="lean">' + ic('tick', 16) + 'Suggested</span>' : '') + '</p><p class="pro">' + ic('plus', 20) + '<span>' + w[2] + '</span></p><p class="pro">' + ic('no', 20) + '<span>' + w[3] + '</span></p></li>'; }).join('') + '</ul></section></div>';
    var a = it.state === 'reported' ? btn('Plan it', 'elsewhere', { id: say, off: off, cls: 'main' }) : it.state === 'new' ? btn('Look into it', 'elsewhere', { id: say, off: off, cls: 'main' }) : '';
    put('idea', h + '<div class="grow"></div>' + (a ? '<div class="dock"><div class="actions" data-section="Actions" data-uh="idea.actions">' + (off ? lostNotice(it, '') : '') + '<div class="buttons">' + a + '</div></div></div>' : '<div class="tail" style="height:max(var(--space-group), var(--uh-safe-bottom))"></div>') + '</div>', cls);
  }

  /* ---- Releases: no tab. It opens from Goals, and its pages are the approved ones. ---- */
  function fillReleases() {
    var S = 'Mac Studio', M = 'Mac mini';
    R = { r2: { name: 'v1.3.0', project: 'roon-bridge', mac: S, state: 'failed', when: '9:20 PM' }, r1: { name: 'v0.8.1', project: 'mac-release', mac: M, state: 'building', when: '4 min' }, r3: { name: 'v3.2', project: 'studio-site', mac: S, state: 'waiting', goal: ['One header on every page', 6, 9] },
      r4: { name: 'v2.4.1', project: 'taskboard', mac: S, state: 'out', when: 'Dec 19', tasks: 12, notes: 'A quieter start page: what needs you first, everything else folded away.' }, r5: { name: 'v2.4.0', project: 'taskboard', mac: S, state: 'out', when: 'Dec 12', tasks: 31 }, r6: { name: 'v2.3.2', project: 'taskboard', mac: S, state: 'out', when: 'Dec 4', tasks: 5 },
      r8: { name: 'v0.8.0', project: 'mac-release', mac: M, state: 'out', when: 'Dec 20', tasks: 7 }, r9: { name: 'v1.2.4', project: 'roon-bridge', mac: S, state: 'out', when: 'Nov 30', tasks: 4 }, r10: { name: 'v3.1', project: 'studio-site', mac: S, state: 'out', when: 'Dec 2', tasks: 9 } };
    if (is('calm', 'empty')) { delete R.r1; delete R.r2; delete R.r3; }
    relProject = 'taskboard';
  }
  function onMac(r) { return mac === 'All Macs' || !many() || r.mac === mac; }
  function going() { return ['r2', 'r1', 'r3'].filter(function (k) { return R[k] && onMac(R[k]); }); }
  function relProjects() { return Object.keys(WORK).filter(function (p) { return Object.keys(R).some(function (k) { return R[k].project === p && onMac(R[k]); }); }); }
  /* Quiet until a release fails or is building. Failed wins. */
  function releaseLink() {
    var L = going(), n = function (st) { return L.filter(function (k) { return R[k].state === st; }).length; }, bad = n('failed'), run = n('building'), tone = bad ? 'failed' : run ? 'working' : 'idle';
    return '<button class="barbtn rel" data-act="releases" data-tone="' + tone + '" data-member="releases" data-uh="goals.releases">' + ic(bad ? 'stop' : 'releases', 20) + '<span>Releases' + (bad ? ' · <span class="state">' + bad + ' failed</span>' : run ? ' · <span class="state">' + run + ' building</span>' : '') + '</span>' + ic('go', 16) + '</button>';
  }
  var REL = { building: ['working', 'releases', 'Building'], waiting: ['idle', 'clock', 'Waiting'], failed: ['failed', 'stop', 'Failed'], out: ['done', 'tick', 'Out'] };
  function relRow(k, plain) { var r = R[k], S = REL[r.state]; return '<li><button class="row" data-release="' + k + '" data-tone="' + S[0] + '" data-member="item">' + ic(S[1]) + '<span><span class="strong">' + r.name + '</span><span class="meta"><span class="state">' + S[2] + (r.state === 'building' ? ', ' + r.when : r.state === 'waiting' ? ' for ' + r.goal[0] : ' ' + r.when) + '</span>' + (plain ? '' : ' · ' + where(r)) + '</span></span><span class="go">' + ic('go', 16) + '</span></button></li>'; }
  function changes(p) { return WORK[p].work.reduce(function (n, w) { return n + w[1].length; }, 0); }
  function changeList(p) {
    var cap = openMore.work ? 0 : 4, n = 0, all = changes(p), h = WORK[p].work.map(function (w) { var L = cap ? w[1].slice(0, Math.max(0, cap - n)) : w[1]; n += w[1].length; return L.length ? '<div><h3>' + w[0] + '</h3><ul>' + L.map(function (t) { return '<li class="prose">' + t + '</li>'; }).join('') + '</ul></div>' : ''; }).join('');
    return '<div class="work">' + h + '</div>' + (cap && all > cap ? '<button class="linkbtn" data-act="more" data-id="work">Show all ' + all + '</button>' : '');
  }
  function releases(cls) {
    var ps = relProjects(), p = ps.indexOf(relProject) >= 0 ? relProject : ps[0], L = going(), k = L.filter(function (x) { return R[x].project === p; })[0], n = changes(p), empty = is('empty'), load = is('loading'), one = Object.keys(R).filter(function (x) { return R[x].project === p; })[0];
    var h = '<div class="page" data-tone="' + (load || empty || L.length ? 'plain' : 'release') + '"><header class="bar main">' + backBtn('Goals') + '<h1 class="headline">Releases</h1>' + macButton() + '</header>' + banner();
    if (load) h += '<div class="field"><div class="ask" aria-busy="true" aria-label="Loading">' + sk('34%', 20) + sk('80%', 28) + sk('100%', 52) + '</div></div><div class="grow"><div class="group">' + skeleton(4) + '</div>';
    else {
      h += group('In progress', L.map(function (x) { return relRow(x); }), 'now') + '<div class="field"' + (empty ? '' : ' data-tone="release"') + '><div class="ask" data-section="Next release" data-uh="releases.lead">' + (ps.length > 1 ? '<button class="projbtn" data-act="relprojects" aria-haspopup="dialog" aria-label="Project: ' + p + '"><span>' + p + '</span>' + ic('down', 16) + '</button>' : '<p class="projbtn">' + p + '</p>') +
        (empty ? '<p class="title">Everything finished is out in ' + WORK[p].since + '</p>' : k ? '<p class="title">' + n + ' changes in ' + R[k].name + '</p>' : '<p class="title">' + n + ' changes since ' + WORK[p].since + '</p><div class="buttons">' + btn('Cut a release', 'elsewhere', { id: 'Opens the form for it, as approved', cls: 'main', off: unreachable(R[one]) }) + '</div>') + '</div></div><div class="grow">';
      if (!empty) h += '<section class="group padded" data-section="Not released yet" data-uh="releases.unreleased"><h2>Not released yet</h2>' + changeList(p) + '</section>';
      h += group('Earlier', Object.keys(R).filter(function (x) { return x !== k && R[x].project === p; }).map(function (x) { return relRow(x, true); }), 'earlier') + '<div style="height:var(--space-gutter)"></div>';
    }
    put('releases', h + '</div>' + tabs('goals') + '</div>', cls);
  }
  function releasePage(cls) {
    if (is('loading')) return waiting('release');
    var r = R[cur.release] || R.r4, S = REL[r.state], off = unreachable(r), g = r.goal;
    var word = r.state === 'building' ? 'Building, ' + r.when : r.state === 'failed' ? 'Failed at ' + r.when : r.state === 'out' ? 'Out since ' + r.when : 'Waiting for ' + g[0];
    var h = '<div class="page" data-tone="' + S[0] + '">' + head('release', r.name) + '<div class="field"><div class="ask" data-section="The release" data-uh="release.head"><div class="kind">' + ic(S[1], 20) + '<span role="status">' + word + '</span></div><h1 class="ver">' + r.name + '</h1><p class="meta">' + where(r) + '</p></div>' + (r.state === 'building' ? '<div class="thread" role="img" aria-label="Building"><i class="r"></i></div>' : g ? '<p class="meta threadnote">' + g[1] + ' of ' + g[2] + ' tasks</p>' : '') + '</div><div class="body cols">';
    if (r.state === 'failed') h += '<section class="stack" data-section="Why it failed" data-uh="release.why"><h2>Why it failed</h2><p class="prose">Signing failed. One file inside the app, roon-link, has no signature.</p></section>';
    if (r.state === 'building') h += '<section class="stack" data-section="Build output" data-uh="release.log"><h2>Build output</h2><p class="why log">Signing Release.app\nSigned 9 files\nSending Release.app to Apple\nWaiting for Apple to check it</p></section>';
    if (r.notes) h += '<section data-section="Notes" data-uh="release.notes"><h2>Notes</h2><p class="prose">' + r.notes + '</p></section>';
    h += '<section data-section="In it" data-uh="release.work"><h2>' + (r.tasks || changes(r.project)) + ' changes</h2>' + changeList(r.project) + '</section></div><div class="grow"></div>';
    var say = 'Works as in the approved Releases', a = r.state === 'waiting' ? btn('Cancel the cut', 'elsewhere', { id: say, off: off }) : btn(r.state === 'out' ? 'Open its page' : 'Open the build', 'openlink', { icon: 'open' }) + (r.state === 'failed' ? btn('Cut again', 'elsewhere', { id: say, off: off, cls: 'main' }) : '');
    put('release', h + '<div class="dock"><div class="actions" data-section="Actions" data-uh="release.actions">' + (off && r.state !== 'out' ? lostNotice(r, '') : '') + '<div class="buttons">' + a + '</div></div></div></div>', cls);
  }
  /* An alert opens its own thing, with the pages above it behind it, so Back goes up the app and never to an empty screen. */
  var LOCK = { q: { t: 'Question', b: 'Where should the Roon bridge run?', at: '9:39 PM', to: ['needs', ['need', 'q1']] }, r: { t: 'Release failed', b: 'v1.3.0 of roon-bridge. One file has no signature.', at: '9:20 PM', to: ['goals', ['releases'], ['release', 'r2']] }, c: { t: 'Terminal closed', b: 'Retry a failed notarisation once', at: '8:41 PM', to: ['needs', ['need', 'c1']] } };
  function lock() {
    var app = '<span class="app" aria-hidden="true"><i></i><i></i><i></i></span>';
    put('lock', '<div class="lock"><div class="when"><p>Tuesday, December 22</p><p class="clock">9:41</p></div><div class="pile" data-section="Alerts" data-uh="lock.alerts">' + (is('empty') ? '' : Object.keys(LOCK).filter(function (k) { return !(k === 'r' && is('calm')) && !(k === 'c' && is('one-mac')); }).map(function (k) { var n = LOCK[k]; return '<button class="note" data-act="lock-open" data-id="' + k + '" data-uh="lock.alerts.' + k + '">' + app + '<span><span class="top">' + n.t + '<span>' + n.at + '</span></span><span>' + n.b + '</span></span></button>'; }).join('')) + '</div></div>');
  }

  function backlog(cls) {
    var h = '<div class="page" data-tone="plain"><header class="bar main">' + backBtn('Ideas') + '<h1 class="headline">Backlog</h1>' + macButton() + '</header>' + banner() + filters('backlog') + '<div class="grow">', L = items().filter(shows), P = {};
    if (is('loading')) h += '<div class="group" aria-busy="true" aria-label="Loading">' + skeleton(6) + '</div>';
    else {
      L.forEach(function (b) { (P[b.project] = P[b.project] || []).push(b); });
      if (!L.length) h += is('empty') ? '<div class="quiet" data-section="Nothing here" data-uh="backlog.empty"><p class="title">Nothing in the backlog</p><p class="prose">Follow-ups and bugs that agents find land here.</p></div>' : none('open items');
      Object.keys(P).sort().forEach(function (p) { h += project ? '<ul class="group" data-section="' + p + '" data-uh="backlog.list">' + P[p].map(function (b) { return itemRow(b); }).join('') + '</ul>' : group(p, P[p].map(function (b) { return itemRow(b); }), p); });
      var gone = shut.map(function (i) { return W.B[i]; }).filter(shows), open = openMore.shut;
      if (gone.length) h += '<section class="rest" data-section="Dropped today" data-uh="backlog.closed"><button class="disc" data-act="more" data-id="shut" aria-expanded="' + !!open + '">' + ic('no') + '<span>Dropped today</span><span class="meta">' + gone.length + '</span><span class="go">' + ic('go', 16) + '</span></button>' + (open ? '<ul>' + gone.map(function (b) { return '<li><div class="putrow"><span><span class="strong">' + b.title + '</span><br><span class="meta">' + KIND[b.kind][0] + ' · ' + where(b) + '</span></span>' + btn('Reopen', 'reopen', { id: b.id, cls: 'small', off: unreachable(b), aria: 'Reopen: ' + b.title }) + '</div>' + (fail['item:' + b.id] ? '<div class="rowfail">' + failed('item:' + b.id, b.mac) + '</div>' : '') + '</li>'; }).join('') + '</ul>' : '') + '</section>';
    }
    put('backlog', h + '</div><div style="height:var(--space-gutter)"></div>' + tabs('ideas') + '</div>', cls);
  }
  function itemPage(cls) {
    if (is('loading')) return waiting('item');
    var b = W.B[cur.item], k = KIND[b.kind], g = b.goal && W.G[b.goal], t = b.task && W.T[b.task], shutNow = b.st === 'shut', off = unreachable(b);
    var h = '<div class="page" data-tone="' + (t ? ST[t.st][2] : 'plain') + '">' + head('item', b.title) + '<div class="field"><div class="ask" data-section="What it is" data-uh="item.head"><div class="kind">' + ic(t ? 'tick' : shutNow ? 'no' : k[1], 20) + '<span role="status">' + (t ? 'Now task ' + t.ref : shutNow ? 'Dropped' : k[0] + ' · ' + b.age + ' ago') + '</span></div><h1 class="title">' + b.title + '</h1><div><p class="meta">' + b.ref + ' · ' + where(b) + '</p>' + (g ? '<button class="goallink" data-goal="' + g.id + '" data-member="goal link" data-uh="' + canvas.screen + '.goal-link">' + ic('goals', 16) + '<span>' + g.name + '</span>' + ic('go', 16) + '</button>' : '') + '</div></div></div><div class="body cols" style="padding-top:var(--space-related)"><div class="col"><section data-section="What happens" data-uh="item.detail"><h2>What happens</h2><p class="prose">' + b.detail + '</p></section></div><div class="col">' +
      (b.said ? '<section data-section="What it said" data-uh="item.said"><h2>What it said</h2><p class="why" style="white-space:pre-wrap">' + esc(b.said) + '</p></section>' : '') + (b.how ? '<section data-section="Suggested fix" data-uh="item.how"><h2>Suggested fix</h2><p class="prose">' + b.how + '</p></section>' : '') + '</div></div><div class="grow"></div>';
    var acts = t ? btn('Open the task', 'opentask', { id: t.id }) : shutNow ? btn('Reopen', 'reopen', { id: b.id, off: off }) : btn('Drop', 'shut', { id: b.id, off: off, aria: 'Drop, not worth doing' }) + btn('Start', 'promote', { id: b.id, off: off, cls: 'main', icon: 'face' });
    put('item', h + dock('item:' + b.id, t ? {} : b, acts, 'item') + '</div>', cls);
  }

  /* ---- Sheets ---- */
  var layer = $('#layer'), opener = null;
  function openLayer(html, from) { opener = from ? { act: from.getAttribute('data-act'), id: from.getAttribute('data-id') } : opener; layer.innerHTML = html; layer.hidden = false; var s = $('[data-screen="' + canvas.screen + '"]'); if (s) s.inert = true; var f = layer.querySelector('[data-first]') || layer.querySelector('[aria-checked="true"]') || layer.querySelector('button'); if (f) f.focus({ preventScroll: true }); canvas.refresh(); }
  function closeLayer(keep) { if (layer.hidden) return; layer.hidden = true; layer.innerHTML = ''; $$('[data-screen]').forEach(function (s) { s.inert = false; }); if (!keep && opener) refind(opener); canvas.refresh(); }
  function shown(sel) { return $$(sel).filter(function (e) { return e.getClientRects().length; })[0]; }
  function refind(o) { var b = shown('[data-screen="' + canvas.screen + '"] [data-act="' + o.act + '"]' + (o.id ? '[data-id="' + o.id + '"]' : '')); if (b) b.focus({ preventScroll: true }); else focusTitle(); }
  function sheet(title, inner, from, back) { openLayer('<div class="scrim" data-act="close"></div><div class="sheet" role="dialog" aria-modal="true" aria-label="' + title + '" data-section="Sheet" data-uh="sheet"><header><h2 class="title">' + title + '</h2>' + btn(back ? 'Back' : 'Close', back || 'close', { cls: 'small' }) + '</header>' + inner + '</div>', from); }
  function choice(icon, label, act, id, right, extra) { return '<button class="choice" data-act="' + act + '" data-id="' + id + '"' + (extra || '') + '>' + ic(icon) + '<span>' + label + '</span>' + (right || '') + '</button>'; }
  function radio(on) { return ' role="radio" aria-checked="' + !!on + '"'; }
  var TICK = '<span class="tick">' + ic('tick') + '</span>';
  function reachSheet(from) {
    offered = true;
    var row = function (i, t, m) { return '<li class="result need">' + ic(i) + '<span><span class="strong">' + t + '</span><br><span class="meta">' + m + '</span></span></li>'; };
    sheet('From other networks', '<div class="pad"><p class="prose">Tailscale is a private network app. With it on this iPhone and on a Mac, the two can connect from anywhere.</p><ul>' + row('phone', 'On this iPhone', 'Install Tailscale and sign in.') + row('mac', 'On each Mac, next time you’re there', 'Install it and sign in to the same account. You won’t need to scan the code again.') + '</ul><div class="buttons">' + btn('Get Tailscale', 'openlink', { cls: 'main' }) + '</div></div>', from);
  }
  function macSheet(from) {
    var lostNow = is('away') ? 'On another network' : 'Can’t reach it', agents = function (m) { return plural(Object.keys(W.T).filter(function (k) { return W.T[k].mac === m && 'wb'.indexOf(W.T[k].st) >= 0; }).length, 'agent') + ' working'; }, M = [['Mac Studio', cut() ? lostNow : agents('Mac Studio')], ['Mac mini', cut() || is('mac-down') ? lostNow : agents('Mac mini')]];
    var inner = many() ? '<div role="radiogroup" aria-label="Show work from">' + [['All Macs', '']].concat(M).map(function (m) { return choice(m[0] === 'All Macs' ? 'needs' : m[1] === lostNow ? 'off' : 'mac', '<span class="strong">' + m[0] + '</span>' + (m[1] ? '<br><span class="meta">' + m[1] + '</span>' : ''), 'mac', m[0], onMacNow() === m[0] ? TICK : '', radio(onMacNow() === m[0])); }).join('') + '</div>' : '<div class="choice">' + ic('mac') + '<span><span class="strong">Mac Studio</span><br><span class="meta">' + M[0][1] + '</span></span></div>';
    sheet(many() ? 'Show work from' : 'Mac', inner + '<div style="height:1px;margin:var(--space-related) var(--space-gutter);background:var(--color-divider)"></div>' + choice('plus', 'Connect ' + (many() ? 'a' : 'another') + ' Mac', 'elsewhere', 'Opens Connect a Mac') + choice('away', 'Connect from other networks', 'reach', ''), from);
  }
  function projectSheet(kind, from) { sheet('Show project', '<div role="radiogroup" aria-label="Project">' + [''].concat(projects(kind)).map(function (p) { return choice(p ? 'ring' : 'needs', '<span class="strong">' + (p || 'All projects') + '</span>', 'project', p, project === p ? TICK : '', radio(project === p)).replace(/<svg.*?<\/svg>/, '').replace('class="choice"', 'class="choice" style="grid-template-columns:1fr auto"'); }).join('') + '</div>', from); }
  function waveSheet(g, from) {
    var at = from.getAttribute('data-id') === 'bar' ? seen(g) : waveNow(g);
    sheet('Go to a wave', '<div>' + g.waves.map(function (w, i) { var L = w.ids.map(function (x) { return W.T[x].st; }), n = L.filter(function (s) { return 'dk'.indexOf(s) >= 0; }).length, s = n === L.length ? 'd' : L.filter(function (x) { return 'ngfc'.indexOf(x) >= 0; })[0] || (L.indexOf('w') >= 0 ? 'w' : L.indexOf('h') >= 0 ? 'h' : 'p'); return '<div data-tone="' + ST[s][2] + '">' + choice(ST[s][1], '<span class="strong">' + (i + 1) + ' · ' + w.name + '</span><br><span class="meta">' + ST[s][0] + '</span>', 'gowave', i, right(n && n < L.length ? n + ' of ' + L.length : plural(L.length, 'task'), i === at), i === at ? ' aria-current="true" data-first' : '') + '</div>'; }).join('') + '</div>', from);
    var b = layer.querySelector('[data-first]'), s = $('.sheet'); if (b) s.scrollTop = b.offsetTop - s.clientHeight / 2;
  }
  function right(words, on) { return '<span class="right"><span class="meta">' + words + '</span>' + (on ? TICK : '') + '</span>'; }
  /* The wave at the top of the screen, and the jump that takes the title's place in the top bar once the one in the list has gone. */
  function box(el) { var s = $('[data-screen="goal"]'), b = s.getBoundingClientRect(), e = el.getBoundingClientRect(), z = b.width / s.offsetWidth || 1; return { top: (e.top - b.top) / z, bottom: (e.bottom - b.top) / z }; }
  function seen(g) { var bar = $('[data-screen="goal"] .bar'), low = Math.max(0, box(bar).bottom) + 12, at = -1; $$('[data-screen="goal"] [data-wave]').forEach(function (w) { if (box(w).top <= low) at = +w.getAttribute('data-wave'); }); return at < 0 ? waveNow(g) : at; }
  function waveBar() {
    var s = $('[data-screen="goal"]'), j = s.querySelector('.jump'), p = s.querySelector('.wavepick'); if (!j || !p) { s.classList.remove('past'); return; }
    var g = W.G[cur.goal]; s.classList.toggle('past', box(p).bottom < box(s.querySelector('.bar')).bottom + 8);
    var words = 'Wave ' + (seen(g) + 1) + ' of ' + g.waves.length; if (j.firstChild.textContent !== words) j.firstChild.textContent = words;
  }
  /* Later: two usual times and a wheel. The time is kept by the Mac. */
  var when = { d: 0, h: 11, m: 0, p: 1 }, DAYS = ['Today', 'Tomorrow', 'Thu, Dec 24', 'Fri, Dec 25', 'Sat, Dec 26', 'Sun, Dec 27', 'Mon, Dec 28'];
  function laterSheet(kind, id, from) {
    var it = kind === 'task' ? W.T[id] : W.G[id], set = it.st === 'a', R = [['Tonight', '11:00 PM'], ['Tomorrow, when work hours start', '8:00 AM tomorrow']];
    layer.setAttribute('data-kind', kind); layer.setAttribute('data-item', id);
    var usual = R.some(function (o) { return it.at === o[1]; });
    sheet(set ? 'Change start time' : kind === 'task' ? 'Start later' : 'Run later', '<div>' + R.map(function (o) { return choice('clock', o[0], 'settime', o[1], right(o[1].replace(' tomorrow', ''), set && it.at === o[1]), set && it.at === o[1] ? ' aria-current="true"' : ''); }).join('') + choice('clock', 'Pick a time', 'pick', id, set && !usual ? right(it.at, true) : '<span class="meta">' + ic('go', 16) + '</span>', set && !usual ? ' aria-current="true"' : '') + (set ? '<div style="height:1px;margin:var(--space-related) var(--space-gutter);background:var(--color-divider)"></div>' + choice('no', 'Remove the start time', 'droptime', id) : '') + '</div>', from);
  }
  /* The wheel opens on the time already set, else on the next quarter hour. */
  function dial(it) { var m = /^(\d+):(\d\d) (AM|PM)(?: (.+))?$/.exec(it.st === 'a' ? it.at : ''); when = m ? { d: !m[4] ? 0 : m[4] === 'tomorrow' ? 1 : Math.max(0, DAYS.indexOf(m[4])), h: +m[1] % 12, m: Math.floor(m[2] / 15), p: m[3] === 'PM' ? 1 : 0 } : { d: 0, h: 9, m: 3, p: 1 }; }
  function wheelSheet() {
    var col = function (k, label, L) { return '<div data-wheel="' + k + '" tabindex="0" role="spinbutton" aria-label="' + label + '" aria-valuenow="' + when[k] + '" aria-valuetext="' + L[when[k]] + '">' + L.map(function (x, i) { return '<span' + (i === when[k] ? ' data-on' : '') + '>' + x + '</span>'; }).join('') + '</div>'; };
    sheet('Pick a time', '<div class="pad"><div class="wheel">' + col('d', 'Day', DAYS) + col('h', 'Hour', ['12', '1', '2', '3', '4', '5', '6', '7', '8', '9', '10', '11']) + col('m', 'Minute', ['00', '15', '30', '45']) + col('p', 'AM or PM', ['AM', 'PM']) + '</div><div class="err2"></div><div class="buttons">' + btn('<span id="pickword"></span>', 'setpick', { cls: 'main', icon: 'face' }) + '</div></div>', null, 'later-back');
    $$('[data-wheel]').forEach(function (w) { w.scrollTop = when[w.getAttribute('data-wheel')] * 44; w.addEventListener('scroll', function () { turn(w, Math.round(w.scrollTop / 44)); }, { passive: true }); }); said();
  }
  function turn(w, i) { var k = w.getAttribute('data-wheel'), L = w.children; i = Math.max(0, Math.min(L.length - 1, i)); if (i === when[k]) return; L[when[k]].removeAttribute('data-on'); L[i].setAttribute('data-on', ''); when[k] = i; w.setAttribute('aria-valuenow', i); w.setAttribute('aria-valuetext', L[i].textContent); hap('selection'); $('.err2').innerHTML = ''; said(); }
  function clock() { return (when.h || 12) + ':' + ['00', '15', '30', '45'][when.m] + ' ' + ['AM', 'PM'][when.p]; }
  function atWords() { return clock() + (when.d === 0 ? '' : when.d === 1 ? ' tomorrow' : ' ' + DAYS[when.d]); }
  function said() { var e = $('#pickword'); if (e) e.textContent = (layer.getAttribute('data-kind') === 'task' ? 'Start' : 'Run') + ' at ' + atWords(); }

  function face(then) {
    openLayer('<div class="faceid" role="status" tabindex="-1" data-first>' + ic('face', 28) + '<span>Face ID</span></div>'); hap('light tap');
    setTimeout(function () { var f = $('.faceid'); if (!f) return; f.classList.add('ok'); f.innerHTML = ic('tick', 28) + '<span>Face ID</span>'; setTimeout(function () { closeLayer(true); then(); }, 420); }, 900);
  }
  function focusTitle() { var h = $('[data-screen="' + canvas.screen + '"] h1'); if (h) { h.tabIndex = -1; h.focus({ preventScroll: true }); } }

  /* ---- Doing things ---- */
  var PAGES = { needs: needs, need: needPage, idea: ideaPage, releases: releases, release: releasePage, lock: lock, goals: goals, goal: goal, task: task, search: search, ideas: ideas, backlog: backlog, item: itemPage };
  function render(cls) { PAGES[canvas.screen](cls); }
  /* Everything sent to a Mac goes through here: Face ID when it starts work, then sent, failed with its own retry, or already done elsewhere. */
  function send(key, act, needFace, apply, quiet) {
    var id = key.split(':')[1], it = { goal: W.G, task: W.T, item: W.B }[key.split(':')[0]][id], go = function () {
      if (is('failed') && !(fail[key] && fail[key].key === act)) { fail[key] = { key: act, redo: again }; hap('error'); render(); var b = $('[data-screen="' + canvas.screen + '"] [data-act="redo"]'); if (b) b.focus({ preventScroll: true }); return; }
      delete fail[key]; delete told[key]; apply();
      if (is('handled') && !held[key]) { held[key] = 1; told[key] = ELSE[act] + ' on ' + it.mac + ' at 9:38 PM.'; }
      hap(needFace ? 'success' : 'light tap'); if (!quiet) { render(); var f = $('[data-screen="' + canvas.screen + '"] .actions button'); if (f) f.focus({ preventScroll: true }); else focusTitle(); }
    }, again = function () { needFace ? face(go) : go(); };
    closeLayer(true); again();
  }
  function begin(g) { var n = Math.min(3, g.waves[0].ids.length), i; for (i = 0; i < n; i++) { var t = W.T[g.waves[0].ids[i]]; if (t.st === 'p' && !why(t).length) { t.st = 'w'; t.age = ''; t.line = 'Reading the task'; } } }
  function go2(g) { if (g.st === 'a' || g.st === 'r') delete g.at; if (is('limit')) g.st = 'h'; else { g.st = 'w'; begin(g); } }
  function wake(g, from) { tasks(g).forEach(function (t) { if (t.st === from) { t.st = is('limit') ? 'h' : 'w'; t.age = ''; t.line = 'Picking up where it stopped'; log(t, from === 's' ? 'Resumed it.' : 'Restarted it.'); } }); }
  /* What the goal says now: a stuck task first, then a review stop, then paused. A goal that hasn't been run stays that way, and starting one task never clears a pause or a review stop. */
  function settle(g) { if ('dra'.indexOf(g.st) >= 0) return; var k = tasks(g).filter(function (t) { return 'ngfc'.indexOf(t.st) >= 0; }).sort(function (a, b) { return 'ngfc'.indexOf(a.st) - 'ngfc'.indexOf(b.st); })[0]; g.key = k ? k.id : ''; g.st = k ? k.st : g.review1 ? 'v' : g.paused ? 'u' : is('limit') && !count(g).run.length ? 'h' : 'w'; }
  function work(t, line) { t.st = is('limit') ? 'h' : 'w'; t.age = ''; t.line = is('limit') ? '' : line; if (t.goal) settle(W.G[t.goal]); }
  var DO = {
    run: function (id) { var g = W.G[id]; send('goal:' + id, 'run', 1, function () { go2(g); }); },
    anyway: function (id) { var g = W.G[id]; send('goal:' + id, 'anyway', 1, function () { var H = tasks(g).filter(function (t) { return t.st === 'h'; }); H.forEach(function (t) { t.st = 'w'; t.age = ''; t.line = 'Picking up where it stopped'; }); g.st = 'w'; if (!H.length) begin(g); }); },
    pause: function (id) { var g = W.G[id]; send('goal:' + id, 'pause', 0, function () { g.paused = true; settle(g); }); },
    resume: function (id) { var g = W.G[id]; send('goal:' + id, 'resume', 1, function () { g.paused = false; wake(g, 's'); settle(g); if (g.st === 'w' && !count(g).run.length) { var n = tasks(g).filter(function (t) { return t.st === 'p' && !why(t).length; })[0]; if (n) work(n, 'Reading the task'); } }); },
    restart: function (id) { var g = W.G[id]; send('goal:' + id, 'restart', 1, function () { wake(g, 'c'); settle(g); }); },
    cont: function (id) { var g = W.G[id]; send('goal:' + id, 'cont', 0, function () { g.review1 = false; wake(g, 's'); settle(g); g.waves[g.stopAfter].ids.slice(0, 2).forEach(function (i) { W.T[i].st = 'w'; W.T[i].age = ''; W.T[i].line = 'Reading the task'; }); }); },
    stopall: function (id) { var g = W.G[id]; send('goal:' + id, 'stopall', 0, function () { count(g).live.forEach(function (t) { hist(t); t.st = 's'; t.line = ''; log(t, 'Stopped it.'); }); if ('rav'.indexOf(g.st) < 0) g.paused = true; settle(g); }); },
    tstart: function (id) { var t = W.T[id]; send('task:' + id, 'start', 1, function () { work(t, 'Reading the task'); }); },
    tanyway: function (id) { var t = W.T[id]; send('task:' + id, 'anyway', 1, function () { t.st = 'w'; t.age = ''; t.line = 'Picking up where it stopped'; if (t.goal) settle(W.G[t.goal]); }); },
    retry: function (id) { var t = W.T[id]; send('task:' + id, 'retry', 1, function () { work(t, 'Starting again from the task’s text'); log(t, 'Started it again.'); }); },
    trestart: function (id) { var t = W.T[id]; var was = t.st; send('task:' + id, was === 's' ? 'resume' : 'restart', 1, function () { work(t, 'Picking up where it stopped'); log(t, was === 's' ? 'Resumed it.' : 'Restarted it.'); }); },
    skip: function (id) { var t = W.T[id]; send('task:' + id, 'skip', 1, function () { t.st = 'k'; t.line = ''; if (t.goal) { var g = W.G[t.goal]; settle(g); if (g.st === 'w') tasks(g).filter(function (x) { return x.st === 'p' && !why(x).length; }).slice(0, 2).forEach(function (x) { x.st = 'w'; x.age = ''; x.line = 'Reading the task'; }); } }); },
    tstop: function (id) { var t = W.T[id]; send('task:' + id, 'stop', 0, function () { hist(t); t.st = 's'; t.line = ''; log(t, 'Stopped it.'); if (t.goal) settle(W.G[t.goal]); }); },
    promote: function (id) { var b = W.B[id]; send('item:' + id, 'promote', 1, function () {
      var n = '4710', g = b.goal && W.G[b.goal], live = !g || 'dra'.indexOf(g.st) < 0; while (W.T[n]) n = '' + (+n + 1);
      W.T[n] = { id: n, ref: 'T' + n, st: !live ? 'p' : is('limit') ? 'h' : 'q', title: b.title, goal: b.goal && g.st !== 'd' ? b.goal : '', wave: 0, wait: [], project: b.project, mac: b.mac, atts: [], detail: b.detail + (b.how ? '\n\n' + b.how : ''), hist: [['Just now', 'You', 'Started it from the backlog.']] };
      if (W.T[n].goal) { g.waves[g.waves.length - 1].ids.push(n); W.T[n].wave = g.waves.length - 1; }
      b.st = 'started'; b.task = n;
    }); },
    shut: function (id) {
      var b = W.B[id], list = canvas.screen === 'backlog', L = items().filter(shows).sort(function (x, y) { return x.project < y.project ? -1 : x.project > y.project ? 1 : 0; }), next = (L[L.indexOf(b) + 1] || L[L.indexOf(b) - 1] || {}).id;
      send('item:' + id, 'shut', 0, function () {
        b.st = 'shut'; shut.unshift(id); undos.push({ id: id, text: '“' + b.title + '” dropped', undo: function () { b.st = 'open'; shut.splice(shut.indexOf(id), 1); return id; } });
        if (list) { var r = $('[data-row="' + id + '"]'); if (r) r.classList.add('gone'); setTimeout(function () { backlog(); focusRow(next); }, 260); }
        else if (fromList.item === 'backlog') { pend = next; goBack(); } else render();
      }, true);
    },
    reopen: function (id) { var b = W.B[id]; send('item:' + id, 'reopen', 0, function () { b.st = 'open'; shut.splice(shut.indexOf(id), 1); undos = undos.filter(function (u) { return u.id !== id; }); render(); if (canvas.screen === 'backlog') focusRow(id); }, true); }
  };
  var pend;
  function focusRow(id) { var s = $('[data-screen="' + canvas.screen + '"]'), el = id && s.querySelector('[data-row="' + id + '"] .row'); if (!el) return focusTitle(); el.focus({ preventScroll: true }); var b = s.getBoundingClientRect(), z = b.width / s.offsetWidth, e = el.getBoundingClientRect(), d = s.querySelector('.tabrow'), low = canvas.size.heightClass === 'compact' ? b.bottom - 24 * z : (s.querySelector('.snack') || d).getBoundingClientRect().top - 12 * z, top = b.top + 120 * z; if (e.bottom > low) s.scrollTop += (e.bottom - low) / z; else if (e.top < top) s.scrollTop += (e.top - top) / z; }
  function setTime(words) {
    var kind = layer.getAttribute('data-kind'), id = layer.getAttribute('data-item'), it = kind === 'task' ? W.T[id] : W.G[id];
    send(kind + ':' + id, 'time', 1, function () { it.st = 'a'; it.at = words; });
  }
  /* Said once typing rests, so VoiceOver hears that something was found. The board gives no total, so none is said. */
  var saying;
  function say() { clearTimeout(saying); saying = setTimeout(function () { var h = $('#heard'); if (!h) return; var g = $$('#results section[data-uh] > h2').map(function (x) { return x.textContent.toLowerCase(); }), none = $('#results .quiet .title'); h.textContent = query.trim().length < 2 ? '' : none ? none.textContent : g.length ? 'Results in ' + (g.length > 1 ? g.slice(0, -1).join(', ') + ' and ' : '') + g[g.length - 1] : ''; }, 500); }
  function refresh2() { say(); var r = $('#results'); if (r) r.innerHTML = results(); var c = $('.searchbar button'); if (c) c.style.visibility = query ? '' : 'hidden'; canvas.refresh(); }
  function shutMore() { ['goals', 'tasks', 'backlog', 'ideas'].forEach(function (k) { openMore['s' + k] = 0; }); }
  function refocus() { var b = $('[data-screen="' + canvas.screen + '"] .banner .linkbtn'); if (b) b.focus({ preventScroll: true }); }
  var ACT = {
    close: function () { closeLayer(); if (is('away') && $('[data-screen="' + canvas.screen + '"] .offer')) { render(); refocus(); } },
    reach: function (b) { reachSheet(layer.hidden ? b : null); }, 'reach-no': function () { offered = true; render(); refocus(); }, retry: 0,
    openlink: function () { canvas.toast('Opens outside the app'); }, elsewhere: function (b, words) { closeLayer(); canvas.toast(words); },
    macs: function (b) { macSheet(b); }, mac: function (b, id) { if (canvas.screen === 'search') qmac = id; else mac = id; if (project && projects('goals').indexOf(project) < 0) project = ''; hap('selection'); closeLayer(true); render(); refind({ act: 'macs' }); },
    projects: function (b, kind) { projectSheet(kind, b); }, project: function (b, p) { project = p; hap('selection'); closeLayer(true); render(); $('[data-screen="' + canvas.screen + '"]').scrollTop = 0; refind({ act: 'projects' }); },
    showall: function () { if (canvas.screen === 'search') { qmac = 'All Macs'; render(); $('#q').focus({ preventScroll: true }); return; } project = ''; mac = 'All Macs'; render(); focusTitle(); },
    'new': function (b) { openLayer('<div class="scrim" data-act="close"></div><div class="newmenu"><ul role="menu" aria-label="New">' + [['task', 'Task'], ['goals', 'Goal'], ['ideas', 'Idea'], ['backlog', 'Backlog item']].map(function (n, i) { return '<li role="none"><button class="choice" role="menuitem" data-act="elsewhere" data-id="Opens the form for it"' + (i ? '' : ' data-first') + '>' + ic(n[0]) + '<span>' + n[1] + '</span></button></li>'; }).join('') + '</ul><button class="new" data-act="close" aria-label="Close">' + ic('plus', 28) + '</button></div>', b); hap('light tap'); },
    search: function () { fromList.search = canvas.screen; leaving = here(); query = ''; qmac = mac; shutMore(); canvas.navigate('search'); }, backlog: function () { leaving = here(); canvas.navigate('backlog'); },
    releases: function () { leaving = here(); canvas.navigate('releases'); }, relprojects: function (b) { sheet('Next release of', '<div role="radiogroup" aria-label="Project">' + relProjects().map(function (p) { return choice('releases', p, 'relproject', p, p === relProject ? TICK : '', radio(p === relProject)); }).join('') + '</div>', b); },
    relproject: function (b, p) { relProject = p; hap('selection'); closeLayer(true); render('swap'); refind({ act: 'relprojects' }); },
    'lock-open': function (b, id) { var to = LOCK[id].to; trail = []; canvas.navigate(to[0], { replace: true }); to.slice(1).forEach(function (x) { if (x[1]) cur[x[0]] = x[1]; canvas.navigate(x[0]); }); },
    clear: function () { query = ''; $('#q').value = ''; refresh2(); $('#q').focus(); }, recent: function (b, q) { query = q; $('#q').value = q; refresh2(); focusFirst(); },
    more: function (b, k) { var was = b.parentNode.querySelectorAll('.row').length, sc = canvas.screen; openMore[k] = b.hasAttribute('aria-expanded') ? !openMore[k] : sc === 'search' ? (openMore[k] || 0) + 1 : true; if (sc === 'search') refresh2(); else render(); if (b.hasAttribute('aria-expanded')) refind({ act: 'more', id: k }); else { var S = { fin: '.group:last-of-type', sgoals: '[data-uh="search.goals"]', stasks: '[data-uh="search.tasks"]', sbacklog: '[data-uh="search.backlog"]', sideas: '[data-uh="search.ideas"]' }[k], n = S && $$('[data-screen="' + sc + '"] ' + S + ' .row')[was]; if (n) n.focus({ preventScroll: true }); else { var p = $('[data-screen="task"] ' + (k.indexOf('hist') ? '[data-uh="task.detail"] .prose' : '[data-uh="task.history"] li:nth-child(4)')); if (p) { p.tabIndex = -1; p.focus({ preventScroll: true }); } } } },
    sect: function (b, k) { sect[cur.goal] = k; hap('selection'); goal(); $('[data-act="sect"][data-id="' + k + '"]').focus({ preventScroll: true }); },
    wave: function (b, i) { var g = W.G[cur.goal]; openW[g.id + ':' + i] = !waveOpen(g, +i); goal(); refind({ act: 'wave', id: i }); },
    waves: function (b) { waveSheet(W.G[cur.goal], b); },
    gowave: function (b, i) { var g = W.G[cur.goal]; closeLayer(true); openW[g.id + ':' + i] = true; if (g.waves[i].ids.every(function (x) { return W.T[x].st === 'd'; })) openMore['done' + g.id] = true; goal(); var s = $('[data-screen="goal"]'), w = $('[data-wave="' + i + '"]'), z = s.getBoundingClientRect().width / s.offsetWidth, bar = canvas.size.heightClass === 'compact' ? 0 : s.querySelector('.bar').offsetHeight; s.scrollTop += (w.getBoundingClientRect().top - s.getBoundingClientRect().top) / z - bar; w.querySelector('.wavehead').focus({ preventScroll: true }); },
    answer: function () { var t = W.T[cur.task], k = Object.keys(ITEMS).filter(function (x) { return t && ITEMS[x].ref === t.ref; })[0]; if (k) open('need', k); else canvas.toast('Opens it in Needs me'); }, key: function (b, id) { open('task', W.G[id].key); }, opentask: function (b, id) { open('task', id); },
    askstop: function (b, id) { var g = W.G[id], c = count(g); sheet('Stop all work?', '<div class="pad"><p class="prose">' + (c.live.length === 1 ? 'One agent stops partway' : c.live.length + ' agents stop partway') + (part(g) ? (g.st === 'a' ? '. The goal still starts at ' + g.at + '.' : '. You can resume each task from its page.') : g.st === 'v' ? '. Continue picks them up again.' : ' and the goal pauses. Resume picks them up again.') + '</p><div class="buttons">' + btn('Stop all work', 'stopall', { id: id, cls: 'danger' }) + '</div></div>', b); },
    asktstop: function (b, id) { sheet('Stop this task?', '<div class="pad"><p class="prose">Its agent stops partway. Resume picks it up from there.</p><div class="buttons">' + btn('Stop task', 'tstop', { id: id, cls: 'danger' }) + '</div></div>', b); },
    later: function (b, id) { laterSheet('goal', id, b); }, tlater: function (b, id) { laterSheet('task', id, b); }, 'later-back': function () { laterSheet(layer.getAttribute('data-kind'), layer.getAttribute('data-item')); },
    pick: function () { var id = layer.getAttribute('data-item'); dial(layer.getAttribute('data-kind') === 'task' ? W.T[id] : W.G[id]); wheelSheet(); }, settime: function (b, w) { setTime(w); },
    setpick: function () { if (when.d === 0 && (when.p === 0 || when.h % 12 < 9 || (when.h === 9 && when.m < 3))) { $('.err2').innerHTML = notice('failed', 'stop', 'That time has passed. Pick a later one.'); hap('error'); return; } setTime(atWords()); },
    droptime: function () { var kind = layer.getAttribute('data-kind'), id = layer.getAttribute('data-item'), it = kind === 'task' ? W.T[id] : W.G[id]; send(kind + ':' + id, 'drop', 0, function () { it.st = kind === 'task' ? 'p' : 'r'; delete it.at; }); },
    redo: function (b, key) { var f = fail[key], p = key.split(':'); if (f.redo) f.redo(); else DO[{ pause: 'pause', stop: 'tstop', promote: 'promote' }[f.key]](p[1]); },
    undo: function () { var id = undos.pop().undo(); hap('light tap'); backlog(); focusRow(id); }, dismiss: function () { undos = []; backlog(); focusTitle(); }
  };
  ACT.back = goBack;
  ACT.retry = function () { canvas.toast('Still can’t reach it'); };
  function focusFirst() { var r = $('#results .row'); if (r) r.focus({ preventScroll: true }); }
  /* Back walks the way you came, also between two tasks or two goals. */
  var trail = [], leaving, UP = { goal: 'goals', task: 'goals', search: 'goals', backlog: 'ideas', item: 'backlog', need: 'needs', idea: 'ideas', releases: 'goals', release: 'releases' };
  function here() { return { s: canvas.screen, id: cur[canvas.screen], q: query, qm: qmac, m: Object.assign({}, openMore), from: fromList.search, y: $('[data-screen="' + canvas.screen + '"]').scrollTop }; }
  function open(sc, id) {
    fromList[sc] = canvas.screen; leaving = here();
    if (canvas.screen !== sc) { cur[sc] = id; canvas.navigate(sc); return; }
    trail.push(leaving); cur[sc] = id; render('push'); $('[data-screen="' + sc + '"]').scrollTop = 0; focusTitle();
  }
  function goBack() {
    var e = trail.pop(), was = here(); if (!e) return canvas.navigate(UP[canvas.screen], { replace: true });
    if (e.id) cur[e.s] = e.id; if (e.s === 'search') { query = e.q || ''; qmac = e.qm || mac; fromList.search = e.from; if (e.m) openMore = e.m; } came = was; came.y = e.y;
    if (e.s !== canvas.screen) return canvas.back();
    render('pop'); $('[data-screen="' + e.s + '"]').scrollTop = e.y; landed(); 
  }
  var came;
  function landed() { var c = came; came = null; var b = c && shown('[data-screen="' + canvas.screen + '"] ' + (c.s === 'search' || c.s === 'releases' || c.s === 'backlog' ? '[data-act="' + c.s + '"]' : '[data-' + c.s + '="' + c.id + '"]')); if (canvas.screen === 'backlog' && pend) focusRow(pend); else if (b) b.focus({ preventScroll: true }); else focusTitle(); pend = null; }

  canvas.root.addEventListener('click', function (e) {
    var t = e.target.closest('[data-act],[data-pick],[data-goal],[data-task],[data-item],[data-need],[data-idea],[data-release],[data-tab]'); if (!t || swiped) { swiped = false; return; }
    if (t === layer) return;
    if (t.getAttribute('aria-disabled') === 'true') { hap('error'); return; }
    if (t.hasAttribute('data-tab')) { var to = t.getAttribute('data-tab'); if (to === canvas.screen) $('[data-screen="' + to + '"]').scrollTo({ top: 0, behavior: 'smooth' }); else { hap('selection'); undos = []; trail = []; canvas.navigate(to, { replace: true }); } return; }
    if (t.hasAttribute('data-pick')) { var q = t.getAttribute('data-id'); pick[q] = pick[q] === +t.getAttribute('data-pick') ? null : +t.getAttribute('data-pick'); hap('selection'); render(); $('[data-screen="' + canvas.screen + '"] [data-pick="' + t.getAttribute('data-pick') + '"]').focus({ preventScroll: true }); return; }
    var to2 = ['need', 'idea', 'release'].filter(function (k) { return t.hasAttribute('data-' + k); })[0]; if (to2) return open(to2, t.getAttribute('data-' + to2));
    if (t.hasAttribute('data-goal')) return open('goal', t.getAttribute('data-goal'));
    if (t.hasAttribute('data-task')) return open('task', t.getAttribute('data-task'));
    if (t.hasAttribute('data-item')) return open('item', t.getAttribute('data-item'));
    var a = t.getAttribute('data-act'), id = t.getAttribute('data-id'), top = DO[a] && !(a === 'retry' && !id); if (top) DO[a](id); else if (ACT[a]) ACT[a](t, id);
  });
  canvas.root.addEventListener('input', function (e) { if (e.target.id === 'q') { query = e.target.value; shutMore(); refresh2(); } });
  function keys(on) { var s = $('[data-screen="search"]'); if (on) s.setAttribute('data-kb', ''); else s.removeAttribute('data-kb'); canvas.refresh(); }
  canvas.root.addEventListener('focusin', function (e) { if (e.target.id === 'q') keys(true); });
  canvas.root.addEventListener('focusout', function (e) { if (e.target.id === 'q') setTimeout(function () { if (canvas.root.activeElement !== $('#q')) keys(false); }, 180); });
  /* Dragging the results puts the keyboard away. */
  ['wheel', 'touchmove'].forEach(function (n) { canvas.root.addEventListener(n, function (e) { if (canvas.root.activeElement === $('#q') && e.target.closest('#results')) $('#q').blur(); }, { passive: true }); });
  canvas.root.addEventListener('keydown', function (e) {
    if (e.target.id === 'q' && e.key === 'Enter') { e.preventDefault(); if (query.trim()) focusFirst(); return; }
    if (e.key === 'Escape' && !layer.hidden && !$('.faceid')) { e.stopPropagation(); ACT.close(); return; }
    if (e.key === 'Tab' && !layer.hidden) { var f = [].slice.call(layer.querySelectorAll('button,[data-wheel]')), i = f.indexOf(canvas.root.activeElement); if (f.length && ((e.shiftKey && i <= 0) || (!e.shiftKey && i === f.length - 1))) { e.preventDefault(); f[e.shiftKey ? f.length - 1 : 0].focus(); } }
    var step = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 }[e.key], w = e.target.closest && e.target.closest('[data-wheel]'), g = e.target.closest && e.target.closest('[role="radiogroup"],[role="tablist"],[role="menu"]');
    if (w && step) { e.preventDefault(); var k = w.getAttribute('data-wheel'); if (e.key === 'ArrowLeft' || e.key === 'ArrowRight') return; w.scrollTop = (when[k] + step) * 44; turn(w, when[k] + step); return; }
    if (g && step) { var rs = [].slice.call(g.querySelectorAll('button')), n = rs[(rs.indexOf(e.target) + step + rs.length) % rs.length]; e.preventDefault(); if (g.getAttribute('role') === 'tablist') n.click(); else n.focus(); }
  });
  /* Swipe a backlog row toward the left to drop it; its page has the same button. */
  var drag = null, swiped = false;
  canvas.root.addEventListener('pointerdown', function (e) { var r = e.target.closest('.rowwrap .row'); if (r && !unreachable(W.B[r.parentNode.getAttribute('data-row')])) drag = { r: r, w: r.parentNode, x: e.clientX, y: e.clientY, was: r.parentNode.classList.contains('open') ? -96 : 0 }; });
  canvas.root.addEventListener('pointermove', function (e) { if (!drag) return; var dx = (e.clientX - drag.x) / (canvas.size.zoom || 1); if (!drag.on && Math.abs(dx) < 8) return; if (!drag.on && Math.abs(e.clientY - drag.y) > Math.abs(e.clientX - drag.x)) { drag = null; return; } drag.on = true; drag.w.classList.add('open'); drag.r.style.transition = 'none'; drag.dx = Math.max(-120, Math.min(0, drag.was + dx)); drag.r.style.transform = 'translateX(' + drag.dx + 'px)'; });
  function drop() { if (!drag) return; var d = drag; drag = null; if (!d.on) return; swiped = true; setTimeout(function () { swiped = false; }, 50); d.r.style.transition = ''; var on = d.dx < -48; d.r.style.transform = on ? 'translateX(-96px)' : ''; if (on) hap('light tap'); d.w.classList.toggle('open', on); d.w.querySelector('.under').tabIndex = on ? 0 : -1; }
  canvas.root.addEventListener('pointerup', drop); canvas.root.addEventListener('pointercancel', drop);

  $$('[data-screen]').forEach(function (s) { s.addEventListener('scroll', function () { s.classList.toggle('scrolled', s.scrollTop > 40); if (canvas.screen === 'goal') waveBar(); }, { passive: true }); });
  var depth = 0;
  canvas.onNavigate(function (n) {
    if (!layer.hidden) closeLayer(true);
    var moved = n.from && n.from !== n.screen; if (moved && n.from === 'backlog' && n.screen !== 'item') undos = [];
    canvas.setStatusBar(n.screen === 'lock' ? 'light' : 'auto');
    render(!moved ? '' : n.depth > depth ? 'push' : n.depth < depth ? 'pop' : '');
    var up = moved && n.depth > depth, back = moved && n.depth < depth; depth = n.depth;
    if (up) { trail.push(leaving && leaving.s === n.from ? leaving : { s: n.from, id: cur[n.from], q: query, qm: qmac, y: 0 }); $('[data-screen="' + n.screen + '"]').scrollTop = 0; }
    if (back && came) $('[data-screen="' + n.screen + '"]').scrollTop = came.y;
    leaving = null;
    if (moved) setTimeout(function () { if (!layer.hidden) return; if (up && n.screen === 'search') { $('#q').focus({ preventScroll: true }); keys(true); } else if (back) landed(); else focusTitle(); }, 60);
  });
  var last;
  canvas.onResize(function () { var q = $('#q'); if (q) q.placeholder = hint(); });
  canvas.onState(function (s) { if (last === s) return; last = s; reset(); trail = []; closeLayer(true); $$('[data-screen]').forEach(function (x) { x.scrollTop = 0; }); render(); });
};

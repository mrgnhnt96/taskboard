  /* ---- This round. Everything here replaces a part of the new-work design with the same name. ---- */
  var ALL = [
    ['roon-bridge', 'Mac Studio'], ['taskboard', 'Mac Studio'], ['studio-site', 'Mac Studio'], ['mac-release', 'Mac mini'],
    ['midna', 'Mac Studio'], ['beedle', 'Mac Studio'], ['field-notes', 'Mac Studio'], ['light-timer', 'Mac mini'], ['print-shop', 'Mac mini', 'bare'],
    ['recipes', 'Mac Studio'], ['roon-remote', 'Mac Studio'], ['taskboard-site', 'Mac Studio'], ['weather-wall', 'Mac mini'], ['studio-site-photo-archive-importer', 'Mac Studio']
  ];
  var FEW = 8, picking = null, filter = null, used = [];
  var FIND = '<button class="find" data-act="search" aria-label="Search" data-uh="frame.search">' + ic('search', 26) + '</button>';
  var GOALS = [
    ['Goodnight fade', 0, 'working', '3 working', 7, 2, 3], ['One header on every page', 2, 'working', '1 working', 9, 6, 1], ['Filter a goal’s tasks', 1, 'working', '2 working', 11, 4, 2],
    ['Jira both ways', 1, 'idle', 'Ready', 6, 0, 0], ['Show what each speaker plays', 0, 'idle', 'Ready', 4, 0, 0], ['Sign builds without a password', 3, 'idle', 'Ready', 5, 0, 0]
  ];
  var made = [], kept = [];
  var resetWork = reset;
  reset = function () {
    PROJECTS = is('one-mac') ? ALL.slice(0, 3) : ALL; picking = null; made = []; kept = [];
    resetWork();
    filter = is('all') ? null : 1; used = is('one-mac') ? [1, 0] : [0, 1, 4];
    if (is('drafted')) { draft.task.words = 'Show the album year next to the album name'; draft.task.project = 0; }
    if (is('long')) { draft.task.words = 'Show the album year next to the album name' + LONG; draft.task.detail = MORE.task; ['goal', 'task', 'idea', 'backlog'].forEach(function (k) { draft[k].project = 13; }); filter = 13; used = [13, 0, 1]; }
    if (is('mac-down')) filter = 3;
    Object.keys(draft).forEach(function (k) { if (!has(k)) draft[k].project = here(); });
  };
  /* The project on screen, or else the one used last whose Mac answers. */
  function here() { return filter != null ? filter : used.filter(function (i) { return !down(PROJECTS[i][1]); })[0] || used[0]; }
  function bare(i) { return PROJECTS[i][2] === 'bare'; }
  function leaveTo() { picking = null; if (depth > 0) canvas.back(); else canvas.navigate('goals', { replace: true }); }

  function tabs(on) {
    var n = is('one-mac') ? 4 : 7, s = snackLine();
    return '<div class="dock tabdock">' + s + '<div class="tabrow"><nav class="tabs" aria-label="Tabs" data-section="Tabs" data-uh="frame.tabs">' + [['needs', 'Needs me'], ['goals', 'Goals'], ['ideas', 'Ideas']].map(function (t) {
      return '<button class="tab" data-tab="' + t[0] + '"' + (on === t[0] ? ' aria-current="page"' : '') + (t[0] === 'needs' && n ? ' aria-label="Needs me, ' + n + ' items"' : '') + '>' + ic(t[0]) + '<span>' + t[1] + '</span>' + (t[0] === 'needs' && n ? '<b aria-hidden="true">' + n + '</b>' : '') + '</button>';
    }).join('') + '</nav>' + FIND + '<button class="new" data-act="new" aria-label="New" aria-haspopup="menu" data-uh="frame.new">' + ic('plus', 28) + '</button></div></div>';
  }
  function madeRow(m, i) {
    var S = { making: ['working', 'Planning'], ready: ['needs', 'Plan ready'], bad: ['failed', 'Plan failed'], running: ['working', 'Running'], held: ['idle', 'Held'], sched: ['idle', 'Waiting'] }[m.plan.stage], p = project(m.project);
    return S && (filter == null || filter === m.project) ? row({ act: 'openplan', id: i, tone: S[0], icon: 'goals', title: esc(m.plan.words), state: S[1], meta: [filter == null ? p.project : '', many() ? p.mac : ''].filter(Boolean).join(' · ') }) : '';
  }
  function goalsPage(cls) {
    if (picking && picking.filter) return chooser(cls);
    var own = function (g) { var p = project(g[1]); return g[1] < PROJECTS.length && shown(p.mac) && (filter == null || filter === g[1]); };
    var line = function (g) { var p = project(g[1]); return row({ act: 'elsewhere', id: g[0], tone: g[2], icon: g[7] || 'goals', title: esc(g[0]), state: g[3], meta: [filter == null ? p.project : '', many() ? p.mac : ''].filter(Boolean).join(' · '), more: g[4] ? "<span class=\"progress\">" + thread(g[4], g[5], g[6], "inline", g[5] + " of " + g[4]) + "<span class=\"meta\" aria-hidden=\"true\">" + g[5] + " of " + g[4] + "</span></span>" : '' }); };
    var N = made.map(madeRow).filter(Boolean), L = GOALS.filter(own), of = function (t) { return L.filter(function (g) { return (g[2] === 'working') === t; }).map(line); };
    var name = filter == null ? 'All projects' : PROJECTS[filter][0];
    var h = '<div class="page" data-tone="plain"><header class="bar main"><h1 class="headline">Goals</h1>' + macButton() + '</header>' + banner() +
      '<div class="filters" data-section="Filter and Releases" data-uh="goals.filter"><button class="barbtn pill" data-act="filter" aria-haspopup="dialog" aria-label="Project: ' + name + '"><span>' + name + '</span>' + ic('down', 16) + '</button><button class="barbtn rel" data-tone="idle" data-act="elsewhere">' + ic('releases', 20) + '<span>Releases</span>' + ic('go', 16) + '</button></div>';
    h += L.length + N.length ? group('New', 'goals.new', N) + group('Running', 'goals.running', of(true)) + group('Ready to start', 'goals.ready', of(false)) : '<div class="quiet"><p class="title">No goals in ' + name + '</p></div>';
    put('goals', h + '<div class="grow"></div>' + tabs('goals') + '</div>', cls);
  }

  /* ---- Where it goes: one line at the top of the page ---- */
  function projLine(kind) {
    var i = draft[kind].project, p = project(i), bad = blocked(kind, i), why = bad || (kind === 'task' && bare(i) ? 'No checkout on ' + p.mac + ', so it can only be saved' : '');
    return '<button class="projline" data-act="project"' + (bad ? ' data-tone="failed"' : '') + ' aria-label="Project: ' + p.project + (why ? '. ' + why : many() ? ' on ' + p.mac : '') + '" data-member="project" data-uh="' + KINDS[kind][2] + '.project">' + ic('folder') + '<span class="names"><span class="strong">' + p.project + '</span>' + (why || many() ? '<span class="meta">' + (why || p.mac) + '</span>' : '') + '</span>' + ic('down', 16) + '</button>';
  }
  /* Why a project can't take this, if it can't. */
  function blocked(kind, i) { var m = PROJECTS[i][1]; return !cut() && down(m) ? 'Can’t reach ' + m : kind === 'goal' && bare(i) ? 'No checkout on ' + m : ''; }
  function isOff(kind) { var i = draft[kind].project; return down(PROJECTS[i][1]) || !!blocked(kind, i); }
  function sendButtons(kind) {
    var d = draft[kind], off = isOff(kind), saves = kind === 'task' && bare(d.project), face = (kind === 'task' && !saves) || (kind === 'goal' && d.run);
    if (listening === kind) return btn('Done', 'mic', { cls: 'main', icon: 'tick' });
    if (kind === 'goal' && !d.words.trim()) return btn('Speak your goal', 'mic', { cls: 'main', icon: 'mic' });
    return btn('', 'mic', { cls: 'round', icon: 'mic', aria: 'Dictate' }) + (kind === 'task' && !saves ? btn('Save', 'save', { off: off }) : '') + (saves ? btn('Save', 'save', { cls: 'main', off: off }) : btn(sendLabel(kind, d), 'submit', { cls: 'main', off: off, icon: face ? 'face' : '' }));
  }
  function barButton(kind) {
    var d = draft[kind], saves = kind === 'task' && bare(d.project);
    return listening === kind ? btn('Done', 'mic', { cls: 'main small', icon: 'tick' }) : kind === 'goal' && !d.words.trim() ? btn('Speak', 'mic', { cls: 'main small', icon: 'mic' }) : btn(saves ? 'Save' : sendLabel(kind, d), saves ? 'save' : 'submit', { cls: 'main small', off: isOff(kind) });
  }
  var composer = function (kind, cls) {
    if (picking) return chooser(cls);
    var d = draft[kind], sc = KINDS[kind][2], p = project(d.project), here = listening === kind;
    var h = '<div class="page composer" data-tone="plain"><header class="bar" data-section="Kind and project" data-uh="' + sc + '.head"><button class="barbtn" data-act="cancel" style="justify-self:start">Cancel</button><h1><button class="kindbtn" data-act="kinds" aria-haspopup="dialog" aria-label="New ' + KINDS[kind][0].toLowerCase() + ', change kind"><span>' + KINDS[kind][0] + '</span>' + ic('down', 16) + '</button></h1>' + projLine(kind) + '<span class="barsend">' + barButton(kind) + '</span></header>';
    h += '<div class="write" data-section="Words" data-uh="' + sc + '.words"><div class="fields' + (kind === 'goal' ? '' : ' two') + '">';
    h += kind === 'goal' ? area(kind, 'words', 'What should be true when it’s done?', 'big', 3) : area(kind, 'words', 'Title', 'big one', 1) + area(kind, 'detail', 'Details', 'small', 2);
    h += '</div><div class="err"></div>' + (here ? '<div class="thread voice" role="img" aria-label="Listening">' + bars() + '</div>' : kind === 'goal' ? '<div class="rule"></div>' : '') + '</div>';
    var o = kind === 'backlog' ? '<div class="pills" role="radiogroup" aria-label="Kind">' + ['Bug', 'Gap', 'Follow-up', 'Clean-up'].map(function (k) { return '<button class="pillopt" role="radio" aria-checked="' + (d.kind === k) + '" data-act="bkind" data-id="' + k + '">' + ic('tick', 16) + '<span>' + k + '</span></button>'; }).join('') + '</div>' : kind === 'goal' ? toggle('face', 'Run it as soon as it’s planned', 'runafter', d.run) : kind === 'idea' ? toggle('search', 'Research it first', 'digfirst', d.dig) : '';
    if (o) h += '<div class="opts" data-section="Options" data-uh="' + sc + '.options">' + o + '</div>';
    var F = { goal: ['Not sent.', 'Send again'], task: ['Not started.', 'Start again'], idea: ['Not saved.', 'Save again'], backlog: ['Not added.', 'Add again'] }[kind];
    var N = cut() ? lostNotice(p.mac, '') : failed(kind, p.mac, F[0], F[1], 'submit');
    h += '<div class="dock"><div class="actions" data-section="Actions" data-uh="' + sc + '.actions">' + N + '<div class="buttons">' + sendButtons(kind) + '</div></div>' + KB + '</div></div>';
    put(sc, h, cls);
  }

  function area(kind, key, label, cls, rows) {
    var d = draft[kind], id = kind + '-' + key, on = listening === kind && heard && heard.key === key;
    return '<div class="wfield' + (kind === 'goal' ? ' solo' : '') + (on ? ' hears' : '') + '"><div class="labelrow"><label class="fieldlabel" for="' + id + '">' + label + '</label><span class="hearing">' + ic('mic', 16) + 'Listening</span></div><textarea class="words ' + cls + '" id="' + id + '" rows="' + rows + '" data-field="' + key + '" autocapitalize="sentences" data-member="' + key + '">' + esc(d[key]) + '</textarea>' + (key === 'words' ? '<div class="err" id="' + id + '-err"></div>' : '') + '</div>';
  }
  /* What's missing is said in the field it's missing from. */
  function inlineErr(t, act, label) {
    var all = $$('[data-screen="' + canvas.screen + '"] .err'), e = all[act && all.length > 1 ? 1 : 0]; if (!e) return;
    e.innerHTML = notice('failed', 'stop', t, act, label); hap('error');
    var w = !act && e.closest('.wfield'), f = w && w.querySelector('textarea'); if (f) { f.setAttribute('aria-invalid', 'true'); f.setAttribute('aria-describedby', e.id); }
  }
  /* The line being written stays above the buttons and the keyboard. */
  function follow(t) {
    var s = $('[data-screen="' + canvas.screen + '"]'), dock = s.querySelector('.dock'), bar = s.querySelector('.bar'), g = getComputedStyle(t), m = document.createElement('div');
    ['fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing'].forEach(function (k) { m.style[k] = g[k]; });
    m.style.cssText += ';position:absolute;visibility:hidden;white-space:pre-wrap;overflow-wrap:anywhere;width:' + t.clientWidth + 'px'; m.textContent = t.value.slice(0, t.selectionEnd) + '\u200b'; t.parentNode.appendChild(m); var h = m.offsetHeight; m.remove();
    var b = s.getBoundingClientRect(), z = b.width / s.offsetWidth, low = b.top + (t.getBoundingClientRect().top - b.top) + h * z, top = low - parseFloat(g.lineHeight) * z;
    var floor = Math.min(b.bottom, dock.getBoundingClientRect().top) - 12 * z, roof = bar.getBoundingClientRect().bottom + 12 * z;
    if (low > floor) s.scrollTop += (low - floor) / z; else if (top < roof) s.scrollTop -= (roof - top) / z;
  }
  canvas.root.addEventListener('input', function (e) { var t = e.target; if (t.matches && t.matches('.composer [data-field]')) { t.removeAttribute('aria-invalid'); setTimeout(function () { follow(t); }, 0); } });
  canvas.root.addEventListener('keyup', function (e) { if (/^(Arrow|Home|End|Page)/.test(e.key) && e.target.matches && e.target.matches('.composer [data-field]')) follow(e.target); });
  /* A press anywhere in a field writes in that field, also when the keyboard moves the page under the finger. */
  var pressed = null;
  canvas.root.addEventListener('pointerdown', function (e) { var w = e.target.closest && e.target.closest('.composer .wfield, .composer .attbox'), T = w && (w.matches('.wfield') ? w : w.parentNode).querySelectorAll('textarea'); pressed = w && T[T.length - 1].id; }, true);
  canvas.root.addEventListener('click', function (e) {
    if (!e.target.closest || !e.target.closest('.composer .write') || e.target.closest('button') || !pressed) return;
    var t = $('#' + pressed); pressed = null; e.stopImmediatePropagation(); if (t && canvas.root.activeElement !== t) { t.focus({ preventScroll: true }); t.setSelectionRange(t.value.length, t.value.length); follow(t); }
  });

  /* ---- Choosing a project, in the page's own place ---- */
  function finds() { return openProjects().length > FEW; }
  function hit(name, q) { var i = name.indexOf(q); return !q ? name : name.slice(0, i) + '<mark>' + name.slice(i, i + q.length) + '</mark>' + name.slice(i + q.length); }
  function projRow(kind, i, q) {
    var p = project(i), why = kind ? blocked(kind, i) : '', on = kind ? draft[kind].project === i : filter === i;
    if (q && !why && !picking.top) picking.top = 'x' + i;
    return choice('folder', '<span class="strong">' + hit(p.project, q) + '</span>' + (why || many() ? '<br><span class="meta">' + (why || p.mac) + '</span>' : ''), 'toproject', i, on ? '<span class="tick">' + ic('tick') + '</span>' : '', ' role="radio" aria-checked="' + on + '"' + (picking.top === 'x' + i ? ' data-top' : '') + (why ? ' aria-disabled="true"' : ''));
  }
  function projList() {
    picking.top = null; var kind = picking.kind, all = kind ? '' : choice('folder', '<span class="strong">All projects</span>', 'toproject', '', filter == null ? '<span class="tick">' + ic('tick') + '</span>' : '', ' role="radio" aria-checked="' + (filter == null) + '"'), q = picking.q.trim().toLowerCase().replace(/\s+/g, '-'), L = openProjects().sort(function (a, b) { return PROJECTS[a][0] < PROJECTS[b][0] ? -1 : 1; });
    var part = function (name, uh, I) { return I.length ? '<section class="group" data-section="' + name + '" data-uh="project.' + uh + '"><h2>' + name + '</h2><div>' + I.map(function (i) { return projRow(kind, i, ''); }).join('') + '</div></section>' : ''; };
    if (is('loading')) return '<div aria-busy="true" aria-label="Loading projects">' + skeleton(4) + '</div>';
    if (q) {
      var M = L.filter(function (i) { return PROJECTS[i][0].indexOf(q) >= 0; }).sort(function (a, b) { return (PROJECTS[a][0].indexOf(q) > 0) - (PROJECTS[b][0].indexOf(q) > 0); });
      return M.length ? '<div class="hits" data-section="Matches" data-uh="project.matches">' + M.map(function (i) { return projRow(kind, i, q); }).join('') + '</div>' : '<div class="quiet"><p class="title">No project matches “' + esc(picking.q.trim()) + '”</p></div>';
    }
    if (!finds()) return '<div class="hits" data-section="Projects" data-uh="project.all">' + all + L.map(function (i) { return projRow(kind, i, ''); }).join('') + '</div>';
    var R = used.filter(function (i) { return L.indexOf(i) >= 0; }).slice(0, 3);
    return (all ? '<div class="hits">' + all + '</div>' : '') + part('Recent', 'recent', R) + part('Other projects', 'other', L.filter(function (i) { return R.indexOf(i) < 0; }));
  }
  function chooser(cls) {
    var name = picking.filter ? 'Goals' : 'the ' + KINDS[picking.kind][0].toLowerCase();
    var h = '<div class="page composer choosing" data-tone="plain"><header class="bar" data-section="Find a project" data-uh="project.head"><button class="barbtn back" data-act="unpick" aria-label="Back to ' + name + '">' + ic('back') + '</button><h1 class="mid">Project</h1>' + (finds() ? '<span class="gap" style="width:44px"></span>' : '<span style="width:44px"></span>') +
      (finds() ? '<div class="searchbar">' + ic('search') + '<input id="findproject" type="search" data-find placeholder="Find a project" aria-label="Find a project" autocomplete="off" autocapitalize="none" spellcheck="false" enterkeyhint="done" value="' + esc(picking.q) + '">' + clearBtn() + '</div>' : '') + '</header>';
    h += '<div id="projects" role="radiogroup" aria-label="Project">' + projList() + '</div><p class="hush" role="status" id="projcount"></p><div class="grow"></div>' + endpad() + '<div class="dock">' + KB + '</div></div>';
    put(picking.filter ? 'goals' : KINDS[picking.kind][2], h, cls);
  }
  function clearBtn() { return '<button data-act="clearfind" aria-label="Clear"' + (picking.q ? '' : ' style="visibility:hidden"') + '>' + ic('no', 20) + '</button>'; }
  function refindProjects() {
    var s = $('[data-screen="' + canvas.screen + '"]'); s.querySelector('#projects').innerHTML = projList(); s.querySelector('[data-act="clearfind"]').style.visibility = picking.q ? '' : 'hidden'; s.scrollTop = 0;
    var n = s.querySelectorAll('#projects [role="radio"]').length; s.querySelector('#projcount').textContent = picking.q.trim() ? n + (n === 1 ? ' project' : ' projects') : ''; canvas.refresh();
  }
  /* Back to the words, at the cursor, with the keyboard up if it was. */
  function unpick() {
    if (picking.filter) { picking = null; goalsPage('swap'); $('[data-screen="goals"]').scrollTop = 0; return focusAct('filter'); }
    var k = picking.kind, up = picking.up, at = caret[k]; picking = null; composer(k, 'swap'); $('[data-screen="' + canvas.screen + '"]').scrollTop = 0;
    if (!up) return focusAct('project');
    var t = fieldOf(k, at && at.key || 'words'); t.focus({ preventScroll: true }); if (at) t.setSelectionRange(at.s, at.e); reveal(t);
  }
  function openChooser(o) {
    var sc = $('[data-screen="' + canvas.screen + '"]'); o.q = ''; o.up = sc.hasAttribute('data-kb'); picking = o; hap('light tap'); chooser('swap'); sc.scrollTop = 0;
    var f = o.up && $('#findproject') || sc.querySelector('[aria-checked="true"]') || sc.querySelector('[data-act="unpick"]'); f.focus({ preventScroll: true });
  }
  ACT.project = function () { if (listening) hush(); openChooser({ kind: kindOf(canvas.screen) }); };
  ACT.filter = function () { openChooser({ filter: true }); };
  ACT.unpick = function () { unpick(); };
  ACT.clearfind = function () { picking.q = ''; $('#findproject').value = ''; refindProjects(); $('#findproject').focus(); };
  ACT.toproject = function (b, i) { hap('selection'); if (picking.filter) { filter = i === '' ? null : +i; return unpick(); } draft[picking.kind].project = +i; delete fail[picking.kind]; unpick(); };
  ACT.search = ACT.elsewhere;
  /* Drafts stay in their own project, as many as there are. New opens an empty page for the project on screen, or that project's draft. */
  function stash() { Object.keys(draft).forEach(function (k) { if (!has(k)) return; var d = draft[k]; kept.unshift({ kind: k, words: d.words, detail: d.detail, project: d.project, bug: d.kind, att: d.att, as: d.as, plan: d.plan }); d.words = ''; d.att = []; if (k === 'goal') d.as = 'auto'; if (k === 'task') d.plan = false; if (d.detail) d.detail = ''; caret[k] = null; }); }
  function keptAt(k, i) { return kept.filter(function (d) { return d.kind === k && d.project === i; })[0]; }
  function unstash(o) { kept.splice(kept.indexOf(o), 1); var d = draft[o.kind]; d.words = o.words; d.project = o.project; d.att = o.att || []; if (o.as) d.as = o.as; if (o.kind === 'task') d.plan = !!o.plan; if (o.kind !== 'goal') d.detail = o.detail || ''; if (o.bug) d.kind = o.bug; }
  var newMenu = ACT['new'];
  ACT['new'] = function (b) {
    stash(); newMenu(b); var at = here(), first = {};
    ['goal', 'task', 'idea', 'backlog'].forEach(function (k) { first[k] = keptAt(k, at); if (first[k]) layer.querySelector('[data-act="start"][data-id="' + k + '"]').insertAdjacentHTML('beforeend', '<span class="meta">Draft</span>'); });
    var rest = kept.map(function (d, i) { return d === first[d.kind] ? '' : '<li role="none"><button class="choice" role="menuitem" data-act="resume" data-id="' + i + '">' + ic(KINDS[d.kind][1]) + '<span>' + KINDS[d.kind][0] + ' draft<br><span class="meta">' + PROJECTS[d.project][0] + '</span></span></button></li>'; }).join('');
    if (rest) layer.querySelector('.newmenu ul').insertAdjacentHTML('beforeend', '<li role="separator" class="sep"></li>' + rest);
  };
  function openForm(k) { kindOpen(k); if (k !== 'goal' || has(k)) setTimeout(function () { focusWords(k); }, 280); }
  ACT.start = function (b, k) { var o = keptAt(k, here()); if (o) unstash(o); else draft[k].project = here(); openForm(k); };
  ACT.resume = function (b, i) { var o = kept[i]; unstash(o); openForm(o.kind); };
  var keepClear = clear;
  clear = function (k) { var i = draft[k].project; keepClear(k); used = [i].concat(used.filter(function (u) { return u !== i; })); };
  var sendOld = submit;
  submit = function (kind, how) {
    var d = draft[kind], p = project(d.project), i = d.project, words = d.words.trim(), was = snack;
    if (kind === 'goal') { snack = null; var gone = setInterval(function () {
      if (!d.words) { clearInterval(gone); made.unshift({ plan: plan, project: i }); if (filter != null && filter !== i) snack = { on: 'goals', text: short(words) + ' is being planned in ' + p.project, label: 'Open', act: function () { canvas.navigate('plan'); } }; }
      else if (fail.goal === 'shown' || stopped) clearInterval(gone);
    }, 40); }
    sendOld(kind, how); if (kind !== 'task') return;
    var wait = setInterval(function () { if (snack && snack !== was) { clearInterval(wait); snack.text = short(words) + (how === 'save' ? ' saved in ' : ' started in ') + p.project; if (canvas.screen === 'goals') goalsPage(); } else if ((!d.words && !snack) || stopped) clearInterval(wait); }, 40);
  };
  var stageOld = setStage;
  setStage = function (pl, st) { stageOld(pl, st); if (canvas.screen === 'goals') goalsPage(); };
  ACT.openplan = function (b, i) { plan = made[i].plan; canvas.navigate('plan'); };
  var bringOld = bring;
  bring = function (k, words, detail, proj, then) { var o = keptAt(k, proj); if (o && !has(k)) unstash(o); bringOld(k, words, detail, proj, function (add) { if (!has(k) || !add) draft[k].project = proj; then(add); }); };
  render = function (cls) { var s = canvas.screen, k = kindOf(s); if (picking && (picking.filter ? s !== 'goals' : k !== picking.kind)) picking = null; if (k) composer(k, cls); else if (s === 'goals') goalsPage(cls); else planPage(cls); };
  canvas.root.addEventListener('input', function (e) { if (!e.target.matches || !e.target.matches('[data-find]')) return; e.stopImmediatePropagation(); picking.q = e.target.value; refindProjects(); });
  canvas.root.addEventListener('keydown', function (e) {
    if (!picking || !layer.hidden) return;
    var inField = e.target.matches && e.target.matches('[data-find]');
    if (e.key === 'Escape') { e.stopPropagation(); unpick(); }
    else if (e.key === 'Enter' && inField) { var r = $('#projects [data-top]'), no = $('#projects [aria-disabled="true"]'); e.preventDefault(); if (r) r.click(); else if (picking.q.trim()) { hap('error'); if (no) $('#projcount').textContent = no.querySelector('.strong').textContent + ': ' + no.querySelector('.meta').textContent; } }
    else if (e.key === 'ArrowDown' && inField) { var f = $('#projects [role="radio"]'); if (f) { e.preventDefault(); f.focus(); } }
  });


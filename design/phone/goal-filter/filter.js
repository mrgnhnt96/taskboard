
  /* ---- This round: filter a goal's tasks and find one by name. A goal of 12 tasks or fewer stays as approved. ---- */
  var flt, finding, ftext, fromY, stay, timers, shut;
  var GRP = { needs: ['Needs me', 'question', 'ngv', 'needs', 'Nothing needs you'], stuck: ['Failed or stopped', 'stop', 'fcs', 'failed', 'Nothing failed or stopped'], working: ['Working', 'work', 'wb', 'working', 'Nothing is working'], waiting: ['Waiting', 'hour', 'pqhaur', 'idle', 'Nothing is waiting'], done: ['Done', 'tick', 'dk', 'done', 'Nothing is done yet'] }, ORDER = ['needs', 'stuck', 'working', 'waiting', 'done'];
  /* Runs on every change of state, the first time before the lines above. */
  function fresh() {
    (timers || []).forEach(clearTimeout); timers = []; flt = {}; stay = {}; shut = {}; finding = is('finding', 'nomatch'); ftext = is('finding') ? 'lock' : is('nomatch') ? 'watch' : ''; fromY = 0;
    cur.goal = is('three') ? 'three' : is('hundred', 'working', 'finished', 'live', 'fetching', 'offline') ? 'site' : is('long') ? 'roon' : 'phone';
    if (is('working', 'live')) flt.site = 'working';
    if (is('finished', 'fetching')) flt.site = 'done';
    if (is('emptied')) { flt.phone = 'needs'; ['4641', '4642'].forEach(function (i) { W.T[i].st = 'd'; }); W.G.phone.st = 'w'; W.G.phone.key = ''; }
    if (is('early')) {
      tasks(W.G.phone).forEach(function (t, i) { t.st = i < 6 ? 'd' : i < 10 ? 'w' : i === 10 ? 'f' : t.id === '4641' ? 'n' : 'p'; if (t.id === '4621' || t.id === '4642') t.line = ''; });
      [['4507', '26m', 'Pairing works. Checking what happens when the Mac sleeps.'], ['4508', '19m', 'Refusing requests with an old signature.'], ['4509', '8m', 'The first push arrived.'], ['4510', '2m', 'Reading the task']].forEach(function (x) { W.T[x[0]].age = x[1]; W.T[x[0]].line = x[2]; });
      Object.assign(W.T['4511'], { age: '6m', line: 'Two checks failed three times.', why: 'phones_settings: 2 failed, 41 passed' });
    }
    if (is('live')) livePlay();
  }

  function grp(t) { return ORDER.filter(function (k) { return GRP[k][2].indexOf(t.st) >= 0; })[0]; }
  /* Where a task is shown: a row that has just changed keeps its place for a moment. */
  function at(t) { return stay[t.id] || grp(t); }
  function tally(g) { var n = {}; tasks(g).forEach(function (t) { var k = grp(t); n[k] = (n[k] || 0) + 1; }); return n; }
  function big(g) { return tasks(g).length > 12 && !is('empty', 'loading'); }
  function only(g) { return big(g) ? flt[g.id] || '' : ''; }
  function rows(L) { return L.map(function (t) { return taskRow(t); }).join(''); }
  function fold(key, icon, words) { return '<li><button class="disc fold" data-act="more" data-id="' + key + '" aria-expanded="' + !!openMore[key] + '" data-tone="' + (icon === 'tick' ? 'done' : 'plain') + '" data-member="fold" data-uh="goal.tasks.fold">' + ic(icon) + '<span>' + words + '</span><span></span><span class="go">' + ic('go', 16) + '</span></button></li>'; }
  /* A wave's tasks, what needs a look first. Finished ones and a long queue fold, unless the wave is nothing else. */
  function ranked(g, i, L) {
    var by = {}, h = '', key = g.id + ':' + i; ORDER.forEach(function (k) { by[k] = L.filter(function (t) { return at(t) === k; }); });
    if (by.done.length === L.length || by.waiting.length === L.length) return rows(L);
    h = rows(by.needs.concat(by.stuck, by.working));
    if (by.waiting.length > 5) { h += rows(by.waiting.slice(0, 4)) + fold('wait' + key, 'hour', (by.waiting.length - 4) + ' more waiting') + (openMore['wait' + key] ? rows(by.waiting.slice(4)) : ''); } else h += rows(by.waiting);
    return h + (by.done.length > 2 ? fold('fin' + key, 'tick', by.done.length + ' done') + (openMore['fin' + key] ? rows(by.done) : '') : rows(by.done));
  }
  var wave0 = wave; wave = function (g, i) {
    if (!big(g)) return wave0(g, i);
    var L = g.waves[i].ids.map(function (x) { return W.T[x]; }), one = '<ul data-section="Tasks" data-uh="goal.tasks.list">' + ranked(g, i, L) + '</ul>';
    if (g.waves.length === 1) return one;
    return waveOpen(g, i) ? wave0(g, i).replace(/<ul>[\s\S]*<\/ul>/, function () { return '<ul>' + ranked(g, i, L) + '</ul>'; }) : wave0(g, i);
  };
  function pill(g, bar) {
    var f = only(g), x = GRP[f], n = f && (tally(g)[f] || 0);
    return '<button class="barbtn ' + (bar ? 'barfilter' : 'pill' + (f ? ' chosen' : '')) + '" data-act="filter"' + (bar ? ' data-id="bar"' : '') + (f ? ' data-tone="' + x[3] + '"' : '') + ' aria-haspopup="dialog" aria-label="Show: ' + (f ? x[0] + ', ' + n + ' of ' + tasks(g).length + ' tasks' : 'All tasks') + '" data-member="filter" data-uh="goal.tasks.' + (bar ? 'bar-filter' : 'filter') + '">' + '<span>' + (f ? x[0] + ' <span class="num">' + n + '</span>' : 'All tasks') + '</span>' + ic('down', 16) + '</button>';
  }
  function many2(g) { return Object.keys(tally(g)).length > 1 || only(g); }
  function findRow(g) {
    return '<div class="findrow" data-section="Find and filter" data-uh="goal.tasks.tools"><button class="searchbar" data-act="find" data-member="find" data-uh="goal.tasks.find">' + ic('search') + '<span>Find a task</span></button>' + (many2(g) ? pill(g) : '') + (rowJumps(g) ? '<button class="barbtn wavebtn" data-act="waves" data-id="bar" aria-haspopup="dialog" data-uh="goal.tasks.wave-jump"><span></span>' + ic('down', 16) + '</button>' : '') + '</div>';
  }
  function showAll(g) { return '<button class="linkbtn all" data-act="show" data-id="" data-uh="goal.tasks.all">Show all ' + tasks(g).length + ' tasks</button>'; }
  /* The waves with a match, and whether the list is long enough for their headings to fold. */
  function matched(g, f) { return g.waves.map(function (w, i) { return { i: i, L: w.ids.map(function (x) { return W.T[x]; }).filter(function (t) { return at(t) === f; }) }; }).filter(function (m) { return m.L.length; }); }
  function foldable(M) { return M.length > 1 && M.reduce(function (n, m) { return n + m.L.length; }, 0) > 12; }
  var goalTasks0 = goalTasks; goalTasks = function (g) {
    if (!big(g)) return goalTasks0(g);
    var f = only(g), h = '';
    if (!f) return findRow(g) + goalTasks0(g).replace(/<div class="wavepick"[\s\S]*?<\/div>/, '');
    if (is('fetching')) return findRow(g) + '<div class="wave" aria-busy="true" aria-label="Loading">' + skeleton(6) + '</div>';
    var M = matched(g, f), folds = foldable(M);
    M.forEach(function (m) {
      var i = m.i, name = 'Wave ' + (i + 1) + ' · ' + g.waves[i].name, open = !(folds && shut[i]);
      h += g.waves.length === 1 ? '<ul data-section="Tasks" data-uh="goal.tasks.list">' + rows(m.L) + '</ul>' : '<section class="wave" data-wave="' + i + '" data-section="Wave ' + (i + 1) + '" data-uh="goal.tasks.wave-' + (i + 1) + '"><h2>' + (folds ? '<button class="wavehead" data-act="wave" data-id="' + i + '" aria-expanded="' + open + '"><b>' + name + '</b><span class="meta">' + plural(m.L.length, 'task') + '</span><span class="go">' + ic('go', 16) + '</span></button>' : '<span class="wavehead plain"><b>' + name + '</b></span>') + '</h2>' + (open ? '<ul>' + rows(m.L) + '</ul>' : '') + '</section>';
    });
    return findRow(g) + (h ? h + showAll(g) : '<div class="quiet" data-section="Nothing here" data-uh="goal.tasks.none"><p class="title">' + GRP[f][4] + '</p><div>' + showAll(g) + '</div></div>');
  };
  var jumps0 = jumps; jumps = function (g) { var f = only(g); return jumps0(g) && (!f || !is('fetching') && foldable(matched(g, f))); };
  /* Sideways a wave heading scrolls off after a few rows, so the row names the wave for a short list too. */
  function rowJumps(g) { var f = only(g); return jumps0(g) && (!f || !is('fetching') && matched(g, f).length > 1); }
  seen = function (g) { var low = lid() + 12, on = $$('[data-screen="goal"] [data-wave]'), n = -1; on.forEach(function (w) { if (box(w).top <= low) n = +w.getAttribute('data-wave'); }); return n >= 0 ? n : only(g) && on[0] ? +on[0].getAttribute('data-wave') : waveNow(g); };
  /* At large text the row scrolls away, so the top bar carries the filter instead. */
  var head0 = head; head = function (sc, title, right, jump) { var g = sc === 'goal' && W.G[cur.goal]; return head0(sc, title, right, (jump || '') + (g && big(g) && many2(g) && (sect[g.id] || 'tasks') === 'tasks' ? pill(g, true) : '')); };
  /* A to-do's words are its title, so its row doesn't say them twice. */
  var taskLine0 = taskLine; taskLine = function (t) { return t.todo ? '' : taskLine0(t); };
  function stuck(row) { return !!row && getComputedStyle(row).position === 'sticky'; }
  /* Where the list starts on screen: under the top bar, or under the row that stays with it. */
  function lid() { var s = $('[data-screen="goal"]'), p = s.querySelector('.findrow'), low = Math.max(0, box(s.querySelector('.bar')).bottom); return stuck(p) ? Math.max(low, box(p).bottom) : low; }
  waveBar = function () {
    var s = $('[data-screen="goal"]'), p = s.querySelector('.findrow, .wavepick'), low; if (!p) { s.classList.remove('past'); s.style.removeProperty('--stuck'); return; }
    var g = W.G[cur.goal]; low = box(s.querySelector('.bar')).bottom; s.style.setProperty('--stuck', (stuck(p) ? p.offsetHeight : 0) + 'px');
    s.classList.toggle('past', stuck(p) ? box(p).top < low + 1 : box(p).bottom < low + 8);
    if (g.waves.length > 4) { var words = 'Wave ' + (seen(g) + 1) + ' of ' + g.waves.length; s.querySelectorAll('[data-act="waves"] > span').forEach(function (x) { if (x.textContent !== words) x.textContent = words; }); }
  };
  canvas.onResize(function () { if (canvas.screen === 'goal' && !finding) waveBar(); });
  shown = function (sel) { return $$(sel).filter(function (e) { return e.getClientRects().length && getComputedStyle(e).visibility !== 'hidden'; })[0]; };

  function filterSheet(g, from) {
    var n = tally(g), f = only(g), row = function (k) { var x = GRP[k] || ['All tasks', 'backlog', '', 'plain'], on = k === f; return '<div data-tone="' + x[3] + '">' + choice(x[1], '<span class="strong">' + x[0] + '</span>', 'show', k, right(k ? n[k] || 0 : tasks(g).length, on), radio(on)) + '</div>'; };
    sheet('Show tasks', '<div class="tallies" role="radiogroup" aria-label="Show tasks">' + [''].concat(ORDER.filter(function (k) { return n[k] || k === f; })).map(row).join('') + '</div>', from);
  }
  /* The list starts again under the top bar when it had been scrolled. */
  function listTop() { var s = $('[data-screen="goal"]'), up = box(s.querySelector('.grow')).top - (canvas.size.heightClass === 'compact' ? 0 : Math.max(0, box(s.querySelector('.bar')).bottom)); if (up < 0) s.scrollTop += up; waveBar(); }

  /* ---- Find a task in this goal: the field moves to the top and takes the page. ---- */
  /* Titles and typed words are cut up the same way: no capitals or apostrophes, split at spaces and marks, so "wi-fi", "wifi" and "app's" all match. */
  function plain(x) { return x.toLowerCase().replace(/[’']/g, ''); }
  function parts(x) { return plain(x).split(/[^a-z0-9]+/).filter(Boolean); }
  /* 0: every word starts a word of the title. 1: a word of three letters or more is inside one. -1: no match. */
  function rank(t, words) {
    var T = parts(t.title + ' ' + t.ref).concat(plain(t.title).split(/\s+/).map(function (x) { return x.replace(/[^a-z0-9]/g, ''); })), worst = 0;
    return words.every(function (w) { if (T.some(function (x) { return x.indexOf(w) === 0; })) return true; worst = 1; return w.length > 2 && T.some(function (x) { return x.indexOf(w) > 0; }); }) ? worst : -1;
  }
  function hits(g) {
    var words = parts(ftext), odd = ftext.trim() && !words.length;
    return tasks(g).map(function (t, i) { return [t, i, odd ? -1 : rank(t, words)]; }).filter(function (x) { return x[2] >= 0; })
      .sort(function (a, b) { return a[2] - b[2] || ORDER.indexOf(grp(a[0])) - ORDER.indexOf(grp(b[0])) || a[1] - b[1]; }).map(function (x) { return x[0]; });
  }
  function foundList(g) {
    var L = hits(g), all = tasks(g).length, q = ftext.trim();
    if (!L.length) return '<div class="quiet" data-section="No match" data-uh="goal.find.none"><p class="title">No task matches “' + esc(q) + '”</p><div>' + btn('Search everything', 'widen', { cls: 'small' }) + '</div></div>';
    return '<section class="group" data-section="Matches" data-uh="goal.find.list"><h2>' + (q ? L.length + ' of ' : '') + plural(all, 'task') + '</h2><ul>' + L.map(function (t) {
      var w = g.waves.length > 1 ? '<span class="meta">Wave ' + (t.wave + 1) + ' · ' + g.waves[t.wave].name + '</span>' : '';
      return taskRow(t).replace(/<span class="meta">#.*?<\/span>/, '').replace('</span><span class="go">', w + '</span><span class="go">');
    }).join('') + '</ul></section>';
  }
  function findPage(cls) {
    var g = W.G[cur.goal], s = $('[data-screen="goal"]'), end;
    put('goal', '<div class="page" data-tone="plain"><header class="bar findbar" data-section="Find field" data-uh="goal.find.bar"><h1 class="hush">Find a task in ' + g.name + '</h1><div class="searchbar">' + ic('search') + '<input id="gf" type="search" enterkeyhint="search" autocomplete="off" autocapitalize="none" spellcheck="false" aria-label="Find a task in ' + g.name + '" placeholder="Find a task" value="' + esc(ftext) + '"><button data-act="fclear" aria-label="Clear"' + (ftext ? '' : ' style="visibility:hidden"') + '>' + ic('no', 20) + '</button></div><button class="barbtn" data-act="fcancel" data-uh="goal.find.cancel">Cancel</button></header><div class="grow" id="found" style="padding-bottom:var(--space-group)">' + foundList(g) + '</div>' + KB + '</div>', cls);
    end = s.querySelector('.finddock'); if (end) end.remove(); s.classList.remove('past');
    if (is('finding', 'nomatch') && fromY === 0) { fromY = 1; s.setAttribute('data-kb', ''); }
  }
  var goal0 = goal; goal = function (cls) { if (finding && !is('loading', 'empty')) return findPage(cls); $('[data-screen="goal"]').removeAttribute('data-kb'); goal0(cls);
    var g = W.G[cur.goal], f = only(g), n = tally(g).needs, k = $('[data-screen="goal"] .kind [role="status"]');
    if (k && f && f !== 'needs' && n > 1) k.innerHTML = '<button class="more" data-act="show" data-id="needs" aria-label="' + n + ' tasks need you. Show them" data-member="more" data-uh="goal.head.needs">Needs you · ' + n + ic('go', 16) + '</button>'; }; PAGES.goal = goal;
  function type(v) { ftext = v; $('#found').innerHTML = foundList(W.G[cur.goal]); $('.findbar [data-act="fclear"]').style.visibility = v ? '' : 'hidden'; $('[data-screen="goal"]').scrollTop = 0; canvas.refresh(); clearTimeout(saying); saying = setTimeout(function () { var h = $('#found :is(h2, .title)'); if (h) tell(h.textContent); }, 500); }
  function goalKeys(on) { var s = $('[data-screen="goal"]'); if (on) s.setAttribute('data-kb', ''); else s.removeAttribute('data-kb'); canvas.refresh(); }
  function gf() { return canvas.screen === 'goal' ? $('#gf') : null; }
  canvas.root.addEventListener('input', function (e) { if (e.target.id === 'gf') type(e.target.value); });
  canvas.root.addEventListener('focusin', function (e) { if (e.target.id === 'gf') goalKeys(true); else if (gf() && e.target.closest('#found')) goalKeys(false); });
  canvas.root.addEventListener('focusout', function (e) { if (e.target.id === 'gf') setTimeout(function () { if (gf() && canvas.root.activeElement !== gf()) goalKeys(false); }, 180); });
  ['wheel', 'touchmove'].forEach(function (n) { canvas.root.addEventListener(n, function (e) { if (gf() && e.target.closest('#found')) { gf().blur(); goalKeys(false); } }, { passive: true }); });
  canvas.root.addEventListener('keydown', function (e) {
    if (!gf() || !layer.hidden) return;
    if (e.key === 'Escape') { e.stopPropagation(); ACT.fcancel(); }
    if (e.key === 'Enter' && e.target.id === 'gf') { e.preventDefault(); var r = $('#found .row'); if (r) r.focus({ preventScroll: true }); }
  });

  ACT.filter = function (b) { filterSheet(W.G[cur.goal], b); };
  ACT.show = function (b, k) { flt[cur.goal] = k; stay = {}; shut = {}; hap('selection'); closeLayer(true); goal(); listTop(); refind({ act: 'filter' }); tell(k ? GRP[k][0] + ', ' + (tally(W.G[cur.goal])[k] || 0) : 'All tasks'); };
  ACT.find = function () { var s = $('[data-screen="goal"]'); fromY = s.scrollTop || 1; finding = true; ftext = ''; goal(); s.scrollTop = 0; $('#gf').focus({ preventScroll: true }); };
  ACT.fcancel = function () { var s = $('[data-screen="goal"]'); finding = false; ftext = ''; goal(); s.scrollTop = fromY > 1 ? fromY : 0; refind({ act: 'find' }); };
  ACT.fclear = function () { $('#gf').value = ''; type(''); $('#gf').focus({ preventScroll: true }); };
  ACT.widen = function () { fromList.search = 'goal'; leaving = here(); query = ftext; qmac = mac; shutMore(); canvas.navigate('search'); };
  var wave1 = ACT.wave; ACT.wave = function (b, i) { if (!only(W.G[cur.goal])) return wave1(b, i); shut[i] = !shut[i]; goal(); refind({ act: 'wave', id: i }); };
  ACT.gowave = function (b, i) {
    var g = W.G[cur.goal], s = $('[data-screen="goal"]'), w, row; closeLayer(true);
    if (only(g)) shut[i] = false; else { openW[g.id + ':' + i] = true; if (g.waves[i].ids.every(function (x) { return 'dk'.indexOf(W.T[x].st) >= 0; })) openMore['done' + g.id] = true; }
    goal(); w = $('[data-wave="' + i + '"]'); row = s.querySelector('.findrow');
    s.scrollTop += box(w).top - (stuck(row) ? row.offsetHeight + parseFloat(getComputedStyle(row).top) : canvas.size.heightClass === 'compact' ? 0 : s.querySelector('.bar').offsetHeight); w.querySelector('.wavehead').focus({ preventScroll: true });
  };
  /* Under a filter the list of waves holds only the ones with a match, and counts the matches. */
  var waveSheet0 = waveSheet; waveSheet = function (g, from) {
    var f = only(g), now = seen(g); if (!f) return waveSheet0(g, from);
    sheet('Go to a wave', '<div data-tone="' + GRP[f][3] + '">' + matched(g, f).map(function (m) { return choice(GRP[f][1], '<span class="strong">' + (m.i + 1) + ' · ' + g.waves[m.i].name + '</span>', 'gowave', m.i, right(plural(m.L.length, 'task'), m.i === now), m.i === now ? ' aria-current="true"' : ''); }).join('') + '</div>', from);
  };

  /* The filter and the field stay while the goal's page is open, also under a task opened from it. A goal always opens on all its tasks. */
  var here0 = here; here = function () { var h = here0(); if (h.s === 'goal') { h.f = flt[h.id]; h.fs = shut; h.fd = finding; h.ft = ftext; } return h; };
  var OFF = { need: 1, goal: 1, task: 1, goals: 1, search: 1 };
  var open0 = open; open = function (sc, id) { if (!OFF[sc]) return canvas.toast('Opens as in the approved designs'); var h = here(); if (sc === 'goal') { flt[id] = ''; shut = {}; finding = false; } open0(sc, id); if (h.s === 'goal') { var last = trail[trail.length - 1]; if (last && last.s === 'goal') Object.assign(last, h); else if (leaving) Object.assign(leaving, h); } };
  ACT.back = function () { var e = trail[trail.length - 1]; if (e && e.s === 'goal' && 'fd' in e) { flt[e.id] = e.f; shut = e.fs; finding = e.fd; ftext = e.ft; } goBack(); };
  ACT.releases = ACT.backlog = function () { canvas.toast('Opens as in the approved designs'); };
  var nav0 = canvas.navigate; canvas.navigate = function (id, o) { if (!$('[data-screen="' + id + '"]')) return canvas.toast('Opens as in the approved designs'); return nav0.call(canvas, id, o); };

  /* ---- A task changes while its list is on screen ---- */
  var ear = document.createElement('p'); ear.className = 'hush'; ear.setAttribute('role', 'status'); layer.parentNode.appendChild(ear);
  function tell(words) { ear.textContent = words; }
  function later(ms, f) { timers.push(setTimeout(f, ms)); }
  var held2 = false; canvas.root.addEventListener('pointerdown', function () { held2 = true; }); ['pointerup', 'pointercancel'].forEach(function (n) { canvas.root.addEventListener(n, function () { held2 = false; }); });
  function rowOf(id) { return $('[data-screen="goal"] [data-task="' + id + '"]'); }
  /* Draws the page again and leaves focus where it was. */
  function repaint() {
    if (canvas.screen !== 'goal') return; if (finding) { var y = $('[data-screen="goal"]').scrollTop; $('#found').innerHTML = foundList(W.G[cur.goal]); $('[data-screen="goal"]').scrollTop = y; return; }
    var a = canvas.root.activeElement, inside = a && a.closest('[data-screen="goal"]'), key = inside && ['data-task', 'data-act'].filter(function (k) { return a.hasAttribute(k); })[0], sel = key && '[' + key + '="' + a.getAttribute(key) + '"]' + (key === 'data-act' && a.hasAttribute('data-id') ? '[data-id="' + a.getAttribute('data-id') + '"]' : '');
    goal(); var b = sel && shown('[data-screen="goal"] ' + sel); if (b) b.focus({ preventScroll: true });
  }
  /* The count changes at once. The row says its new state, keeps its place for two seconds, then closes up; one that starts to match opens in its place. */
  function change(id, f) {
    var t = W.T[id], g = W.G[t.goal], was = at(t), on = only(g); f(t); if (grp(t) === was) return repaint();
    if (!on || was === on) { stay[id] = was; later(2000, function () { leave(id); }); }
    repaint(); if (on && was !== on && grp(t) === on) { var r = rowOf(id); if (r) r.parentNode.classList.add('entering'); }
    if (on && canvas.screen === 'goal') tell(t.title + ': ' + word(t) + '. ' + GRP[on][0] + ', ' + (tally(g)[on] || 0));
  }
  function leave(id) {
    if (!stay[id]) return; if (held2) return later(300, function () { leave(id); });
    var r = canvas.screen === 'goal' && !finding && rowOf(id), li = r && r.parentNode; if (!li) { delete stay[id]; return repaint(); }
    var s = $('[data-screen="goal"]'), above = box(li).bottom < lid(), tall = li.offsetHeight;
    if (r === canvas.root.activeElement) { var next = li.nextElementSibling || li.previousElementSibling, b = next && next.querySelector('button'); if (b) b.focus({ preventScroll: true }); else refind({ act: 'filter' }); }
    var end = function () { delete stay[id]; var y = s.scrollTop; repaint(); if (above) s.scrollTop = y - tall; };
    if (above) return end(); li.classList.add('leaving'); later(320, end);
  }
  function livePlay() {
    later(2500, function () { change('3356', function (t) { t.st = 'd'; t.line = ''; t.result = 'Nine photos cropped and in place.'; }); });
    later(5500, function () { change('3363', function (t) { t.st = 'b'; t.age = ''; t.line = 'Opening the folder'; }); });
    later(8500, function () { change('3357', function (t) { t.st = 'n'; t.age = ''; t.line = 'The two originals are gone. Leave them out?'; }); });
  }


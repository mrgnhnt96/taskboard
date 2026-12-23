  /* ---- Round 3: pictures and files go with the words, and Claude plans a prompt into a task or a goal ---- */
  P.prompt = 'M4 5h16v14H4zM8 10l2.500 2.500L8 15M13 15h3.500'; P.clip = 'M19.500 11.500l-7.600 7.600a4.700 4.700 0 0 1-6.700-6.700l8-8a3.200 3.200 0 0 1 4.500 4.500l-7.900 7.900a1.600 1.600 0 0 1-2.300-2.300l7.200-7.200'; P.camera = 'M4 7h4l1.500-2.500h5L16 7h4v12H4zM12 9.500a3.300 3.300 0 1 0 0 6.600 3.300 3.300 0 0 0 0-6.600z'; P.photos = 'M4 5h16v14H4zM4 16l4.500-4.500 4 4 3-3L20 17M15.500 8.800v.1'; P.file = 'M6 3h8l4 4v14H6zM14 3v4h4M9 12h6M9 16h6'; P.paste = 'M8 5H5v16h14V5h-3M9 3h6v4H9z';
  KINDS.goal = ['Prompt', 'prompt', 'newgoal'];
  var FILES = [['Speaker plan.pdf', 'PDF', '2.1 MB'], ['volume-log.txt', 'Text', '48 KB'], ['Rooms and groups.xlsx', 'Spreadsheet', '310 KB'], ['Walkthrough.mov', 'Video', '212 MB', 'big']];
  var LONGFILE = ['Every room and every speaker group in the house, with volumes, measured in December.pdf', 'PDF', '2.1 MB'];
  var YEAR = { title: 'Show the album year', does: 'Adds the year after the album name on the Now Playing page and in the queue. Roon already sends the year with each album.', done: 'Both places show the year. An album with no year shows only its name.', est: 'About 40 minutes', step: 'Reading the Now Playing page' };
  var NIGHT = { title: 'Fade the music out at goodnight', does: 'Listens for the goodnight scene, then lowers every playing room over ten minutes and pauses it. A room someone turns up is left alone.', done: 'Saying goodnight fades every playing room to silence in ten minutes. A room someone turned up keeps playing.', est: 'About 3 hours', step: 'Reading the volume code' };
  var DONE = '\n\nDone when: ';
  function taskOf(pl) { return pl.edited || (pl.words.indexOf('goodnight') >= 0 ? NIGHT : YEAR); }
  var attNo = 0, attBack = null, attNote = null, sendTimer = 0, stopped = false, busy = false, gone = [];

  function img(n) { return { id: ++attNo, pic: n, name: n % 2 ? 'Photo' : 'Screenshot' }; }
  function doc(f) { return { id: ++attNo, name: f[0], kind: f[1], size: f[2] }; }
  function c(v) { return ' style="fill:var(--color-' + v + ')"'; }
  /* Stand-ins for the person's own pictures. */
  function pic(a) {
    if (a.src) return '<img src="' + a.src + '" alt="">';
    var n = a.pic, t = ['working', 'needs', 'done', 'release', 'goal'][n % 5], u = ['done', 'working', 'release', 'needs', 'working'][n % 5], h = n * 7 % 14;
    return '<svg viewBox="0 0 64 64" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><rect width="64" height="64"' + c(n % 2 ? u + '-container' : 'surface') + '/>' + (n % 2
      ? '<circle cx="' + (18 + h * 2) + '" cy="18" r="7"' + c('needs') + '/><path d="M0 ' + (46 - h) + 'L20 ' + (30 + h) + 'L42 50L64 ' + (34 + h) + 'V64H0z"' + c(t) + '/>'
      : '<rect x="10" y="10" width="28" height="6" rx="2"' + c('on-surface') + '/><rect x="10" y="22" width="44" height="' + (10 + h) + '" rx="3"' + c(t + '-container') + '/><rect x="10" y="' + (38 + h) + '" width="' + (20 + h) + '" height="4" rx="2"' + c('outline') + '/><rect x="10" y="' + (46 + h) + '" width="38" height="4" rx="2"' + c('divider') + '/>') + '</svg>';
  }
  function tally(L) {
    var p = L.filter(isPic).length, f = L.length - p;
    return [p ? p + (p === 1 ? ' picture' : ' pictures') : '', f ? f + (f === 1 ? ' file' : ' files') : ''].filter(Boolean).join(' and ');
  }
  function isPic(a) { return a.pic != null || !!a.src; }
  function attName(a) { return isPic(a) ? a.name + ' ' + a.id : a.name; }
  function tile(a, fixed) {
    return '<li class="att' + (isPic(a) ? ' pic' : '') + '"><button class="see" data-act="seeatt" data-id="' + a.id + '" aria-label="' + esc(attName(a)) + '" data-member="attachment">' + (isPic(a) ? pic(a) : ic('file') + '<span><span class="strong">' + esc(a.name) + '</span><span class="meta">' + a.kind + ' · ' + a.size + '</span></span>') + '</button>' + (fixed ? '' : '<button class="off" data-act="dropatt" data-id="' + a.id + '" aria-label="Remove ' + esc(attName(a)) + '">' + ic('no', 20) + '</button>') + '</li>';
  }
  function strip(L, uh, fixed) { return '<ul class="atts" aria-label="Attached" data-section="Attached" data-uh="' + uh + '.attached">' + L.map(function (a) { return tile(a, fixed); }).join('') + '</ul>'; }

  /* ---- Drafts carry what's attached ---- */
  function has(k) { var d = draft[k]; return !!(d.words.trim() || (d.detail || '').trim() || (d.att && d.att.length)); }
  var resetTwo = reset;
  reset = function () {
    clearTimeout(sendTimer); attNo = 0; attNote = attBack = null; busy = false; gone = []; resetTwo();
    Object.keys(draft).forEach(function (k) { draft[k].att = []; }); draft.goal.as = 'auto'; draft.task.plan = false;
    if (is('attached')) { draft.task.words = SAID.task; draft.task.att = [img(0), img(1), doc(FILES[0])]; draft.goal.words = SAID.goal; draft.goal.att = [img(2), doc(FILES[1])]; draft.idea.words = SAID.idea; draft.idea.att = [img(3)]; draft.backlog.words = SAID.backlog; draft.backlog.att = [img(4), img(5)]; }
    if (is('drafted')) draft.task.att = [img(0)];
    if (is('failed')) { draft.task.att = [img(0), doc(FILES[0])]; draft.goal.att = [img(2)]; }
    if (is('long')) { draft.task.att = [img(0), img(1), img(2), img(3), doc(LONGFILE)]; draft.goal.att = [img(4), doc(LONGFILE)]; }
    plan.att = is('attached', 'long') ? [img(2), doc(FILES[1])] : []; plan.as = 'goal';
  };
  var clearTwo = clear;
  clear = function (k) { clearTwo(k); draft[k].att = []; attNote = null; gone = gone.filter(function (g) { return g.kind !== k; }); if (k === 'task') draft.task.edit = null; if (k === 'goal') draft.goal.as = 'auto'; if (k === 'task') draft.task.plan = false; };
  var bringTwo = bring;
  bring = function (k, words, detail, proj, then) {
    var from = kindOf(canvas.screen), src = (from ? draft[from].att : plan.att || []).slice(), as = from ? null : plan.as;
    bringTwo(k, words, detail, proj, function (add) { draft[k].att = (add ? draft[k].att : []).concat(src); attNote = null; if (k === 'goal' && as) draft.goal.as = as; else if (k === 'goal' && from === 'task') draft.goal.as = 'task'; then(add); });
  };

  /* ---- The writing pages ---- */
  function clipButton(kind) { var n = draft[kind].att.length; return btn('', 'attach', { cls: 'round clip', icon: 'clip', aria: 'Attach' + (n ? ', ' + tally(draft[kind].att) + ' attached' : '') }).replace('</button>', (n ? '<b aria-hidden="true">' + n + '</b>' : '') + '</button>'); }
  function plansTask(kind) { return kind === 'task' && draft.task.plan && !bare(draft.task.project); }
  function sendLabel(kind, d) { return { goal: d.run ? 'Plan and run' : 'Plan', task: plansTask('task') ? 'Plan' : 'Start now', idea: d.dig ? 'Save and research' : 'Save', backlog: 'Add' }[kind]; }
  function sendButtons(kind) {
    var d = draft[kind], off = isOff(kind), saves = kind === 'task' && bare(d.project), pl = plansTask(kind), face = (kind === 'task' && !saves && !pl) || (kind === 'goal' && d.run), clip = clipButton(kind);
    if (listening === kind) return btn('Done', 'mic', { cls: 'main', icon: 'tick' });
    if (kind === 'goal' && !d.words.trim() && !d.att.length) return clip + btn('Speak your prompt', 'mic', { cls: 'main', icon: 'mic' });
    return clip + btn('', 'mic', { cls: 'round', icon: 'mic', aria: 'Dictate' }) + (kind === 'task' && !saves && !pl ? btn('Save', 'save', { off: off }) : '') + (saves ? btn('Save', 'save', { cls: 'main', off: off }) : btn(sendLabel(kind, d), 'submit', { cls: 'main', off: off, icon: face ? 'face' : '' }));
  }
  function strips(kind) {
    var d = draft[kind], n = attNote && attNote.kind === kind ? attNote : null;
    return (d.att.length ? strip(d.att, KINDS[kind][2]) : '') + (n ? '<div class="attnote">' + notice(n.tone, n.icon, n.text, n.act, n.label) + '</div>' : '');
  }
  function asPills() { return '<div class="pills" role="radiogroup" aria-label="Plan it as">' + [['auto', 'Claude picks'], ['task', 'One task'], ['goal', 'A goal']].map(function (o) { return '<button class="pillopt" role="radio" aria-checked="' + (draft.goal.as === o[0]) + '" data-act="planas" data-id="' + o[0] + '">' + ic('tick', 16) + '<span>' + o[1] + '</span></button>'; }).join('') + '</div>'; }
  var composerTwo = composer;
  composer = function (kind, cls) {
    composerTwo(kind, cls); if (picking) return;
    var s = $('[data-screen="' + KINDS[kind][2] + '"]'), f = s.querySelector('.fields'), h = strips(kind);
    if (kind === 'goal') { s.querySelector('.fieldlabel').textContent = 'What do you want done?'; s.querySelector('.opts').insertAdjacentHTML('afterbegin', asPills()); }
    if (kind === 'task' && draft.task.edit) s.querySelector('.bar h1').innerHTML = '<span class="strong editing">Edit task</span>';
    if (kind === 'task' && !draft.task.edit && !bare(draft.task.project)) s.querySelector('.dock').insertAdjacentHTML('beforebegin', '<div class="opts" data-section="Options" data-uh="newtask.options">' + toggle('prompt', 'Let Claude plan it first', 'planfirst', draft.task.plan) + '</div>');
    if (h) f.insertAdjacentHTML('beforeend', '<div class="attbox">' + h + '</div>');
    canvas.refresh();
  };
  ACT.planas = function (b, id) { draft.goal.as = id; hap('selection'); composer('goal'); focusAct('planas', '', id); };
  ACT.planfirst = function () { flip('task', 'plan', 'planfirst'); };

  /* ---- Attaching: from the clipboard, the photo library, the camera or a file ---- */
  function clipHas() { return !is('one-mac'); }
  ACT.attach = function (b) {
    var k = kindOf(canvas.screen), s = $('[data-screen="' + canvas.screen + '"]'); if (listening) { hush(); composer(k); }
    attBack = { kind: k, up: s.hasAttribute('data-kb'), at: caret[k] }; hap('light tap');
    sheet('Attach', '<div>' + (clipHas() ? choice('paste', 'Paste the copied picture', 'frompaste', '') : '') + choice('photos', 'Photos', 'fromphotos', '') + choice('camera', 'Camera', 'fromcamera', '') + choice('file', 'Files', 'fromfiles', '', '<span class="meta">Up to 50 MB</span>') + '</div>', b);
    var f = layer.querySelector('.choice'); if (f) f.focus({ preventScroll: true });
  };
  /* Back on the page: what was attached is in view, and the cursor and keyboard are where they were. */
  function attached(L, note) {
    var o = attBack, k = o.kind, d = draft[k]; closeLayer(true); d.att = d.att.concat(L); attNote = note ? { kind: k, tone: note.tone, icon: note.icon, text: note.text, act: note.act, label: note.label } : null; hap(note ? 'error' : 'success'); composer(k);
    if (o.up) { var t = fieldOf(k, o.at && o.at.key || 'words'); t.focus({ preventScroll: true }); if (o.at) t.setSelectionRange(o.at.s, o.at.e); follow(t); } else focusAct('attach');
    var box = $('[data-screen="' + canvas.screen + '"] .attbox'); if (box && !o.up) reveal(box); saidAtt(L.length ? tally(L) + ' attached' : '');
  }
  function saidAtt(t) { var s = $('[data-screen="' + canvas.screen + '"] .page'); if (s && t) s.insertAdjacentHTML('beforeend', '<p class="hush" role="status">' + t + '</p>'); }
  ACT.frompaste = function () { attached([img(0)]); };
  var picked = [];
  ACT.fromphotos = function () {
    picked = []; sheet('Photos', '<div class="photogrid" role="group" aria-label="Photos">' + [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11].map(function (n) { return '<button data-act="pickphoto" data-id="' + n + '" aria-pressed="false" aria-label="' + (n % 2 ? 'Photo' : 'Screenshot') + ' ' + (n + 1) + '">' + pic({ pic: n }) + '<b></b></button>'; }).join('') + '</div><div class="pad sheetfoot"><div class="buttons">' + btn('Attach', 'usephotos', { cls: 'main', off: true }) + '</div></div>');
  };
  ACT.pickphoto = function (b, n) {
    var i = picked.indexOf(+n); if (i < 0) picked.push(+n); else picked.splice(i, 1); hap('selection');
    [].forEach.call(layer.querySelectorAll('[data-act="pickphoto"]'), function (x) { var j = picked.indexOf(+x.getAttribute('data-id')); x.setAttribute('aria-pressed', j >= 0); x.querySelector('b').textContent = j >= 0 ? j + 1 : ''; });
    var u = layer.querySelector('[data-act="usephotos"]'); u.querySelector('span').textContent = picked.length ? 'Attach ' + picked.length : 'Attach'; if (picked.length) u.removeAttribute('aria-disabled'); else u.setAttribute('aria-disabled', 'true');
  };
  ACT.usephotos = function () { attached(picked.map(img)); };
  function camera(took) { sheet('Camera', '<div class="finder">' + pic({ pic: 7 }) + '</div><div class="pad sheetfoot"><div class="buttons">' + (took ? btn('Retake', 'fromcamera') + btn('Use photo', 'usecamera', { cls: 'main' }) : btn('Take photo', 'shoot', { cls: 'main', icon: 'camera' })) + '</div></div>'); var m = layer.querySelector('.buttons .main'); if (m) m.focus({ preventScroll: true }); }
  ACT.fromcamera = function () { camera(); }; ACT.shoot = function () { hap('light tap'); camera(true); }; ACT.usecamera = function () { attached([img(7)]); };
  ACT.fromfiles = function () { sheet('Files', '<div>' + FILES.map(function (f, i) { return choice('file', '<span class="strong">' + f[0] + '</span><br><span class="meta">' + f[1] + ' · ' + f[2] + '</span>', 'usefile', i); }).join('') + '</div>'); };
  ACT.usefile = function (b, i) { var f = FILES[i]; if (f[3]) attached([], { tone: 'failed', icon: 'stop', text: '“' + f[0] + '” is ' + f[2] + '. A file can be up to 50 MB.', act: 'attach', label: 'Pick another' }); else attached([doc(f)]); };
  function attOf(id) { return (kindOf(canvas.screen) ? draft[kindOf(canvas.screen)].att : plan.att).filter(function (a) { return a.id === +id; })[0]; }
  ACT.seeatt = function (b, id) {
    var a = attOf(id), mine = !!kindOf(canvas.screen); if (!a) return;
    sheet(isPic(a) ? a.name : esc(a.name), (isPic(a) ? '<div class="finder">' + pic(a) + '</div>' : '<div class="pad"><p class="meta">' + a.kind + ' · ' + a.size + '</p></div>') + '<div class="pad sheetfoot"><div class="buttons">' + (mine ? btn('Remove', 'dropatt', { cls: 'danger', id: id }) : '') + (isPic(a) ? '' : btn('Open', 'outside', { icon: 'open' })) + '</div></div>', b);
  };
  ACT.dropatt = function (b, id) {
    var k = kindOf(canvas.screen), d = draft[k], a = attOf(id), i = d.att.indexOf(a); closeLayer(true); if (i < 0) return; d.att.splice(i, 1); hap('light tap');
    gone.push({ kind: k, a: a, i: i }); goneNote(k); composer(k); focusAct('undoatt'); reveal($('[data-screen="' + canvas.screen + '"] .attbox'));
  };
  /* Several can be undone in turn, the last one first. */
  function goneNote(k) {
    var L = gone.filter(function (g) { return g.kind === k; }), a = L.length && L[L.length - 1].a;
    attNote = a ? { kind: k, tone: 'idle', icon: 'bin', text: (isPic(a) ? attName(a) : '“' + esc(a.name) + '”') + ' removed.', act: 'undoatt', label: 'Undo' } : null;
  }
  ACT.undoatt = function () { var k = kindOf(canvas.screen), o = gone.filter(function (g) { return g.kind === k; }).pop(); gone.splice(gone.indexOf(o), 1); draft[k].att.splice(o.i, 0, o.a); goneNote(k); hap('light tap'); composer(k); focusAct('seeatt', '', String(o.a.id)); };
  /* Pasting a picture or a file into the words attaches it. */
  canvas.root.addEventListener('paste', function (e) {
    var k = kindOf(canvas.screen), F = e.clipboardData && e.clipboardData.files; if (!k || !F || !F.length) return; e.preventDefault();
    var t = canvas.root.activeElement, at = t && t.matches && t.matches('[data-field]') ? { key: t.getAttribute('data-field'), s: t.selectionStart, e: t.selectionEnd } : null; attBack = { kind: k, up: !!at, at: at };
    attached([].map.call(F, function (f) { return /^image\//.test(f.type) ? { id: ++attNo, src: URL.createObjectURL(f), name: 'Picture' } : { id: ++attNo, name: f.name, kind: 'File', size: Math.max(1, Math.round(f.size / 1024)) + ' KB' }; }));
  });

  /* ---- Sending: attachments go first, and nothing starts until they have all arrived ---- */
  function sending(kind, then, only) {
    var n = 0, L = only || draft[kind].att, s = $('[data-screen="' + KINDS[kind][2] + '"]'), g = gen, sc = canvas.screen; stopped = false; busy = true; s.removeAttribute('data-kb'); s.querySelector('.page').classList.add('busy'); s.querySelector('.write').inert = true; [].forEach.call(s.querySelectorAll('.opts, .projline, .kindbtn'), function (x) { x.inert = true; });
    var old = s.querySelector('.actions .notice'); if (old) old.remove();
    s.querySelector('.actions .buttons').innerHTML = btn('Stop', 'sendstop') + '<p class="sendline" role="status"><span></span></p>'; focusAct('sendstop');
    (function next() {
      if (g !== gen || sc !== canvas.screen) { busy = false; return; } if (n === L.length) { busy = false; return then(); }
      [].forEach.call(s.querySelectorAll('.att'), function (t) { t.classList.toggle('now', t.querySelector('.see').getAttribute('data-id') === String(L[n].id)); }); n++;
      s.querySelector('.sendline span').textContent = L.length === 1 ? 'Sending ' + tally(L) : 'Sending ' + n + ' of ' + L.length; sendTimer = setTimeout(next, 700);
    })();
  }
  function stopSending() { clearTimeout(sendTimer); stopped = true; busy = false; composer(kindOf(canvas.screen)); }
  ACT.sendstop = function () { stopSending(); hap('light tap'); focusAct('submit', '.actions '); };
  var faceTwo = face;
  face = function (then) { faceTwo(function () { var k = kindOf(canvas.screen); if (k && draft[k].att.length && !draft[k].edit) sending(k, then); else then(); }); };
  var submitTwo = submit;
  submit = function (kind, how) {
    var d = draft[kind], go; stopped = false; if (attNote) { attNote = null; composer(kind); }
    if (!d.words.trim()) return submitTwo(kind, how);
    if (d.edit) return keepEdit(how !== 'save');
    if (plansTask(kind) && how !== 'save') go = function () {
      if (!attempt(kind)) { composer(kind); focusAct('submit', '.notice '); return; }
      hap('success'); var i = d.project, pl = newPlan(mix(d.words, d.detail), i, false); pl.as = 'task'; pl.att = d.att.slice(); plan = pl; clear(kind); made.unshift({ plan: pl, project: i }); canvas.navigate('plan', { replace: true }); making(pl);
    }; else go = function () { submitTwo(kind, how); };
    if ((kind === 'task' && how !== 'save' && !plansTask(kind)) || (kind === 'goal' && d.run) || !d.att.length) go(); else sending(kind, go);
  };

  /* ---- What Claude made of it: a goal, or one task ---- */
  function newPlan(words, project, run, id) {
    var g = draft && draft.goal, mine = g && !id && g.words.trim() === words, as = mine ? g.as : 'goal';
    return { stage: 'making', words: words, project: project, run: run, step: 0, idea: id || null, att: mine ? (g.att || []).slice() : [], as: as === 'auto' ? (words.length > 90 ? 'goal' : 'task') : as, open: as === 'auto' };
  }
  function stepsOf(pl) { var T = pl.fix ? FIXSTEPS : pl.idea ? IDEASTEPS : pl.as === 'task' ? [taskOf(pl).step, 'Writing the task', 'Checking the plan'] : STEPS; return pl.att && pl.att.length ? ['Reading ' + tally(pl.att)].concat(T) : T; }
  function planName() { return plan.idea ? IDEAS[plan.idea].title : plan.as === 'task' ? taskOf(plan).title : 'Goodnight fade'; }
  function madeRow(m, i) {
    var S = { making: ['working', 'Planning'], ready: ['needs', 'Plan ready'], bad: ['failed', 'Plan failed'], running: ['working', 'Running'], held: ['idle', 'Held'], sched: ['idle', 'Waiting'] }[m.plan.stage], p = project(m.project), known = m.plan.stage !== 'making' && m.plan.stage !== 'bad';
    return S && (filter == null || filter === m.project) ? row({ act: 'openplan', id: i, tone: S[0], icon: known ? (m.plan.as === 'task' ? 'task' : 'goals') : 'prompt', title: known ? (m.plan.as === 'task' ? esc(taskOf(m.plan).title) : 'Goodnight fade') : esc(m.plan.words), state: S[1], meta: [filter == null ? p.project : '', many() ? p.mac : ''].filter(Boolean).join(' · ') }) : '';
  }
  function taskPlan(cls) {
    var T = taskOf(plan), p = project(plan.project), run = plan.stage === 'running', off = down(p.mac);
    var h = '<div class="page" data-tone="' + (run ? 'working' : 'needs') + '">' + backbar(esc(T.title), 'Goals', run ? '' : '<button class="barbtn moreb" data-act="planmore" aria-label="More" aria-haspopup="dialog"' + (off ? ' aria-disabled="true"' : '') + '>' + ic('more') + '</button>') +
      '<div class="field"><div class="ask" data-section="The task" data-uh="plan.head"><div class="kind">' + ic('task', 20) + '<span role="status">' + (run ? 'Running' : 'Task ready') + '</span></div><h1 class="title">' + esc(T.title) + '</h1><p class="meta">T4681 · ' + where(p) + '</p></div>' + (run ? thread(1, 0, 1, '', 'Running') : '') + '</div>' +
      '<div class="body plan"><section data-section="Details" data-uh="plan.detail"><h2>Details</h2><p class="prose">' + esc(T.does) + '</p></section><section data-section="Done when" data-uh="plan.outcome"><h2>Done when</h2><p class="prose">' + esc(T.done) + '</p></section><section data-section="Estimate" data-uh="plan.estimate"><h2>Estimate</h2><p class="prose">' + T.est + '</p></section>' +
      '<section data-section="Your words" data-uh="plan.words"><h2>Your words</h2><p class="prose words-said">' + esc(plan.words) + '</p></section></div>';
    h += foot((off ? lostNotice(p.mac, '') : failed('run', p.mac, 'Not started.', 'Start again', 'run')) + '<div class="buttons">' + (run ? btn('Open the task', 'elsewhere') : btn('Edit', 'editplan', { off: off }) + btn('Start now', 'run', { cls: 'main', off: off, icon: 'face' })) + '</div>', 'plan');
    put('plan', h + '</div>', cls); plan.fresh = false;
  }
  var planTwo = planPage;
  planPage = function (cls) {
    var st = plan.stage, s = $('[data-screen="plan"]'); if (st !== 'making') { if (plan.again) { plan.again = false; plan.both = true; } if (snack && snack.plan) snack = null; }
    if (plan.as === 'task' && !is('loading') && st !== 'making' && st !== 'bad') taskPlan(cls); else planTwo(cls);
    var m = s.querySelector('.bar .mid'); if (m && m.textContent === 'New goal') m.textContent = 'Prompt';
    if (!plan.att || !plan.att.length || is('loading')) return;
    var w = s.querySelector('[data-uh="plan.words"]'), b = s.querySelector('.body'); if (w) w.insertAdjacentHTML('beforeend', strip(plan.att, 'plan', true)); else if (b) b.insertAdjacentHTML('beforeend', '<section>' + strip(plan.att, 'plan', true) + '</section>'); canvas.refresh();
  };
  var moreTwo = ACT.planmore;
  ACT.planmore = function (b) {
    if (plan.idea) return moreTwo(b); var t = plan.as === 'task';
    sheet(planName(), '<div>' + choice(t ? 'goals' : 'task', plan.both ? (t ? 'Go back to the goal plan' : 'Go back to the one-task plan') : t ? 'Plan it as a goal' : 'Plan it as one task', 'planother', '') + (stuck() ? '' : choice('again', 'Change the prompt and plan again', 'replan', '')) + choice('bin', '<span class="danger">Drop the ' + (t ? 'task' : 'goal') + '</span>', 'dropgoal', '') + '</div>', b);
  };
  /* The first plan stays until one of the two is run. */
  function otherPlan(pl) { pl.as = pl.as === 'task' ? 'goal' : 'task'; }
  function backToFirst(pl) { pl.again = false; otherPlan(pl); setStage(pl, 'ready'); hap('light tap'); planPage(); focusTitle(); }
  ACT.planother = function () {
    var pl = plan; closeLayer(true); if (pl.both) { otherPlan(pl); hap('selection'); planPage('swap'); return focusTitle(); }
    otherPlan(pl); pl.again = true; snack = { text: 'Planning it as ' + (pl.as === 'task' ? 'one task' : 'a goal'), label: 'Undo', plan: pl, act: function () { plan = pl; backToFirst(pl); } }; ACT.planagain();
  };
  var stopTwo = ACT.planstop;
  ACT.planstop = function () { if (!plan.again) return stopTwo(); snack = null; backToFirst(plan); };
  /* Edit changes the planned task itself: Cancel goes back to it as it was, Save and Start now keep the changes. */
  ACT.editplan = function () {
    var T = taskOf(plan), pl = plan, d = draft.task; stash(); d.words = T.title; d.detail = T.does + DONE + T.done; d.project = pl.project; d.att = pl.att.slice(); d.plan = false; d.edit = pl; d.was = said(d);
    hap('light tap'); canvas.navigate('newtask');
  };
  function said(d) { return JSON.stringify([d.words, d.detail, d.project, d.att.map(function (a) { return a.id; })]); }
  function endEdit() { var pl = draft.task.edit; closeLayer(true); clear('task'); plan = pl; if (depth > 0) canvas.back(); else canvas.navigate('plan', { replace: true }); }
  function keepEdit(run) {
    var d = draft.task, pl = d.edit, cut = d.detail.indexOf(DONE), T = taskOf(pl), fresh = d.att.filter(function (a) { return pl.att.indexOf(a) < 0; });
    var go = function () {
      if (!attempt('task')) { composer('task'); focusAct('submit', '.notice '); return; }
      pl.edited = { title: d.words.trim(), does: cut < 0 ? d.detail.trim() : d.detail.slice(0, cut).trim(), done: cut < 0 ? T.done : d.detail.slice(cut + DONE.length).trim(), est: T.est, step: T.step };
      made.forEach(function (m) { if (m.plan === pl) m.project = d.project; }); pl.project = d.project; pl.att = d.att.slice(); if (run) setStage(pl, 'running'); hap('success'); endEdit();
    }, send = function () { if (fresh.length) sending('task', go, fresh); else go(); };
    if (run) face(send); else send();
  }
  var cancelTwo = ACT.cancel;
  ACT.cancel = function (b) {
    if (busy) stopSending(); var d = draft.task; if (canvas.screen !== 'newtask' || !d.edit) return cancelTwo(b);
    if (listening) { hush(); composer('task'); } if (said(d) === d.was) return endEdit();
    sheet('Keep your changes?', '<div>' + choice('tick', 'Keep them', 'editkeep', '', '', ' data-first') + choice('bin', '<span class="danger">Undo them</span>', 'editdrop', '') + '</div>', b);
  };
  ACT.editkeep = function () { closeLayer(true); submit('task', 'save'); }; ACT.editdrop = function () { hap('light tap'); endEdit(); };
  var newTwo = ACT['new'];
  ACT['new'] = function (b) { if (draft.task.edit) clear('task'); newTwo(b); var s = layer.querySelector('[data-act="start"][data-id="goal"] > span'); if (s) s.innerHTML = 'Prompt<br><span class="meta">Task or goal</span>'; };


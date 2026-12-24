window.ultrahandSetup = function (canvas) {
  var $ = canvas.$, $$ = canvas.$$, layer = $('#layer'), opener = null;
  var P = { search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16.2 16.2L21 21', mac: 'M5 5h14v10H5zM2.5 19h19', off: 'M4 4l16 16M8.5 15.5a5 5 0 0 1 5-1.3M5 12a10 10 0 0 1 5-2.7M14 9.2A10 10 0 0 1 19 12M12 19v.1', back: 'M15 5l-7 7 7 7', go: 'M9 5l7 7-7 7', tick: 'M5 12.5l4.5 4.5L19 7.5', plus: 'M12 5v14M5 12h14', wifi: 'M3 9.5c5-4.6 13-4.6 18 0M6.5 13c3-2.8 8-2.8 11 0M10 16.5c1.2-1 2.8-1 4 0M12 19.5v.01', away: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M3 12h18M12 3c3.5 3 3.5 15 0 18M12 3c-3.5 3-3.5 15 0 18', photos: 'M4 5h16v14H4zM4 16l4.5-4.5 4 4 3-3L20 17M15.5 8.8v.1', smile: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9 10v.1M15 10v.1M8.5 14.5c2 2 5 2 7 0', question: 'M4 5h16v11H11l-4 4v-4H4zM10 9a2 2 0 1 1 2.6 1.9c-.4.2-.6.5-.6.9M12 13.6v.1', design: 'M4 4h16v16H4zM4 9h16M10 9v11', stop: 'M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 8v5M12 16v.1', clock: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.5V12l3 2', goals: 'M3 17h4M10 17h4M10 13h4M17 17h4' };
  function ic(n, s) { s = s || 24; return '<svg width="' + s + '" height="' + s + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' + P[n] + '"/></svg>'; }
  var PHOTO = '<svg class="photo" viewBox="0 0 40 40" preserveAspectRatio="xMidYMid slice" aria-hidden="true"><path fill="#8fc1e3" d="M0 0h40v40H0z"/><circle cx="29" cy="11" r="5" fill="#ffe08a"/><path fill="#4f7f6a" d="M0 30l12-14 9 10 6-6 13 13v7H0z"/><path fill="#2f5a4a" d="M0 36l16-9 24 9v4H0z"/></svg>';
  var EMOJI = [['💼', 'Briefcase'], ['🏠', 'House'], ['🎮', 'Game controller'], ['🧪', 'Test tube'], ['🎧', 'Headphones'], ['📚', 'Books'], ['🚀', 'Rocket']], MORE = ['🐙', '🌵', '☕️', '🎸', '🛠️', '🌙', '🍕', '🦊', '⚡️', '🎨', '🏢', '🐶'];
  var macs, cur = 'work', draft, was = '';
  var FIND = '<div class="finds"><button class="find1" data-act="none" aria-label="Search">' + ic('search') + '</button></div>';
  function esc(t) { return String(t).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/"/g, '&quot;'); }
  function is(s) { return canvas.state === s; }
  function hap(n) { canvas.toast('Haptic: ' + n, 1100); }
  function reset() {
    var bare = is('unnamed') || is('one-mac'), long = is('long');
    macs = { work: { own: long ? 'Morgan’s 16-inch MacBook Pro (Engineering)' : 'MacBook Pro', nick: bare ? '' : long ? 'Engineering laptop' : 'Work', pic: bare ? '' : '💼', run: '4 agents working on 3 goals' }, home: { own: long ? 'Morgan’s Mac Studio in the upstairs office' : 'Mac Studio', nick: bare || long ? '' : 'Personal', pic: bare || long ? '' : 'photo', run: '2 agents working on 1 goal' } };
    cur = is('mac-down') ? 'home' : 'work'; draft = null;
  }
  function ids() { return is('one-mac') ? ['work'] : ['work', 'home']; }
  function name(m) { return macs[m].nick || macs[m].own; }
  function same(m, t) { return ids().filter(function (o) { return o !== m && t && name(o).toLowerCase() === t.trim().toLowerCase(); })[0]; }
  function alertName(m) { var t = name(m); if (same(m, t)) t = M_own(m); return t.length > 20 ? t.slice(0, 19).trim() + '…' : t; }
  function M_own(m) { return macs[m].own; }
  function down(m) { return is('mac-down') && m === 'home'; }
  function pic(p, badge) { return '<span class="pic" aria-hidden="true">' + (p === 'photo' ? PHOTO : p ? p : ic('mac')) + (badge ? '<span class="badge">' + ic('off', 16) + '</span>' : '') + '</span>'; }
  function btn(t, act, cls, icon) { return '<button class="btn ' + (cls || '') + '" data-act="' + act + '">' + (icon ? ic(icon, 20) : '') + '<span>' + t + '</span></button>'; }
  function put(id, h) { var e = $('[data-screen="' + id + '"]'), y = e.scrollTop; e.innerHTML = h; e.scrollTop = y; canvas.refresh(); }
  function backbar(mid, act, right) { return '<div class="bar"><button class="barbtn back" data-act="' + act + '" aria-label="Back">' + ic('back') + '</button><span class="mid">' + mid + '</span>' + (right || '<span style="width:44px"></span>') + '</div>'; }

  /* A notification. With one Mac that has no nickname or picture, only the project is named. */
  function note(n, m, tag, act) {
    var M = macs[m], says = is('one-mac') && !M.nick && !M.pic ? '' : alertName(m), from = [says, n.project].filter(Boolean).join(' · '), app = '<span class="app" aria-hidden="true"><i></i><i></i><i></i></span>';
    return '<' + tag + ' class="note' + (M.pic ? ' haspic' : '') + '"' + (act ? ' data-act="' + act + '"' : '') + ' data-uh="lock.alert">' + app + '<span><span class="top">' + n.title + '<span>' + n.at + '</span></span>' + (from ? '<span class="from">' + esc(from) + '</span>' : '') + '<span class="said">' + n.said + '</span></span>' + (M.pic ? pic(M.pic) : '') + (n.acts ? '<span class="acts">' + n.acts.map(function (a) { return '<button data-act="answer">' + a + '</button>'; }).join('') + '</span>' : '') + '</' + tag + '>';
  }
  function lock() {
    var L = is('long'), N = [
      [{ title: 'Question', project: L ? 'customer-checkout-web' : 'webapp', at: 'now', said: 'Which page should it link from?', acts: ['Cart', 'Account', 'Reply…'] }, 'work', 'article'],
      [{ title: 'Goal finished', project: L ? 'home-automation-dashboard' : 'roon-bridge', at: '9:39 PM', said: 'Quiet hours. Every room stays under the volume you chose.' }, 'home'],
      [{ title: 'Task failed', project: 'billing-api', at: '9:12 PM', said: 'Retry a refund once: the test server didn’t answer.' }, 'work'],
      [{ title: 'Nothing is running', project: '', at: '7:50 PM', said: '2 goals are ready' }, 'home']];
    put('lock', '<div class="lock"><div class="when"><p>Thursday, December 24</p><p class="clock">9:41</p></div><div class="pile" data-section="Notifications" data-uh="lock.alerts">' + N.map(function (n) { return note(n[0], ids().length < 2 ? 'work' : n[1], n[2] || 'button', n[2] ? '' : 'opened'); }).join('') + '</div></div>');
  }
  function list() {
    put('macs', '<div class="page" data-tone="plain">' + backbar('Macs', 'none') + '<div class="field"><h1 class="headline">Macs</h1></div><div class="grow"><ul data-section="Macs" data-uh="macs.list">' + ids().map(function (m) {
      var d = down(m); return '<li data-tone="' + (d ? 'failed' : 'idle') + '"><button class="row macrow" data-act="open" data-id="' + m + '">' + pic(macs[m].pic, d) + '<span><span class="strong">' + esc(name(m)) + '</span><span class="meta"><span class="ln">' + (d ? 'Can’t reach it' : 'Connected on this network') + '</span>' + (same(m, name(m)) ? '<span class="ln">' + esc(macs[m].own) + '</span>' : '') + (d ? '' : '<span class="ln">' + macs[m].run + '</span>') + '</span></span><span class="go">' + ic('go', 16) + '</span></button></li>'; }).join('') + '</ul></div><div class="body"><div class="buttons">' + btn('Connect ' + (ids().length > 1 ? 'a' : 'another') + ' Mac', 'none', '', 'plus') + '<button class="find1" data-act="none" aria-label="Search">' + ic('search') + '</button></div></div></div>');
  }
  function page() {
    var m = cur, M = macs[m], d = down(m), line = function (i, t, s, link) { return '<li class="linkrow">' + ic(i) + '<span><span class="strong">' + t + '</span><br><span class="meta">' + s + '</span></span>' + (link ? '<button class="linkbtn" data-act="none">' + link + '</button>' : '') + '</li>'; }, meter = function (t, p, at) { return '<div class="meter"><div class="top"><span class="prose">' + t + '</span><span class="strong">' + p + '% used</span></div><span class="track" aria-hidden="true"><i style="width:' + p + '%"></i></span><p class="meta">Resets ' + at + '</p></div>'; };
    put('mac', '<div class="page" data-tone="' + (d ? 'failed' : 'plain') + '">' + backbar(esc(name(m)), 'list', '<button class="barbtn pill" data-act="edit" aria-label="' + (M.nick || M.pic ? 'Edit name and picture' : 'Name this Mac') + '">' + (M.nick || M.pic ? 'Edit' : 'Name this Mac') + '</button>') +
      '<div class="field"><div class="machead" data-section="The Mac" data-uh="mac.head"><button class="picbtn" data-act="edit" aria-label="Change its picture">' + pic(M.pic) + '</button><div>' + (d ? '<div class="kind">' + ic('off', 20) + '<span>Can’t reach it</span></div>' : '') + '<h1 class="headline">' + esc(name(m)) + '</h1>' + (M.nick ? '<p class="meta">' + esc(M.own) + '</p>' : '') + '<p class="meta">' + (d ? 'Last updated 9:12 PM' : M.run) + '</p></div></div></div><div class="body cols">' +
      '<section data-section="Connection" data-uh="mac.connection"><h2>Connection</h2><ul>' + line('wifi', 'Same network', d ? 'No answer. It may be asleep or off.' : 'Connected', d ? 'Try again' : '') + line('away', 'Other networks', 'Ready, through Tailscale') + '</ul></section>' +
      '<section data-section="Work hours" data-uh="mac.hours"><h2>Work hours</h2><ul>' + line('clock', 'Open now', '8:00 AM to 5:00 PM, weekdays') + '</ul></section><section data-section="Claude usage" data-uh="mac.usage"><h2>Claude usage</h2><div class="meters">' + meter('5 hours', 42, 'at 11:20 PM') + meter('Week', 61, 'Friday at 9:00 AM') + '</div></section>' +
      '<section data-section="Alerts" data-uh="mac.alerts"><h2>Alerts</h2><div class="edge">' + [['question', 'A question'], ['design', 'Something to approve or do'], ['stop', 'Something broke'], ['clock', 'Nothing is running'], ['goals', 'A goal finished']].map(function (a) { return '<button class="opt" role="switch" aria-checked="true" data-act="flip"' + (d ? ' aria-disabled="true"' : '') + '>' + ic(a[0]) + '<span>' + a[1] + '</span><span class="switch"></span></button>'; }).join('') + '</div></section><section data-section="Disconnect" data-uh="mac.leave"><button class="linkbtn danger" data-act="none">Disconnect ' + esc(name(m)) + '</button></section></div>' + FIND + '</div>');
  }
  function changed() { var M = macs[cur]; return draft && (draft.nick.trim() !== M.nick || draft.pic !== M.pic); }
  function preview() {
    var keep = macs[cur]; macs[cur] = { own: keep.own, nick: draft.nick.trim(), pic: draft.pic };
    var h = note({ title: 'Question', project: 'webapp', at: 'now', said: 'Which page should it link from?' }, cur, 'div'); macs[cur] = keep; return h;
  }
  function tile(p, label) { var on = draft.pic === p; return '<button role="radio" aria-checked="' + on + '" aria-label="' + label + '" data-act="pick" data-id="' + p + '">' + (p ? pic(p) : '<span class="pic none">None</span>') + (on ? '<span class="on">' + ic('tick', 16) + '</span>' : '') + '</button>'; }
  function tiles() {
    if (draft.pic && draft.pic !== 'photo' && !EMOJI.some(function (e) { return e[0] === draft.pic; })) draft.mine = draft.pic;
    return tile('', 'No picture') + (draft.photo ? tile('photo', 'Your photo') : '') + (draft.mine ? tile(draft.mine, 'Your emoji') : '') + EMOJI.map(function (e) { return tile(e[0], e[1]); }).join('');
  }
  function edit() {
    if (!draft) draft = { nick: macs[cur].nick, pic: macs[cur].pic, photo: macs[cur].pic === 'photo' };
    put('edit', '<div class="page edit" data-tone="plain"><div class="bar"><button class="barbtn" data-act="cancel">Cancel</button><h1>Name and picture</h1><button class="barbtn pill save" data-act="save">Save</button></div><div class="body">' +
      '<section data-section="Name" data-uh="edit.name"><div class="stack form"><div class="preview" role="img" aria-label="How its notifications look" data-uh="edit.preview">' + preview() + '</div><label class="card"><span>Nickname<b class="count" role="status"></b></span><input data-nick autocomplete="off" autocapitalize="words" enterkeyhint="done" maxlength="20" placeholder="' + esc(macs[cur].own) + '" value="' + esc(draft.nick) + '"></label><p class="meta twin" role="status"></p></div></section>' +
      '<section data-section="Picture" data-uh="edit.picture"><h2 id="pich">Picture</h2><div class="pics" role="radiogroup" aria-labelledby="pich">' + tiles() + '</div><div class="edge opts"><button class="opt" data-act="photo">' + ic('photos') + '<span>Choose a photo</span><span class="go">' + ic('go', 16) + '</span></button><button class="opt" data-act="emoji">' + ic('smile') + '<span>Another emoji</span><span class="go">' + ic('go', 16) + '</span></button></div></section></div></div>'); tell();
  }
  function redraw() { tell(); $('.pics').innerHTML = tiles(); canvas.refresh(); }
  function tell() { var t = draft.nick.trim(), o = same(cur, t); $('.twin').textContent = o ? M_own(o) + ' is already called ' + name(o) + '.' : ''; $('.count').textContent = draft.nick.length >= 15 ? draft.nick.length + ' of 20' : ''; $('.preview').innerHTML = preview(); $('.preview').setAttribute('aria-label', 'Preview: ' + $('.preview').textContent); }
  function render() { var s = canvas.screen; ({ lock: lock, macs: list, mac: page, edit: edit })[s](); }
  function focus(sel) { var b = $('[data-screen="' + canvas.screen + '"] ' + sel); if (b) b.focus({ preventScroll: true }); }
  function openSheet(title, inner, from) { opener = from; layer.innerHTML = '<div class="scrim" data-act="close"></div><div class="sheet" role="dialog" aria-modal="true" aria-label="' + title + '" data-section="' + title + '"><header><h2 class="title">' + title + '</h2>' + (from === 'cancel' ? '' : btn('Close', 'close', 'small')) + '</header>' + inner + '</div>'; layer.hidden = false; $('[data-screen="' + canvas.screen + '"]').inert = true; layer.querySelector('.sheet button').focus({ preventScroll: true }); canvas.refresh(); }
  function closeSheet() { if (layer.hidden) return; layer.hidden = true; layer.innerHTML = ''; $$('[data-screen]').forEach(function (s) { s.inert = false; }); if (opener) focus('[data-act="' + opener + '"]'); canvas.refresh(); }
  var ACTS = {
    none: function () {}, close: closeSheet, flip: function (b) { if (b.getAttribute('aria-disabled')) return; b.setAttribute('aria-checked', b.getAttribute('aria-checked') !== 'true'); hap('selection'); },
    opened: function () { canvas.toast('Opens what it’s about'); }, answer: function () { canvas.toast('Answered from the lock screen'); },
    open: function (b, id) { cur = id; draft = null; canvas.navigate('mac'); }, list: function () { canvas.navigate('macs', { replace: true }); },
    edit: function () { draft = null; canvas.navigate('edit'); },
    pick: function (b, id) { draft.pic = id; hap('selection'); redraw(); focus('[aria-checked="true"]'); },
    photo: function () { draft.photo = true; draft.pic = 'photo'; hap('selection'); redraw(); canvas.toast('iOS photo picker, then a square crop'); },
    emoji: function () { openSheet('Another emoji', '<div class="pad"><p class="meta">On the phone, this is iOS’s emoji keyboard.</p><div class="pics" data-uh="edit.emoji">' + MORE.map(function (e) { return '<button data-act="takeemoji" data-id="' + e + '" aria-label="' + e + '">' + pic(e) + '</button>'; }).join('') + '</div></div>', 'emoji'); },
    takeemoji: function (b, id) { draft.pic = id; closeSheet(); hap('selection'); redraw(); },
    save: function () { macs[cur].nick = draft.nick.trim(); macs[cur].pic = draft.pic; draft = null; hap('success'); canvas.navigate('mac', { replace: true }); },
    cancel: function () { if (changed()) openSheet('Discard changes?', '<div class="pad"><div class="buttons">' + btn('Keep editing', 'close', '') + btn('Discard', 'discard', 'danger') + '</div></div>', 'cancel'); else ACTS.discard(); },
    discard: function () { closeSheet(); draft = null; canvas.navigate('mac', { replace: true }); }
  };
  canvas.root.addEventListener('click', function (e) { var t = e.target.closest('[data-act]'); if (t) ACTS[t.getAttribute('data-act')](t, t.getAttribute('data-id')); });
  canvas.root.addEventListener('input', function (e) { if (e.target.matches('[data-nick]')) { draft.nick = e.target.value; tell(); } });
  canvas.root.addEventListener('keydown', function (e) { if (e.key === 'Escape' && !layer.hidden) { e.stopPropagation(); closeSheet(); } });
  canvas.root.addEventListener('scroll', function (e) { var p = e.target.querySelector && e.target.querySelector('.page'); if (p) p.classList.toggle('scrolled', e.target.scrollTop > 60); }, true);
  canvas.onNavigate(function (n) { closeSheet(); canvas.setStatusBar(n.screen === 'lock' ? 'light' : 'auto'); render(); if (n.from && n.from !== n.screen) setTimeout(function () { if (n.from === 'edit') return focus('[data-act="edit"].pill'); var h = $('[data-screen="' + canvas.screen + '"] h1'); if (h) { h.tabIndex = -1; h.focus({ preventScroll: true }); } }, 60); });
  canvas.onState(function (s) { if (was === s) return; was = s; reset(); closeSheet(); render(); });
  reset(); was = canvas.state; canvas.setStatusBar(canvas.screen === 'lock' ? 'light' : 'auto'); render();
};

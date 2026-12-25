  var $ = canvas.$, $$ = canvas.$$, layer = $('#layer'), opener = null;
  var P = { search: 'M11 4a7 7 0 1 0 0 14 7 7 0 0 0 0-14zM16.2 16.2L21 21', mac: 'M5 5h14v10H5zM2.5 19h19', pencil: 'M4 20l1-4.5L16.5 4 20 7.5 8.5 19z', off: 'M4 4l16 16M8.5 15.5a5 5 0 0 1 5-1.3M5 12a10 10 0 0 1 5-2.7M14 9.2A10 10 0 0 1 19 12M12 19v.1', back: 'M15 5l-7 7 7 7', go: 'M9 5l7 7-7 7', down: 'M6 9l6 6 6-6', tick: 'M5 12.5l4.5 4.5L19 7.5', plus: 'M12 5v14M5 12h14', wifi: 'M3 9.5c5-4.6 13-4.6 18 0M6.5 13c3-2.8 8-2.8 11 0M10 16.5c1.2-1 2.8-1 4 0M12 19.5v.01', away: 'M12 3a9 9 0 1 0 0 18a9 9 0 0 0 0-18M3 12h18M12 3c3.5 3 3.5 15 0 18M12 3c-3.5 3-3.5 15 0 18', photos: 'M4 5h16v14H4zM4 16l4.5-4.5 4 4 3-3L20 17M15.5 8.8v.1', smile: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM9 10v.1M15 10v.1M8.5 14.5c2 2 5 2 7 0', question: 'M4 5h16v11H11l-4 4v-4H4zM10 9a2 2 0 1 1 2.6 1.9c-.4.2-.6.5-.6.9M12 13.6v.1', design: 'M4 4h16v16H4zM4 9h16M10 9v11', stop: 'M8 3h8l5 5v8l-5 5H8l-5-5V8zM12 8v5M12 16v.1', clock: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 7.5V12l3 2', goals: 'M3 17h4M10 17h4M10 13h4M17 17h4', needs: 'M4 5h16v14H4zM4 13h5l1.5 2.5h3L15 13h5', ideas: 'M9 18h6M10 21h4M12 3a6 6 0 0 0-3.6 10.8c.6.5.9 1.2.9 2h5.4c0-.8.3-1.5.9-2A6 6 0 0 0 12 3z', gauge: 'M4 18a9 9 0 1 1 16 0M12 14l4-5', phone: 'M7 3h10v18H7zM11 18h2', minus: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM8 12h8', more: 'M5.5 12h.1M12 12h.1M18.5 12h.1', info: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM12 11v5.5M12 7.5v.1', work: 'M12 3a9 9 0 1 0 0 18 9 9 0 0 0 0-18zM10 8.5l5.5 3.5-5.5 3.5z' };
  function ic(n, s) { s = s || 24; return '<svg width="' + s + '" height="' + s + '" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="' + P[n] + '"/></svg>'; }
  var MORE = ['🐙', '🌵', '☕️', '🎸', '🛠️', '🌙', '🍕', '🦊', '⚡️', '🎨', '🏢', '🐶'];
  var KINDS = [['question', 'A question'], ['design', 'Something to approve or do'], ['stop', 'Something broke'], ['clock', 'Nothing is running'], ['goals', 'A goal finished']];
  var macs, order, cur = 'work', only = null, draft, was = '', reopen = false;
  function is(s) { return canvas.state === s; }
  function reset() {
    var all = [true, true, true, true, true];
    macs = {
      work: { own: 'MacBook Pro', nick: 'Work', pic: '💼', agents: 4, goals: 3, use: [42, 61], alerts: all.slice() },
      home: { own: 'Mac Studio', nick: 'Personal', pic: 'photo', agents: 2, goals: 1, use: [12, 34], alerts: [true, true, true, false, false] },
      build: { own: 'Mac mini', nick: 'Build Mac', pic: '🛠️', agents: 6, goals: 2, use: [86, 71], alerts: [true, true, true, true, false] },
      loft: { own: 'Morgan’s 16-inch MacBook Pro (Engineering)', nick: '', pic: '', agents: 0, goals: 0, use: [0, 8], alerts: all.slice() },
      lab: { own: 'MacBook Air', nick: 'Testing', pic: '🧪', agents: 1, goals: 1, use: [23, 40], alerts: [false, false, false, false, false] }
    };
    if (is('one-mac')) { macs.work.nick = ''; macs.work.pic = ''; }
    order = is('one-mac') ? ['work'] : is('five') ? ['work', 'home', 'build', 'loft', 'lab'] : ['work', 'home'];
    cur = is('mac-down') || is('looking') ? 'home' : 'work'; only = null; draft = null;
  }
  function ids() { return order; }
  function many() { return order.length > 1; }
  function name(m) { return macs[m].nick || macs[m].own; }
  function M_own(m) { return macs[m].own; }
  function same(m, t) { return ids().filter(function (o) { return o !== m && t && name(o).toLowerCase() === t.trim().toLowerCase(); })[0]; }
  function alertName(m) { var t = name(m); if (same(m, t)) t = M_own(m); return t.length > 20 ? t.slice(0, 19).trim() + '…' : t; }
  /* Two Macs with one name each say their own as well. */
  function full(m) { return same(m, name(m)) ? name(m) + ' (' + M_own(m) + ')' : name(m); }
  function down(m) { return is('mac-down') && m === 'home'; }
  function looking(m) { return is('looking') && m === 'home'; }
  function agents(m) { var n = macs[m].agents; return n ? n + (n === 1 ? ' agent' : ' agents') + ' working' : 'No agents working'; }
  function doing(m) { return down(m) ? '<span class="bad">Can’t reach it</span>' : looking(m) ? 'Looking for it' : agents(m); }
  function running(m) { var g = macs[m].goals; return agents(m) + (g ? ' on ' + g + (g === 1 ? ' goal' : ' goals') : ''); }
  function pic(p, badge) { return '<span class="pic" aria-hidden="true">' + (p === 'photo' ? PHOTO : p ? p : ic('mac')) + (badge ? '<span class="badge">' + ic('off', 16) + '</span>' : '') + '</span>'; }
  function macPic(m) { return '<span data-tone="failed" style="display:contents">' + pic(macs[m].pic, down(m)) + '</span>'; }
  function btn(t, act, cls, icon) { return '<button class="btn ' + (cls || '') + '" data-act="' + act + '">' + (icon ? ic(icon, 20) : '') + '<span>' + t + '</span></button>'; }
  function put(id, h) { var e = $('[data-screen="' + id + '"]'), y = e.scrollTop; e.innerHTML = h; e.scrollTop = y; canvas.refresh(); }
  function backbar(mid, right) { return '<div class="bar"><button class="barbtn back" data-act="goals" aria-label="Back">' + ic('back') + '</button><span class="mid" aria-hidden="true">' + mid + '</span>' + (right || '<span style="width:44px"></span>') + '</div>'; }
  function find() { return '<div class="grow"></div><div class="finddock"><button class="find" data-act="none" aria-label="Search">' + ic('search') + '</button></div>'; }
  function link(t, act, id, off, aria) { return '<button class="linkbtn" data-act="' + act + '" data-id="' + (id || '') + '"' + (off ? ' aria-disabled="true"' : '') + (aria ? ' aria-label="' + esc(aria) + '"' : '') + '>' + t + '</button>'; }
  function notice(tone, icon, t, l) { return '<div class="notice" data-tone="' + tone + '">' + ic(icon) + '<span>' + t + '</span>' + (l || '') + '</div>'; }

  /* ---- Goals: a stand-in for the tab the sheet opens over ---- */
  function goalsPage() {
    var G = [['Running', 'working', 'work', [['Take refunds from the order page', 'webapp', 'work', 9, 4], ['Quiet hours for every room', 'roon-bridge', 'home', 5, 3], ['Retry a failed card payment', 'billing-api', 'work', 6, 1]]], ['Ready to start', 'idle', 'goals', [['Show the week as a strip of days', 'taskboard', 'home', 4, 0], ['Sign in with a passkey', 'webapp', 'work', 7, 0]]]];
    var h = '<div class="page" data-tone="plain"><header class="bar main"><h1 class="headline">Goals</h1><button class="barbtn pill" data-act="macs" aria-haspopup="dialog" aria-label="' + (many() ? 'Macs, ' + esc(only ? name(only) : 'All Macs') : 'Mac') + '" data-uh="frame.macs">' + ic('mac', 20) + (many() ? '<span class="macname">' + esc(only ? name(only) : 'All Macs') + '</span>' + ic('down', 16) : '') + '</button></header><div class="grow">';
    h += G.map(function (g) {
      var rows = g[3].filter(function (r) { return ids().indexOf(r[2]) >= 0 ? !only || only === r[2] : false; });
      return rows.length ? '<section class="group" data-section="' + g[0] + '"><h2>' + g[0] + ' <span>' + rows.length + '</span></h2><ul>' + rows.map(function (r) { var t = '', i; for (i = 0; i < r[3]; i++) t += '<i class="' + (i < r[4] ? 'd' : i === r[4] && g[1] === 'working' ? 'r' : '') + '"></i>'; return '<li class="goalrow"><button class="row" data-act="none" data-tone="' + g[1] + '">' + ic(g[2]) + '<span><span class="strong">' + r[0] + '</span><span class="meta">' + r[1] + (many() && !only ? ' · ' + esc(full(r[2])) : '') + ' · ' + r[4] + ' of ' + r[3] + '</span><span class="thread inline" aria-hidden="true">' + t + '</span></span><span class="go">' + ic('go', 16) + '</span></button></li>'; }).join('') + '</ul></section>' : '';
    }).join('') || '';
    if (only && ['work', 'home'].indexOf(only) < 0) h += '<div class="body"><p class="meta">No goals on ' + esc(full(only)) + '</p></div>';
    h += '</div><div class="dock tabdock"><div class="tabrow"><nav class="tabs" aria-label="Tabs" data-section="Tabs">' + [['needs', 'Needs me'], ['goals', 'Goals'], ['ideas', 'Ideas']].map(function (t) { return '<button class="tab" data-act="none"' + (t[0] === 'goals' ? ' aria-current="page"' : '') + '>' + ic(t[0]) + '<span>' + t[1] + '</span></button>'; }).join('') + '</nav><button class="find" data-act="none" aria-label="Search">' + ic('search') + '</button><button class="new" data-act="none" aria-label="New">' + ic('plus', 28) + '</button></div></div></div>';
    put('goals', h);
  }

  /* ---- The Macs sheet ---- */
  function hot() {
    var near = ids().filter(function (m) { return !looking(m) && Math.max.apply(null, macs[m].use) >= 80; }), u;
    if (!near.length) return '';
    if (near.length > 1) return near.length + ' Macs are near a Claude limit';
    u = macs[near[0]].use; return (many() ? esc(full(near[0])) + ' has used ' : 'Used ') + (u[0] >= 80 ? u[0] + '% of its 5 hours' : u[1] + '% of its week');
  }
  function macsSheet() {
    var h = '<div data-section="Macs" data-uh="macs.list">', w = hot();
    if (many()) {
      h += '<div role="radiogroup" aria-label="Show work from" data-uh="macs.list.mac"><button data-uh="macs.list.all" class="choice allmacs' + (only ? '' : ' on') + '" role="radio" tabindex="' + (only ? -1 : 0) + '" aria-checked="' + !only + '" data-act="only" data-id="">' + ic('needs') + '<span class="strong">All Macs</span>' + (only ? '' : '<span class="tick">' + ic('tick') + '</span>') + '</button>';
      h += ids().map(function (m) { var on = only === m; return '<div class="macline2" data-uh="macs.list.mac.row"><button class="choice' + (on ? ' on' : '') + '" role="radio" tabindex="' + (on ? 0 : -1) + '" aria-checked="' + on + '" data-act="only" data-id="' + m + '">' + macPic(m) + '<span><span class="strong">' + esc(full(m)) + '</span><span class="meta">' + doing(m) + '</span></span>' + (on ? '<span class="tick">' + ic('tick') + '</span>' : '') + '</button><button class="infobtn" data-act="open" data-id="' + m + '" aria-haspopup="dialog" aria-label="More about ' + esc(full(m)) + '" data-uh="macs.list.mac.row.open">' + ic('more') + '</button></div>'; }).join('') + '</div>';
    } else h += '<button class="choice macrow" data-act="open" aria-haspopup="dialog" aria-label="' + esc(name(ids()[0])) + ', ' + doing(ids()[0]).replace(/<[^>]*>/g, '') + '. More about this Mac" data-id="' + ids()[0] + '" data-uh="macs.list.mac.row">' + macPic(ids()[0]) + '<span><span class="strong">' + esc(full(ids()[0])) + '</span><span class="meta">' + doing(ids()[0]) + '</span></span><span class="go">' + ic('more') + '</span></button>';
    h += '</div><div class="rule"></div><div data-section="Everything else" data-uh="macs.more"><button class="choice" data-act="three" data-uh="macs.more.three">' + ic('gauge') + '<span>Hours, usage and alerts' + (w ? '<span class="meta"><span class="bad">' + w + '</span></span>' : '') + '</span><span class="go">' + ic('go', 16) + '</span></button><button class="choice" data-act="connect" data-uh="macs.more.connect">' + ic('plus') + '<span>Connect ' + (many() ? 'a' : 'another') + ' Mac</span></button></div>';
    openSheet(many() ? 'Macs' : 'Mac', h, 'macs', '', 'macs');
  }

  /* ---- One Mac: takes the Macs sheet's place, and Back returns to it ---- */
  function macSheet(row) {
    var m = cur, M = macs[m], d = down(m), l = looking(m), has = M.nick || M.pic;
    function line(i, t, s, right) { return '<li class="linkrow" data-uh="mac.connection.' + (i === 'wifi' ? 'near' : 'far') + '">' + ic(i) + '<span><span class="strong">' + t + '</span><br><span class="meta">' + s + '</span></span>' + (right || '') + '</li>'; }
    openSheet(full(m), '<div class="macabout" data-section="The Mac" data-uh="mac.head"><span data-uh="mac.head.picture">' + macPic(m) + '</span><div>' + (M.nick ? '<p class="meta" data-uh="mac.head.own">' + esc(M.own) + '</p>' : '') + '<p class="meta" data-uh="mac.head.work">' + (d ? '<span class="bad">Can’t reach it</span> · Last updated 9:12 PM' : l ? (M.nick ? '' : 'Looking for it') : running(m)) + '</p></div></div>' +
      '<ul class="maclines" data-section="Connection" data-uh="mac.connection">' + (l && !M.nick ? '' : line('wifi', 'Same network', d ? 'No answer. It may be asleep or off.' : l ? 'Looking for it' : 'Connected', d ? link('Try again', 'retry') : '')) + line('away', 'Other networks', m === 'home' ? 'Not set up' : 'Ready, through Tailscale', m === 'home' ? link('Set up', 'none') : '') + '</ul><div class="rule"></div>' +
      '<div data-section="Change it" data-uh="mac.actions"><button class="choice" data-act="edit" data-uh="mac.actions.edit">' + ic('pencil') + '<span>' + (has ? 'Name and picture' : 'Name this Mac') + '</span><span class="go">' + ic('go', 16) + '</span></button><button class="choice danger" data-act="leave" data-uh="mac.actions.leave">' + ic('minus') + '<span>Disconnect</span></button></div>', 'macs', 'tomacs', 'mac');
    if (row) $('#layer [data-act="' + row + '"]').focus({ preventScroll: true });
  }

  /* ---- Hours, usage and alerts, for every Mac ---- */
  function skl(w) { return '<span class="skl" style="width:' + w + '"></span>'; }
  function onCount(m) { var n = macs[m].alerts.filter(Boolean).length; return n === 5 ? 'All on' : n ? n + ' of 5 on' : 'All off'; }
  function hoursRow(m) {
    var M = macs[m], one = !many(), title = M.until ? 'Working until ' + M.until : 'Closed until 8:00 AM', fin = !M.until && M.goals ? M.goals + (M.goals === 1 ? ' goal is' : ' goals are') + ' finishing' : '', span = '8:00 AM to 5:00 PM, weekdays', off = down(m);
    if (looking(m)) return '<li class="permac" data-uh="three.hours.mac.row">' + macPic(m) + '<span><span class="strong">' + esc(full(m)) + '</span>' + skl('70%') + '</span></li>';
    var facts = (one ? [] : [title]).concat(fin || [], one ? span : []).map(function (t) { return '<span class="meta">' + t + '</span>'; }).join('');
    return '<li class="permac' + (one ? ' plain' : '') + '" data-uh="three.hours.mac.row">' + (one ? ic('clock') : macPic(m)) + '<span><span class="strong">' + (one ? title : esc(full(m))) + '</span>' + facts + '</span>' + (M.until ? link('Stop now', 'hoursoff', m, off, 'Stop ' + full(m) + ' now') : link('Work tonight', 'hours', m, off, 'Work tonight on ' + full(m))) + '</li>';
  }
  function meter(t, p, at) { var h = p >= 80; return '<div class="meter"' + (h ? ' data-tone="failed"' : '') + '><div class="top"><span class="prose">' + t + '</span><span class="strong' + (h ? ' hot' : '') + '">' + p + '% used</span></div><span class="track" aria-hidden="true"><i style="width:' + p + '%"></i></span><p class="meta">Resets ' + at + '</p></div>'; }
  function usage(m) {
    var u = macs[m].use, h = looking(m) ? skl('100%') + skl('60%') : '<div class="meters">' + meter('5 hours', u[0], many() ? '11:20 PM' : 'at 11:20 PM') + meter('Week', u[1], many() ? 'Fri, 9:00 AM' : 'Friday at 9:00 AM') + '</div>';
    return many() ? '<div class="usemac" data-uh="three.usage.mac.row">' + macPic(m) + '<div><h3 class="strong">' + esc(full(m)) + '</h3>' + h + '</div></div>' : h;
  }
  function switches(m) { return KINDS.map(function (a, i) { return '<button class="opt" role="switch" aria-checked="' + macs[m].alerts[i] + '" data-act="flip" data-id="' + m + ':' + i + '"' + (down(m) ? ' aria-disabled="true"' : '') + '>' + ic(a[0]) + '<span>' + a[1] + '</span><span class="switch"></span></button>'; }).join(''); }
  function three() {
    var d = ids().filter(down)[0];
    put('three', '<div class="page" data-tone="plain">' + backbar('Hours, usage and alerts') + '<div class="field"><h1 class="headline">Hours, usage and alerts</h1></div><div class="body cols"><div class="col">' +
      (is('muted') ? notice('failed', 'phone', 'Notifications are off for Taskboard.', link('Open Settings', 'none')) : '') + (d ? notice('failed', 'off', 'Can’t reach ' + esc(full(d)) + '. Last updated 9:12 PM.', link('Try again', 'retry')) : '') +
      '<section data-section="Work hours" data-uh="three.hours"><h2 data-uh="three.hours.title">Work hours</h2>' + (many() ? '<p class="meta same" data-uh="three.hours.same">8:00 AM to 5:00 PM, weekdays</p>' : '') + '<ul data-uh="three.hours.mac">' + ids().map(hoursRow).join('') + '</ul></section>' +
      '<section data-section="Claude usage" data-uh="three.usage"><h2 data-uh="three.usage.title">Claude usage</h2><div class="usemacs" data-uh="three.usage.mac">' + ids().map(usage).join('') + '</div></section></div><div class="col">' +
      '<section data-section="Alerts" data-uh="three.alerts"><h2 data-uh="three.alerts.title">Alerts</h2>' + (many() ? '<div data-uh="three.alerts.mac">' + ids().map(function (m) { var l = looking(m); return '<button class="permac tap" data-act="alerts" data-id="' + m + '" aria-haspopup="dialog"' + (l ? ' aria-disabled="true"' : '') + ' data-uh="three.alerts.mac.row">' + macPic(m) + '<span><span class="strong">' + esc(full(m)) + '</span><span class="meta">' + (l ? 'Looking for it' : onCount(m)) + '</span></span><span class="go">' + (l ? '' : ic('go', 16)) + '</span></button>'; }).join('') + '</div>' : '<div class="edge">' + switches(ids()[0]) + '</div>') +
      '</section></div></div>' + find() + '</div>');
  }

  function render() { ({ goals: goalsPage, edit: edit, three: three })[canvas.screen](); }
  function focus(sel) { var b = $('[data-screen="' + canvas.screen + '"] ' + sel); if (b) b.focus({ preventScroll: true }); }
  function openSheet(title, inner, from, back, uh) { opener = from.charAt(0) === '[' ? from : '[data-act="' + from + '"]'; layer.innerHTML = '<div class="scrim" data-act="close"></div><div class="sheet" role="dialog" aria-modal="true" aria-label="' + esc(title) + '"' + (uh ? ' data-uh="' + uh + '"' : '') + '><header' + (back ? ' class="withback"' : '') + '>' + (back ? '<button class="barbtn back" data-act="' + back + '" aria-label="Back">' + ic('back') + '</button>' : '') + '<h2 class="title">' + esc(title) + '</h2>' + (from === 'cancel' ? '' : back === 'tomac' ? '' : btn('Close', 'close', 'small')) + '</header>' + inner + '</div>'; layer.hidden = false; $('[data-screen="' + canvas.screen + '"]').inert = true; var first = back ? layer.querySelector('.sheet h2') : layer.querySelector('.sheet button'); first.tabIndex = back ? -1 : 0; first.focus({ preventScroll: true }); canvas.refresh(); }
  function closeSheet() { if (layer.hidden) return; layer.hidden = true; layer.innerHTML = ''; $$('[data-screen]').forEach(function (s) { s.inert = false; }); if (opener) focus(opener); canvas.refresh(); }
  function at(act, id) { return '[data-act="' + act + '"][data-id="' + id + '"]'; }
  var ACTS = {
    none: function () {}, close: closeSheet, macs: macsSheet,
    goals: function () { canvas.navigate('goals', { replace: true }); },
    only: function (b, id) { only = id || null; hap('selection'); closeSheet(); goalsPage(); focus('[data-act="macs"]'); },
    open: function (b, id) { cur = id; draft = null; macSheet(); }, tomacs: function () { macsSheet(); var b = $('#layer ' + at('open', cur)); if (b) b.focus({ preventScroll: true }); }, tomac: function () { macSheet('leave'); },
    three: function () { closeSheet(); canvas.navigate('three'); },
    connect: function () { closeSheet(); canvas.toast('Opens the scanner'); },
    retry: function () { hap('light tap'); canvas.toast('Trying…'); },
    hours: function (b, id) { if (b.getAttribute('aria-disabled')) return; cur = id; openSheet('Work until', ['10:30 PM', '11:30 PM', 'Midnight'].map(function (t) { return '<button class="choice" data-act="until" data-id="' + t + '">' + ic('clock') + '<span>' + t + '</span></button>'; }).join(''), at('hours', id)); },
    until: function (b, t) { var m = cur; macs[m].until = t === 'Midnight' ? 'midnight' : t; closeSheet(); hap('success'); three(); focus(at('hoursoff', m)); },
    hoursoff: function (b, id) { if (b.getAttribute('aria-disabled')) return; delete macs[id].until; hap('success'); three(); focus(at('hours', id)); },
    alerts: function (b, id) { if (b.getAttribute('aria-disabled')) return; openSheet('Alerts from ' + name(id), (down(id) ? '<div class="pad0">' + notice('failed', 'off', 'Can’t reach it, so these can’t change now.') + '</div>' : '') + switches(id), at('alerts', id)); },
    flip: function (b, id) { if (b.getAttribute('aria-disabled')) return; var p = id.split(':'), A = macs[p[0]].alerts; A[p[1]] = !A[p[1]]; b.setAttribute('aria-checked', A[p[1]]); hap('selection'); if (many()) three(); },
    leave: function () { openSheet('Disconnect ' + name(cur) + '?', '<div class="pad"><p class="prose">Its work leaves this iPhone and its alerts stop. To connect again, scan the code on the Mac.</p>' + (down(cur) ? notice('idle', 'off', 'Can’t tell ' + esc(name(cur)) + ' now. Remove this iPhone on the Mac too.') : '') + '<div class="buttons">' + btn('Cancel', 'tomac') + btn('Disconnect', 'gone', 'danger') + '</div></div>', 'macs', 'tomac'); },
    gone: function () { closeSheet(); hap('success'); if (many()) { order = order.filter(function (m) { return m !== cur; }); if (only === cur) only = null; cur = order[0]; goalsPage(); focus('[data-act="macs"]'); } else canvas.toast('Opens the page that connects the first Mac'); },
    edit: function () { draft = null; closeSheet(); canvas.navigate('edit'); },
    pick: function (b, id) { draft.pic = id; hap('selection'); redraw(); focus('[aria-checked="true"]'); },
    photo: function () { draft.photo = true; draft.pic = 'photo'; hap('selection'); redraw(); canvas.toast('iOS photo picker, then a square crop'); },
    emoji: function () { openSheet('Another emoji', '<div class="pad"><p class="meta">On the phone, this is iOS’s emoji keyboard.</p><div class="pics">' + MORE.map(function (e) { return '<button data-act="takeemoji" data-id="' + e + '" aria-label="' + e + '">' + pic(e) + '</button>'; }).join('') + '</div></div>', 'emoji'); },
    takeemoji: function (b, id) { draft.pic = id; closeSheet(); hap('selection'); redraw(); },
    save: function () { macs[cur].nick = draft.nick.trim(); macs[cur].pic = draft.pic; draft = null; hap('success'); reopen = true; canvas.navigate('goals', { replace: true }); },
    cancel: function () { if (changed()) openSheet('Discard changes?', '<div class="pad"><div class="buttons">' + btn('Keep editing', 'close', '') + btn('Discard', 'discard', 'danger') + '</div></div>', 'cancel'); else ACTS.discard(); },
    discard: function () { closeSheet(); draft = null; reopen = true; canvas.navigate('goals', { replace: true }); }
  };
  canvas.root.addEventListener('click', function (e) { var t = e.target.closest('[data-act]'); if (t) ACTS[t.getAttribute('data-act')](t, t.getAttribute('data-id')); });
  canvas.root.addEventListener('input', function (e) { if (e.target.matches('[data-nick]')) { draft.nick = e.target.value; tell(); } });
  canvas.root.addEventListener('keydown', function (e) { if (e.key === 'Escape' && !layer.hidden) { e.stopPropagation(); closeSheet(); } });
  function radios() { return $$('#layer [role="radio"]'); }
  canvas.root.addEventListener('keydown', function (e) { var L = [].slice.call(radios()), i = L.indexOf(e.target), k = { ArrowDown: 1, ArrowUp: -1 }[e.key]; if (i < 0 || !k) return; e.preventDefault(); L[(i + k + L.length) % L.length].focus(); });
  canvas.root.addEventListener('scroll', function (e) { var p = e.target.querySelector && e.target.querySelector('.page'); if (p) p.classList.toggle('scrolled', e.target.scrollTop > 60); }, true);
  canvas.onNavigate(function (n) { closeSheet(); render(); if (n.from === 'goals') $('[data-screen="' + canvas.screen + '"]').scrollTop = 0; if (n.from && n.from !== n.screen) setTimeout(function () { if (reopen) { reopen = false; return macSheet('edit'); } if (canvas.screen === 'goals') return focus('[data-act="macs"]'); var h = $('[data-screen="' + canvas.screen + '"] h1'); if (h) { h.tabIndex = -1; h.focus({ preventScroll: true }); } }, 60); });
  canvas.onState(function (s) { if (was === s) return; was = s; reset(); closeSheet(); render(); });
  reset(); was = canvas.state; render();
};

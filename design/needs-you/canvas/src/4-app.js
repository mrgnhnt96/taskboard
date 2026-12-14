var IC = {
  chev: '<svg class="i" viewBox="0 0 16 16"><path d="m4 6 4 4 4-4"/></svg>',
  car: '<svg class="i car" viewBox="0 0 16 16"><path d="m4 6 4 4 4-4"/></svg>',
  more: '<svg class="i" viewBox="0 0 16 16"><circle cx="3.5" cy="8" r=".9" fill="currentColor"/><circle cx="8" cy="8" r=".9" fill="currentColor"/><circle cx="12.5" cy="8" r=".9" fill="currentColor"/></svg>',
  term: '<svg class="i" viewBox="0 0 16 16"><rect x="1.75" y="2.75" width="12.5" height="10.5" rx="2"/><path d="m4.5 6.5 2 1.5-2 1.5M8 10h3"/></svg>',
  done: '<svg class="i" viewBox="0 0 20 20"><circle cx="10" cy="10" r="8"/><path d="m6.5 10 2.5 2.5 4.5-5"/></svg>',
  next: '<svg class="i" viewBox="0 0 16 16"><path d="m6 4 4 4-4 4"/></svg>',
  send: '<svg class="i" viewBox="0 0 16 16"><path d="M3 8h9.5M8.5 4l4 4-4 4"/></svg>'
};
function esc(s) { return String(s).replace(/&/g, '&amp;').replace(/</g, '&lt;').replace(/>/g, '&gt;').replace(/"/g, '&quot;'); }
function slug(s) { return String(s).toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-|-$/g, ''); }

function setup(canvas) {
  var $ = function (s) { return canvas.$(s); };
  var $$ = function (s) { return Array.prototype.slice.call(canvas.$$(s)); };
  var app = $('#app'), main = $('#main'), rest = $('#rest'), menu = $('#menu');
  var down = false, filter = 'all', undoFn = null, toastTimer = 0;

  /* ── one question card ── */
  function choiceRow(o, n, kind, qi, first) {
    var role = kind === 'multi' ? ' role="checkbox" aria-checked="false"' : kind === 'pick' ? ' role="radio" aria-checked="false"' : '';
    var cls = 'choice' + (kind === 'multi' ? ' multi' : '') + (kind === 'pick' ? ' multi pick' : '');
    return '<button class="' + cls + '"' + role + ' tabindex="' + (n === 1 || (kind === 'pick' && first) ? 0 : -1) + '"' + (kind === 'one' ? ' title="Send this answer (' + n + ')"' : '') + ' data-n="' + n + '" data-q="' + (qi || 0) + '" data-uh-label="' + esc(o.l) + '">' +
      '<span class="k" aria-hidden="true">' + n + '</span><span class="l">' + esc(o.l) + '</span>' +
      (o.d ? '<span class="d">' + esc(o.d) + '</span>' : '') + (kind === 'one' ? '<span class="go" aria-hidden="true">' + IC.send + '</span>' : '') + '</button>';
  }
  function card(key, inGoal) {
    var a = ASKS[key], body = '', n = 0, picker = !!(a.multi || a.questions);
    (a.text || []).forEach(function (p) { body += '<p class="ask">' + esc(p) + '</p>'; });
    if (a.questions) {
      a.questions.forEach(function (q, qi) {
        body += '<p class="qq" id="q-' + a.id + '-' + qi + '">' + esc(q.q) + '</p><div class="choices" role="radiogroup" aria-labelledby="q-' + a.id + '-' + qi + '">';
        q.options.forEach(function (o, oi) { n++; body += choiceRow(o, n, 'pick', qi, oi === 0); });
        body += '</div>';
      });
    } else if (a.options) {
      body += '<div class="choices" role="group" aria-label="Answers for ' + a.id + '">';
      a.options.forEach(function (o, i) { body += choiceRow(o, i + 1, a.multi ? 'multi' : 'one'); });
      body += '</div>';
    }
    var hasOpts = !!(a.options || a.questions);
    var term = hasOpts ? '' : '<button class="btn primary" data-act="term">' + IC.term + esc(a.act) + '</button>';
    var why = a.questions ? '0 of ' + a.questions.length + ' answered' : 'None picked';
    var foot = picker ? '<button class="btn primary" data-act="send" aria-disabled="true" aria-describedby="w-' + a.id + '">Send</button><span class="why" id="w-' + a.id + '">' + why + '</span>' : term;
    var hterm = hasOpts ? '<button class="ib hov" data-act="term" aria-label="' + esc(a.act) + ' for ' + a.id + '" title="' + esc(a.act) + ' (T)">' + IC.term + '</button>' : '';
    var above = inGoal ? '' : '<div class="above">' + esc(a.project) + (a.goal ? ' · <span class="g">' + esc(a.goal) + '</span>' : '') + '</div>';
    var peek = (a.text ? a.text[0] : a.questions.map(function (q) { return q.q; }).join(' '));
    return '<article class="q" data-item data-kind="ask" data-id="' + a.id + '" data-key="' + key + '" data-project="' + esc(a.project) + '" data-goal="' + esc(a.goal || '') + '" tabindex="-1" aria-labelledby="t-' + a.id + '" data-uh="needs-you.queue.agents-waiting.row">' +
      '<div class="qh"><button class="fold" aria-expanded="true" aria-label="Fold ' + a.id + '" title="Fold (←)">' + IC.chev + '</button>' +
      '<div class="words">' + above + '<a class="title" id="t-' + a.id + '" data-act="open" title="Open ' + a.id + ' (Enter)">' + esc(a.title) + '</a><div class="peek">' + esc(peek) + '</div></div>' +
      '<div class="tail"><span class="age num' + (a.old ? ' old' : '') + '" title="Waiting since ' + esc(a.since) + '">' + a.age + '</span>' +
      hterm + '<button class="btn ghost hov" data-menu="later" aria-haspopup="menu" aria-expanded="false" title="Later (L)">Later' + IC.car + '</button>' +
      '<button class="ib" data-menu="more" aria-haspopup="menu" aria-expanded="false" aria-label="More for ' + a.id + '" title="More (Shift F10)">' + IC.more + '</button></div></div>' +
      '<div class="qb">' + body + (foot ? '<div class="qfoot">' + foot + '</div>' : '') + '</div></article>';
  }

  /* ── a row in Decide, Your to-dos or Stopped ── */
  function rowBody(r) {
    if (r.body === 'design') return '<div class="rb"><p>The design is attached to the task. Approve it to start the build, or send it back with what to change.</p>' +
      '<textarea class="note" aria-label="Note for the designer" placeholder="Note for the designer"></textarea>' +
      '<div class="qfoot"><button class="btn primary" data-act="done">Approve with notes</button><button class="btn" data-act="done">Request changes</button></div></div>';
    if (r.body === 'alert') return '<div class="rb"><p>Tickets stopped moving at 2:14 PM. Jira refused the saved token (401), so merged PRs aren’t moving their tickets.</p>' +
      '<p class="help">Sign in again from Settings › Jira; the board retries every queued move after.</p>' +
      '<div class="qfoot"><button class="btn" data-act="open">Sign in to Jira…</button></div></div>';
    if (r.body === 'note') return '<div class="rb"><label class="lbl" for="n-' + r.id + '">Note for the agents</label>' +
      '<textarea class="note" id="n-' + r.id + '" placeholder="What you did, or what they should know"></textarea>' +
      '<div class="qfoot"><button class="btn primary" data-act="done">Send</button><button class="btn ghost" data-act="cancel">Cancel</button></div></div>';
    return '';
  }
  var ANCH = { decide: 'decide', todo: 'your-to-dos', stopped: 'stopped' };
  function row(r, kid, g) {
    var id = r.id || r.goal, hasBody = !!(r.body || r.kids);
    var fold = hasBody ? '<button class="fold" aria-expanded="false" aria-label="Open ' + esc(id) + '">' + IC.chev + '</button>' : '<span></span>';
    var tone = { needs: 'var(--warn)', review: 'var(--goal)', fail: 'var(--down)', done: 'var(--up)', quiet: 'var(--faint)' }[r.tone];
    var above = kid || r.isGoal ? '' : '<div class="above">' + esc(r.project) + (r.goal ? ' · <span class="g">' + esc(r.goal) + '</span>' : '') + '</div>';
    var title = r.isGoal ? '<a class="title" data-act="open">' + esc(r.goal) + '</a>' : '<a class="title" data-act="open">' + esc(r.title) + '</a>';
    var btns = (r.btns || [r.btn]).map(function (b, i) { return '<button class="btn" data-act="done">' + esc(b) + '</button>'; }).join('');
    var later = r.isGoal ? '' : '<button class="btn ghost hov" data-menu="later" aria-haspopup="menu" aria-expanded="false" title="Later (L)">Later' + IC.car + '</button>';
    var h = '<li class="row' + (kid ? ' kid' : '') + (r.isGoal ? ' goalrow' : '') + '" data-item data-kind="' + (r.human ? 'human' : r.issue ? 'issue' : r.stopped ? 'stopped' : r.alert ? 'alert' : r.isGoal ? 'goal' : 'design') + '" data-id="' + esc(id) + '" data-project="' + esc(r.project || '') + '" data-goal="' + esc(r.goal || '') + '" tabindex="-1" data-uh="needs-you.queue.' + ANCH[g] + '.row">' +
      '<div class="rh">' + fold + '<span class="mk glyph' + (r.isGoal ? ' sq' : '') + '" style="background:' + tone + '"></span>' +
      '<div class="words">' + above + title + '</div>' +
      '<div class="meta"><span class="tag t-' + r.tone + '">' + esc(r.tag) + '</span>' + (r.holds ? '<span class="holds">' + esc(r.holds) + '</span>' : '') + '<span class="when num">' + r.age + '</span></div>' +
      '<div class="acts">' + btns + later + '<button class="ib" data-menu="more" aria-haspopup="menu" aria-expanded="false" aria-label="More for ' + esc(id) + '">' + IC.more + '</button><span class="age num">' + r.age + '</span></div></div>';
    if (r.kids) h += '<div class="rb kids"><ul>' + r.kids.map(function (k) { k.project = r.project; k.goal = r.goal; return row(k, true, g); }).join('') + '</ul></div>';
    else h += rowBody(r);
    return h + '</li>';
  }

  function handledRow(x) {
    return '<li data-uh="needs-you.quiet-lists.handled.row"><span class="ref">' + x.id + '</span><span class="t">' + esc(x.title) + '<span class="sub">' + esc(x.what) + '</span></span><button class="btn ghost" data-act="pull" aria-label="Pull back ' + x.id + '">Pull back</button></li>';
  }

  /* ── the page per state ── */
  function render(state) {
    down = state === 'down';
    var setKey = state === 'default' || state === 'down' ? 'many' : state;
    var h = '';
    if (state === 'loading') {
      h = '<section class="grp" data-uh="needs-you.queue.agents-waiting"><h2>Agents waiting</h2><div class="qlist" aria-busy="true">' + [1, 2, 3].map(function () {
        return '<div class="sk"><i style="width:30%"></i><i style="width:70%"></i><i style="width:90%"></i><i style="width:60%"></i></div>'; }).join('') + '</div></section>';
    } else if (state === 'empty') {
      h = '<div class="clear" data-uh="needs-you.queue.empty">' + IC.done + '<span>No agents are waiting on you. 6 are working.</span></div>';
    } else {
      var items = SETS[setKey], qs = '';
      items.forEach(function (it) {
        if (it.a) { qs += card(it.a); return; }
        qs += '<div class="goalq" data-goalq data-project="' + esc(it.project) + '"><div class="gh"><span class="mk"></span><b>' + esc(it.goal) + '</b><span>' + esc(it.project) + '</span><span class="n num" data-kidcount>' + it.kids.length + ' waiting</span></div><div class="kids">' +
          it.kids.map(function (k) { return card(k, true); }).join('') + '</div></div>';
      });
      h = '<section class="grp" aria-labelledby="g-ask" data-uh="needs-you.queue.agents-waiting"><h2 id="g-ask"><span class="mk"></span>Agents waiting <span class="n num" data-count="ask"></span></h2><div class="qlist">' + qs + '</div></section>';
    }
    var h2 = '';
    (GROUPS_IN[setKey] || (state === 'loading' ? [] : [])).forEach(function (g) {
      var G = GROUPS[g];
      var rows = setKey === 'one' ? G.rows.slice(0, 1) : G.rows;
      h2 += '<section class="grp" aria-labelledby="g-' + g + '" data-uh="needs-you.queue.' + ANCH[g] + '"><h2 id="g-' + g + '">' + G.title + ' <span class="n num">' + rows.length + '</span></h2><ul class="rows">' + rows.map(function (r) { return row(r, false, g); }).join('') + '</ul></section>';
    });
    $('#m-asks').innerHTML = h; $('#m-rows').innerHTML = h2;

    $('#today').innerHTML = TODAY.map(function (t) {
      return '<div class="st" data-uh="needs-you.today.' + slug(t.k) + '"><dt>' + t.k + '</dt><dd class="num">' + (state === 'loading' ? '—' : t.v) + '</dd></div>'; }).join('');

    var r = '';
    if (state !== 'loading') {
      var ideas = setKey === 'one' ? IDEAS.slice(0, 1) : IDEAS;
      r += '<section class="quiet" aria-labelledby="g-ideas" data-uh="needs-you.quiet-lists.ideas"><h2 id="g-ideas">Ideas waiting <span class="n num">' + ideas.length + '</span></h2><ul class="ql ideas">' +
        ideas.map(function (i) { return '<li data-uh="needs-you.quiet-lists.ideas.row" data-item data-kind="idea" data-id="' + i.id + '" tabindex="-1"><span class="pill' + (i.tone === 'Ready' ? ' go' : '') + '">' + i.tone + '</span><span class="ref">' + i.id + '</span><a class="t" data-act="open" title="' + esc(i.title) + '">' + esc(i.title) + '</a><span class="w num">' + i.age + '</span></li>'; }).join('') + '</ul></section>';
      r += '<section class="quiet" data-uh="needs-you.quiet-lists.later"><button class="fold-line" aria-expanded="false" aria-controls="later-l" data-fold="later-l">' + IC.chev + 'Later <span class="n num" data-count="later">' + LATER.length + '</span><span class="when">· next back at 6:00 PM</span></button><ul class="ql" id="later-l" hidden>' +
        LATER.map(function (l) { return '<li data-uh="needs-you.quiet-lists.later.row"><span class="ref">' + l.id + '</span><a class="t" data-act="open">' + esc(l.title) + '</a><span class="w">' + esc(l.when) + '</span></li>'; }).join('') + '</ul></section>';
      r += '<section class="quiet" data-uh="needs-you.quiet-lists.handled"><button class="fold-line" aria-expanded="false" aria-controls="handled-l" data-fold="handled-l">' + IC.chev + 'Handled for you <span class="n num">' + HANDLED.length + '</span></button><ul class="ql" id="handled-l" hidden>' +
        HANDLED.slice(0, 6).map(handledRow).join('') +
        '<li><button class="btn ghost" data-act="moreh" data-uh="needs-you.quiet-lists.show-more">Show 6 more</button></li></ul></section>';
    }
    rest.innerHTML = r;

    // in the many state, two of the goal's questions start folded and its found issues start open
    $$('.q').forEach(function (q, i) { if (setKey === 'many' && q.closest('.goalq') && i > 4) fold(q, false); });
    if (setKey === 'many') { var gr = $('[data-uh="needs-you.queue.decide"] .goalrow'); if (gr) fold(gr, true); }
    $$('[data-item]').forEach(function (el) { if (down) el.querySelectorAll('.choice, [data-act="send"], [data-act="done"], [data-menu="later"]').forEach(function (b) { b.setAttribute('aria-disabled', 'true'); b.title = 'Waits until the board is back'; }); });
    $('#filter').hidden = setKey === 'one';
    applyFilter();
    counts();
    var first = $('[data-item]');
    if (first) setCur(first, false);
    canvas.refresh();
  }

  function counts() {
    var n = $$('.q').filter(function (q) { return !q.hidden && !q.dataset.gone; }).length;
    var all = $$('.q').filter(function (q) { return !q.dataset.gone; }).length;
    var everything = all + $$('.rows > .row').filter(function (r) { return !r.dataset.gone; }).length;
    var c = $('[data-count="ask"]'); if (c) c.textContent = n;
    $$('[data-goalq]').forEach(function (g) {
      var k = g.querySelectorAll('.q:not([hidden])').length; g.hidden = k === 0 || g.dataset.filtered === '1';
      g.querySelector('[data-kidcount]').textContent = k + ' waiting';
    });
    var st = canvas.state;
    var words = all === 1 ? ' agent waiting' : ' agents waiting';
    $('#sub').textContent = st === 'loading' ? 'Loading…' : !all ? 'No agents waiting' : filter !== 'all' ? n + ' of ' + all + words : all + words;
    $('#nav-count').textContent = st === 'loading' ? '' : everything || '';
  }

  /* ── fold ── */
  function fold(el, open) {
    var b = el.querySelector('.fold');
    if (!b) return;
    if (open === undefined) open = b.getAttribute('aria-expanded') !== 'true';
    b.setAttribute('aria-expanded', open ? 'true' : 'false');
    var id = el.dataset.id;
    b.setAttribute('aria-label', (el.classList.contains('q') ? (open ? 'Fold ' : 'Unfold ') : (open ? 'Close ' : 'Open ')) + id);
    el.classList.toggle('shut', el.classList.contains('q') && !open);
    el.classList.toggle('open', !el.classList.contains('q') && open);
    canvas.refresh();
  }

  /* ── cursor: ↑ ↓ move, Enter opens, ← → fold, 1–9 answer ── */
  var cur = null;
  function items() { return $$('[data-item]').filter(function (e) { return e.offsetParent !== null; }); }
  function setCur(el, focus) {
    if (cur) { cur.classList.remove('cur'); cur.tabIndex = -1; }
    cur = el; if (!el) return;
    el.classList.add('cur'); el.tabIndex = 0;
    if (focus !== false) { el.focus({ preventScroll: true }); el.scrollIntoView({ block: 'nearest' }); }
  }
  canvas.root.addEventListener('focusin', function (e) {
    var it = e.target.closest && e.target.closest('[data-item]');
    if (e.target.classList && e.target.classList.contains('choice')) {
      e.target.parentNode.querySelectorAll('.choice').forEach(function (c) { c.tabIndex = c === e.target ? 0 : -1; });
    }
    if (it && it !== cur && !menu.contains(e.target)) { if (cur) { cur.classList.remove('cur'); cur.tabIndex = -1; } cur = it; it.classList.add('cur'); it.tabIndex = 0; }
  });
  canvas.root.addEventListener('keydown', function (e) {
    if (!menu.hidden) return menuKey(e);
    var t = e.target;
    if (e.key === 'z' && (e.metaKey || e.ctrlKey) && !e.shiftKey && undoFn && t.tagName !== 'TEXTAREA') { e.preventDefault(); var f0 = undoFn; hideToast(); f0(); return; }
    if (t.tagName === 'TEXTAREA' || t.tagName === 'INPUT') { if (e.key === 'Escape') { t.blur(); cur && cur.focus(); } return; }
    if (!cur || !cur.contains(t) && t !== cur) { if (!t.closest || !t.closest('.page')) return; }
    var list = items(), i = list.indexOf(cur);
    if (e.key === 'ArrowDown' || e.key === 'ArrowUp') {
      if (t.closest('.choices') && t.classList.contains('choice')) {
        var cs = Array.prototype.slice.call(t.parentNode.querySelectorAll('.choice')), ci = cs.indexOf(t);
        e.preventDefault();
        cs[(ci + (e.key === 'ArrowDown' ? 1 : -1) + cs.length) % cs.length].focus(); return;
      }
      e.preventDefault(); setCur(list[Math.max(0, Math.min(list.length - 1, i + (e.key === 'ArrowDown' ? 1 : -1)))]);
    } else if (e.key === 'ArrowLeft' && (t === cur)) { e.preventDefault(); fold(cur, false); }
    else if (e.key === 'ArrowRight' && (t === cur)) { e.preventDefault(); fold(cur, true); }
    else if (e.key === 'Enter' && t === cur) { e.preventDefault(); open(cur); }
    else if (/^[1-9]$/.test(e.key) && cur && cur.classList.contains('q') && !cur.classList.contains('shut')) {
      var c = cur.querySelector('.choice[data-n="' + e.key + '"]');
      if (c) { e.preventDefault(); c.focus(); c.click(); }
    } else if ((e.key === 'l' || e.key === 'L') && !e.metaKey && !e.ctrlKey && cur) {
      var lb = cur.querySelector('[data-menu="later"]'); if (lb) { e.preventDefault(); openMenu(lb, 'later'); }
    } else if ((e.key === 't' || e.key === 'T') && !e.metaKey && !e.ctrlKey && cur) {
      var tb = cur.querySelector('[data-act="term"]'); if (tb) { e.preventDefault(); tb.click(); }
    } else if ((e.key === 'F10' && e.shiftKey) || e.key === 'ContextMenu') {
      e.preventDefault(); var m = cur.querySelector('[data-menu="more"]'); if (m) openMenu(m, 'more');
    }
  });

  function open(el) { toast('Opens ' + el.dataset.id + ' in the task panel', false); }

  /* ── answering ── */
  function answer(q, words) {
    if (down) return;
    q.querySelectorAll('.choice, .btn').forEach(function (b) { b.setAttribute('aria-disabled', 'true'); });
    var list = items(), next = list[list.indexOf(q) + 1];
    setTimeout(function () {
      q.hidden = true; q.dataset.gone = '1'; counts();
      if (next) setCur(next);
      toast('Answered ' + q.dataset.id + ': ' + words, function () {
        q.hidden = false; delete q.dataset.gone;
        q.querySelectorAll('.choice, .btn').forEach(function (b) { b.removeAttribute('aria-disabled'); });
        q.querySelectorAll('.sending').forEach(function (b) { b.classList.remove('sending'); });
        var s = q.querySelector('[data-act="send"]'); if (s) syncSend(q);
        counts(); setCur(q);
      });
    }, 700);
  }
  function syncSend(q) {
    var s = q.querySelector('[data-act="send"]'), groups = {}, ok;
    q.querySelectorAll('.choice').forEach(function (c) { groups[c.dataset.q] = groups[c.dataset.q] || c.getAttribute('aria-checked') === 'true'; });
    ok = Object.keys(groups).every(function (k) { return groups[k]; });
    var n = q.querySelectorAll('.choice[aria-checked="true"]').length;
    s.textContent = n > 1 && !q.querySelector('.pick') ? 'Send ' + n : 'Send';
    if (ok && !down) s.removeAttribute('aria-disabled'); else s.setAttribute('aria-disabled', 'true');
    var w = q.querySelector('.why'), qs = Object.keys(groups), got = qs.filter(function (k) { return groups[k]; }).length;
    w.textContent = down ? 'Waits until the board is back' : ok ? '' : qs.length > 1 ? got + ' of ' + qs.length + ' answered' : 'None picked';
  }

  canvas.root.addEventListener('click', function (e) {
    var t = e.target.closest('button, a, [data-fold]');
    if (!t || t.getAttribute('aria-disabled') === 'true') return;
    if (menu.contains(t)) return;
    var it = t.closest('[data-item]');
    if (t.classList.contains('fold') && it) { fold(it); return; }
    if (t.dataset.fold) { var l = $('#' + t.dataset.fold), o = l.hidden; l.hidden = !o; t.setAttribute('aria-expanded', String(o)); canvas.refresh(); return; }
    if (t.dataset.menu) { openMenu(t, t.dataset.menu); return; }
    if (t.id === 'filter') { openMenu(t, 'filter'); return; }
    if (t.id === 'talk') { toast('Opens a terminal to talk about what’s waiting', false); return; }
    if (t.id === 'retry') { canvas.setState('default'); toast('The board is back', false); return; }
    if (t.id === 'undo') { var f = undoFn; hideToast(); if (f) f(); return; }
    if (t.classList.contains('choice')) {
      var q = t.closest('.q');
      if (t.getAttribute('role') === 'checkbox') { t.setAttribute('aria-checked', String(t.getAttribute('aria-checked') !== 'true')); syncSend(q); return; }
      if (t.getAttribute('role') === 'radio') {
        q.querySelectorAll('.choice[data-q="' + t.dataset.q + '"]').forEach(function (c) { c.setAttribute('aria-checked', String(c === t)); });
        syncSend(q); return;
      }
      t.classList.add('sending'); answer(q, t.dataset.uhLabel); return;
    }
    var act = t.dataset.act;
    if (act === 'send') {
      var qq = t.closest('.q'), w = Array.prototype.map.call(qq.querySelectorAll('.choice[aria-checked="true"]'), function (c) { return c.dataset.uhLabel; }).join(', ');
      t.textContent = 'Sending…'; answer(qq, w); return;
    }
    if (act === 'term') { toast(/Open terminal/.test(t.textContent + (t.title || '')) ? 'Shows the agent’s terminal for ' + it.dataset.id : 'Opens a new terminal on ' + it.dataset.id + ' with its question', false); return; }
    if (act === 'open') { open(it || t.closest('li') || t); return; }
    if (act === 'cancel') { fold(it, false); return; }
    if (act === 'done' && it) { gone(it, t.textContent.trim() + ': ' + it.dataset.id); return; }
    if (act === 'pull') { var li = t.closest('li'); li.hidden = true; toast('Pulled back ' + li.querySelector('.ref').textContent + ' into Needs you', function () { li.hidden = false; }); return; }
    if (act === 'moreh') { var ul = t.closest('ul'), li2 = t.closest('li'); HANDLED.slice(6).forEach(function (x) { var tmp = document.createElement('ul'); tmp.innerHTML = handledRow(x); ul.insertBefore(tmp.firstChild, li2); }); li2.remove(); var fb = ul.children[6] && ul.children[6].querySelector('button'); if (fb) fb.focus(); canvas.refresh(); return; }
  });
  canvas.root.addEventListener('contextmenu', function (e) {
    var it = e.target.closest && e.target.closest('[data-item]');
    if (!it) return;
    var m = it.querySelector('[data-menu="more"]'); if (!m) return;
    e.preventDefault(); setCur(it); openMenu(m, 'more', e);
  });

  function gone(it, words) {
    var list = items(), next = list[list.indexOf(it) + 1];
    it.hidden = true; it.dataset.gone = '1'; counts(); if (next) setCur(next);
    toast(words, function () { it.hidden = false; delete it.dataset.gone; counts(); setCur(it); });
  }

  /* ── menus: Later, More, After a goal, project filter ── */
  var menuFrom = null;
  var LATER_OPTS = [['1 hour', 'later'], ['3 hours', 'later'], ['Tomorrow', 'later'], ['Until I’m back', 'later'], ['-'], ['After a goal', 'sub']];
  function moreItems(it) {
    var k = it.dataset.kind, g = it.dataset.goal, out = [];
    if (k === 'ask') { var tt = it.querySelector('[data-act="term"]'); out.push([tt.title ? tt.title.replace(/ \(T\)$/, '') : tt.textContent.trim(), 'term', 'T']); }
    if (k !== 'goal') out.push(['Later', 'latersub', 'L']);
    if (k === 'human') out.push(['Can’t do this…', 'note'], ['Waiting on someone', 'wait'], ['Don’t wait for me', 'x'], ['Not needed…', 'note']);
    if (k === 'issue') out.push(['Create ticket', 'x'], ['Finish the goal without it', 'x']);
    if (k === 'stopped') out.push(['Mark done', 'x'], ['Cancel task', 'x']);
    if (k !== 'goal') out.push(['-'], ['Open ' + (k === 'issue' ? 'issue' : 'task'), 'open', 'Enter'], ['Talk it over', 'x'], ['Dismiss', 'dismiss']);
    else out.push(['Talk it over', 'x']);
    if (g) out.push(['-'], ['Open goal', 'x'], ['Pause goal', 'x'], ['Set goal aside', 'x']);
    if (out[0] && out[0][0] === '-') out.shift();
    return out;
  }
  function fill(list, head) {
    menu.innerHTML = (head ? '<div class="mh">' + esc(head) + '</div>' : '') + list.map(function (x) {
      if (x[0] === '-') return '<hr>';
      var sub = x[1] === 'sub' || x[1] === 'wait' || x[1] === 'latersub';
      return '<button role="menuitem" tabindex="-1" data-do="' + esc(x[1]) + '"' + (sub ? ' aria-haspopup="menu"' : '') + '>' + esc(x[0]) + (x[2] ? '<span class="s">' + esc(x[2]) + '</span>' : '') + (sub ? '<span class="s">' + IC.next + '</span>' : '') + '</button>';
    }).join('');
  }
  function place(anchor, ev) {
    var ar = app.getBoundingClientRect(), s = ar.width / app.offsetWidth;
    menu.hidden = false;
    var r = anchor.getBoundingClientRect(), mw = menu.offsetWidth, mh = menu.offsetHeight;
    var x = ev ? (ev.clientX - ar.left) / s : (r.right - ar.left) / s - mw;
    var y = ev ? (ev.clientY - ar.top) / s : (r.bottom - ar.top) / s + 4;
    if (y + mh > app.offsetHeight - 8) y = Math.max(8, (ev ? y : (r.top - ar.top) / s - 4) - mh);
    menu.style.left = Math.max(8, Math.min(x, app.offsetWidth - mw - 8)) + 'px';
    menu.style.top = y + 'px';
  }
  function openMenu(anchor, kind, ev) {
    if (menuFrom === anchor && !menu.hidden && !ev) { closeMenu(); return; }
    closeMenu(true);
    menuFrom = anchor; anchor.setAttribute('aria-expanded', 'true');
    var it = anchor.closest('[data-item]');
    menu.dataset.kind = kind; menu.dataset.id = it ? it.dataset.id : '';
    if (kind === 'later') fill(LATER_OPTS);
    else if (kind === 'more') fill(moreItems(it));
    else if (kind === 'filter') fill([['All projects', 'f:all'], ['taskboard', 'f:taskboard'], ['taskboard-mobile', 'f:taskboard-mobile'], ['roon-bridge', 'f:roon-bridge'], ['midna', 'f:midna']].map(function (x) { return [x[0], x[1], x[1] === 'f:' + filter ? '✓' : '']; }));
    menu.setAttribute('aria-label', kind === 'later' ? 'Later' : kind === 'more' ? 'More for ' + menu.dataset.id : 'Project');
    place(anchor, ev);
    var f = menu.querySelector('button'); if (f) f.focus();
    canvas.refresh();
  }
  function closeMenu(quiet) {
    if (menu.hidden) return;
    menu.hidden = true;
    if (menuFrom) { menuFrom.setAttribute('aria-expanded', 'false'); if (!quiet) menuFrom.focus(); }
    menuFrom = null; canvas.refresh();
  }
  function menuKey(e) {
    var bs = Array.prototype.slice.call(menu.querySelectorAll('button')), i = bs.indexOf(e.target);
    if (e.key === 'Escape') { e.preventDefault(); closeMenu(); }
    else if (e.key === 'ArrowDown') { e.preventDefault(); bs[(i + 1) % bs.length].focus(); }
    else if (e.key === 'ArrowUp') { e.preventDefault(); bs[(i - 1 + bs.length) % bs.length].focus(); }
    else if (e.key === 'ArrowRight' && e.target.dataset && /^(sub|wait|latersub)$/.test(e.target.dataset.do)) { e.preventDefault(); e.target.click(); }
    else if (e.key === 'ArrowLeft' && menu.dataset.sub) { e.preventDefault(); var a = menuFrom; closeMenu(true); openMenu(a, menu.dataset.kind); }
    else if (e.key === 'Tab') { closeMenu(); }
  }
  menu.addEventListener('click', function (e) {
    var b = e.target.closest('button'); if (!b) return;
    var d = b.dataset.do, it = menuFrom && menuFrom.closest('[data-item]'), anchor = menuFrom;
    if (d === 'sub' || d === 'wait' || d === 'latersub') {
      menu.dataset.sub = '1';
      if (d === 'latersub') fill(LATER_OPTS.concat([['-'], ['Back', 'back', '←']]), 'Later');
      else if (d === 'sub') fill(GOALS.map(function (g) { return ['When ' + g[0] + ' finishes', 'goal:' + g[0], g[1]]; }).concat([['-'], ['Back', 'back', '←']]), 'After a goal');
      else fill([['Tomorrow', 'w'], ['Next week', 'w'], ['2 weeks', 'w'], ['1 month', 'w'], ['-'], ['Back', 'back', '←']], 'Waiting on someone until');
      place(anchor); menu.querySelector('button').focus(); canvas.refresh(); return;
    }
    delete menu.dataset.sub;
    if (d === 'back') { closeMenu(true); openMenu(anchor, menu.dataset.kind); return; }
    closeMenu();
    if (d.indexOf('f:') === 0) { filter = d.slice(2); $('#filter-name').textContent = filter === 'all' ? 'All projects' : filter; applyFilter(); return; }
    if (!it) return;
    if (d === 'open') { open(it); return; }
    if (d === 'term') { it.querySelector('[data-act="term"]').click(); return; }
    if (d === 'note') { fold(it, true); var ta = it.querySelector('textarea'); if (ta) ta.focus(); return; }
    if (d === 'later' || d.indexOf('goal:') === 0 || d === 'w') {
      var c = $('[data-count="later"]'); if (c) c.textContent = +c.textContent + 1;
      var w = d === 'later' ? b.textContent.trim() : d === 'w' ? 'waiting on someone' : 'until ' + d.slice(5) + ' finishes';
      gone(it, it.dataset.id + ' moved to Later · ' + w);
      var un = undoFn; undoFn = function () { if (c) c.textContent = +c.textContent - 1; un(); };
      return;
    }
    if (d === 'dismiss') { gone(it, 'Dismissed ' + it.dataset.id); return; }
    toast(b.textContent.trim() + ' · ' + it.dataset.id, false);
  });
  document.addEventListener('pointerdown', function (e) { if (!menu.hidden && !e.composedPath().includes(menu) && !e.composedPath().includes(menuFrom)) closeMenu(true); });
  canvas.root.addEventListener('pointerdown', function (e) { if (!menu.hidden && !menu.contains(e.target) && !(menuFrom && menuFrom.contains(e.target))) closeMenu(true); });

  function applyFilter() {
    $$('[data-item], [data-goalq]').forEach(function (el) {
      var p = el.dataset.project || (el.closest('[data-project]') || {}).dataset && el.closest('[data-project]').dataset.project;
      var hide = filter !== 'all' && p && p !== filter;
      if (el.hasAttribute('data-goalq')) el.dataset.filtered = hide ? '1' : '0';
      else if (!el.dataset.gone && !el.classList.contains('kid') && el.closest('.ql') === null) el.hidden = hide;
    });
    $$('.grp').forEach(function (g) { var any = g.querySelector('[data-item]:not([hidden])'); g.hidden = !any && !!g.querySelector('[data-item]'); });
    counts(); canvas.refresh();
  }

  /* ── toast with Undo ── */
  function toast(text, undo) {
    clearTimeout(toastTimer);
    $('#toast-t').textContent = text; undoFn = undo || null;
    $('#undo').hidden = !undo; $('#toast').hidden = false;
    toastTimer = setTimeout(hideToast, undo ? 6000 : 2600);
    canvas.refresh();
  }
  var toastEl = $('#toast');
  function holdToast() { clearTimeout(toastTimer); }
  function resumeToast() { if (!toastEl.hidden && !toastEl.matches(':hover') && !toastEl.contains(canvas.root.activeElement)) toastTimer = setTimeout(hideToast, undoFn ? 6000 : 2600); }
  toastEl.addEventListener('mouseenter', holdToast); toastEl.addEventListener('focusin', holdToast);
  toastEl.addEventListener('mouseleave', resumeToast); toastEl.addEventListener('focusout', function () { setTimeout(resumeToast, 0); });
  function hideToast() { $('#toast').hidden = true; undoFn = null; canvas.refresh(); }

  canvas.onState(function (s) { closeMenu(true); filter = 'all'; $('#filter-name').textContent = 'All projects'; render(s); });
}

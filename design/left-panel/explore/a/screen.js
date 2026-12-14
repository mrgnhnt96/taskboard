window.ultrahandSetup = function (canvas) {
  var root = canvas.root;
  var screens = Array.prototype.slice.call(canvas.$$('[data-screen]'));
  var PAGE_NAMES = { projects: 'Projects', goals: 'Goals', backlog: 'Backlog', ideas: 'Ideas', days: 'Days', releases: 'Releases' };
  var PAGE_KEYS = { '2': 'projects', '3': 'goals', '4': 'backlog', '5': 'ideas', '6': 'days', '7': 'releases' };
  // The order pages fold into More as the bar runs out of room: least used first.
  var FOLD = ['releases', 'ideas', 'days', 'backlog', 'projects', 'goals'];

  /* No states in the config: show the default state. */
  if (!canvas.state) {
    canvas.$$('[data-show-state]').forEach(function (n) {
      n.hidden = n.getAttribute('data-show-state').split(/\s+/).indexOf('default') < 0;
    });
  }

  function visible(el) { return !!(el.offsetWidth || el.offsetHeight); }

  /* ---------- Page bar: fold pages into More when they don't fit ---------- */
  function layoutBar(sec) {
    var nav = sec.querySelector('.pages');
    var more = sec.querySelector('.more');
    var tabs = {}, items = {};
    nav.querySelectorAll('.tab').forEach(function (t) { tabs[t.dataset.page] = t; t.hidden = false; });
    sec.querySelectorAll('.more-menu .mi').forEach(function (m) { items[m.dataset.page] = m; m.hidden = true; });
    more.hidden = true;
    if (!visible(sec)) return;
    var i = 0;
    while (nav.scrollWidth > nav.clientWidth + 1 && i < FOLD.length) {
      more.hidden = false;
      tabs[FOLD[i]].hidden = true;
      items[FOLD[i]].hidden = false;
      i++;
    }
    var roving = nav.querySelectorAll('.tab:not([hidden])');
    var hasZero = Array.prototype.some.call(roving, function (t) { return t.tabIndex === 0; });
    if (!hasZero && roving[0]) roving[0].tabIndex = 0;
    nav.querySelectorAll('.tab[hidden]').forEach(function (t) { t.tabIndex = -1; });
    if (more.hidden) closePop(sec);
  }
  function layoutAll() { screens.forEach(layoutBar); }
  canvas.onResize(function () { requestAnimationFrame(layoutAll); });
  if (canvas.onState) canvas.onState(function () { requestAnimationFrame(layoutAll); });
  if (window.ResizeObserver) {
    var ro = new ResizeObserver(function () { layoutAll(); });
    screens.forEach(function (s) { ro.observe(s.querySelector('.bar')); });
  }

  /* ---------- Roving focus: panel list (Up/Down), page bar (Left/Right) ---------- */
  function rove(container, selector, keys) {
    container.addEventListener('keydown', function (e) {
      var list = Array.prototype.filter.call(container.querySelectorAll(selector), function (n) { return !n.hidden && visible(n); });
      var i = list.indexOf(e.target.closest(selector));
      if (i < 0) return;
      var j = -1;
      if (e.key === keys[0]) j = Math.max(0, i - 1);
      else if (e.key === keys[1]) j = Math.min(list.length - 1, i + 1);
      else if (e.key === 'Home') j = 0;
      else if (e.key === 'End') j = list.length - 1;
      if (j < 0) return;
      e.preventDefault();
      list.forEach(function (n) { n.tabIndex = -1; });
      list[j].tabIndex = 0;
      list[j].focus();
      list[j].scrollIntoView({ block: 'nearest' });
    });
  }
  screens.forEach(function (sec) {
    var plist = sec.querySelector('.plist');
    rove(plist, '.home, .grow', ['ArrowUp', 'ArrowDown']);
    var cur = plist.querySelector('[aria-current]') || plist.querySelector('.home');
    cur.tabIndex = 0;
    rove(sec.querySelector('.pages'), '.tab', ['ArrowLeft', 'ArrowRight']);
    rove(sec.querySelector('.more-menu'), '.mi', ['ArrowUp', 'ArrowDown']);
  });

  /* ---------- Popovers and the More menu ---------- */
  var openBtn = null;
  function popFor(btn) { return btn.parentNode.querySelector('.pop'); }
  function closePop(sec, refocus) {
    if (!openBtn) return;
    if (sec && !sec.contains(openBtn)) return;
    var b = openBtn;
    openBtn = null;
    b.setAttribute('aria-expanded', 'false');
    popFor(b).hidden = true;
    if (refocus) b.focus();
    canvas.refresh();
  }
  function openPop(btn, viaKey) {
    closePop();
    openBtn = btn;
    btn.setAttribute('aria-expanded', 'true');
    var pop = popFor(btn);
    pop.hidden = false;
    hideTip();
    if (viaKey) {
      var first = pop.querySelector('[role=menuitem]:not([hidden]), button');
      if (first) { first.tabIndex = 0; first.focus(); }
    }
    canvas.refresh();
  }
  var lastKey = false;
  root.addEventListener('keydown', function () { lastKey = true; }, true);
  root.addEventListener('pointerdown', function (e) {
    lastKey = false;
    if (openBtn && !openBtn.parentNode.contains(e.target)) closePop();
  }, true);

  root.addEventListener('click', function (e) {
    var t = e.target.closest('button');
    if (!t) return;
    if (t.getAttribute('aria-haspopup')) {
      if (openBtn === t) closePop(null, false); else openPop(t, lastKey || e.detail === 0);
      return;
    }
    if (t.dataset.page) {
      var k = t.dataset.page;
      closePop(null, t.classList.contains('mi'));
      canvas.toast('Opens ' + PAGE_NAMES[k]);
      return;
    }
    if (t.dataset.goal && !t.hasAttribute('data-nav')) { canvas.toast("Opens " + t.dataset.goal + "'s page"); return; }
    if (t.dataset.task) { canvas.toast('Opens ' + t.dataset.task + ' in the task panel'); return; }
    if (t.classList.contains('gear')) { canvas.toast('Opens Settings'); return; }
    if (t.classList.contains('hours')) { canvas.toast('Opens Settings › Hours'); return; }
    if (t.dataset.uh && /usage\.open-settings$/.test(t.dataset.uh)) { closePop(); canvas.toast('Opens Settings › Usage'); return; }
    if (t.dataset.uh && /try-again/.test(t.dataset.uh)) { canvas.toast('Trying again'); return; }
    if (t.dataset.uh && /copy-details/.test(t.dataset.uh)) { canvas.toast('Details copied'); return; }
  });

  /* ---------- Tooltips: hover after a pause, or keyboard focus; Esc hides ---------- */
  var tipTimer = null, tipFor = null;
  function tipEl(n) { return n.closest('.win').querySelector('.tip'); }
  function showTip(n) {
    var tip = tipEl(n), win = n.closest('.win');
    if (openBtn && openBtn === n) return;
    tip.querySelector('.tipt').textContent = n.dataset.tip;
    tip.querySelector('.tipk').textContent = n.dataset.key || '';
    tip.hidden = false;
    var wr = win.getBoundingClientRect(), r = n.getBoundingClientRect();
    var s = wr.width / win.offsetWidth || 1;
    var x = (r.left - wr.left) / s, y = (r.bottom - wr.top) / s + 6;
    var tw = tip.offsetWidth;
    x = Math.max(8, Math.min(x + (r.width / s - tw) / 2, win.offsetWidth - tw - 8));
    tip.style.left = x + 'px';
    tip.style.top = y + 'px';
    tipFor = n;
  }
  function hideTip() {
    clearTimeout(tipTimer);
    if (tipFor) tipEl(tipFor).hidden = true;
    tipFor = null;
  }
  root.addEventListener('pointerover', function (e) {
    var n = e.target.closest('[data-tip]');
    if (!n || n === tipFor) return;
    hideTip();
    tipTimer = setTimeout(function () { showTip(n); }, 600);
  });
  root.addEventListener('pointerout', function (e) {
    var n = e.target.closest('[data-tip]');
    if (n && !n.contains(e.relatedTarget)) hideTip();
  });
  root.addEventListener('focusin', function (e) {
    var n = e.target.closest('[data-tip]');
    hideTip();
    if (n && lastKey) showTip(n);
  });
  root.addEventListener('pointerdown', hideTip);

  /* ---------- Keys: Esc, ⌘K, ⌘1–⌘7, ⌘, ---------- */
  function onKey(e) {
    var sec = e.target.closest && e.target.closest('[data-screen]');
    if (e.key === 'Escape') {
      if (openBtn) { e.preventDefault(); closePop(null, true); return; }
      if (tipFor) { hideTip(); return; }
      if (e.target.classList.contains('search-in')) { e.target.value = ''; e.target.blur(); }
      return;
    }
    if (!(e.metaKey || e.ctrlKey) || e.altKey || e.shiftKey) return;
    var cur = sec || screens.filter(visible)[0];
    if (e.key === 'k' || e.key === 'K') { e.preventDefault(); cur.querySelector('.search-in').focus(); return; }
    if (e.key === ',') { e.preventDefault(); canvas.toast('Opens Settings'); return; }
    if (e.key === '1') { e.preventDefault(); if (canvas.screen !== 'needs-you') canvas.navigate('needs-you', { replace: true }); return; }
    if (PAGE_KEYS[e.key]) { e.preventDefault(); canvas.toast('Opens ' + PAGE_NAMES[PAGE_KEYS[e.key]]); }
  }
  root.addEventListener('keydown', onKey);
  // App-wide shortcuts while focus is outside the screen (but not in a field or the canvas's own controls).
  document.addEventListener('keydown', function (e) {
    if (e.defaultPrevented || !(e.metaKey || e.ctrlKey)) return;
    var t = e.target;
    if (t.closest && (t.closest('#uh-dock') || t.closest('[role=dialog], [role=menu], [role=listbox]'))) return;
    if (/^(INPUT|TEXTAREA|SELECT)$/.test(t.tagName) || t.isContentEditable) return;
    if (t.shadowRoot === root || (t.getRootNode && t.getRootNode() === root)) return;
    onKey(e);
  });

  // The panel is the same panel on every page: keep keyboard focus on the row that was used.
  var carry = null;
  root.addEventListener('click', function (e) {
    var n = e.target.closest('[data-nav]');
    carry = n && lastKey && n.closest('.panel') ? n.dataset.uh.replace(/^[^.]+\./, '') : null;
  }, true);
  canvas.onNavigate(function (ev) {
    closePop(); hideTip(); requestAnimationFrame(layoutAll);
    if (!carry) return;
    var to = canvas.$('[data-uh="' + ev.screen + '.' + carry + '"]');
    carry = null;
    if (to) requestAnimationFrame(function () {
      var plist = to.closest('.plist');
      plist.querySelectorAll('.home, .grow').forEach(function (r) { r.tabIndex = -1; });
      to.tabIndex = 0; to.focus();
    });
  });
  requestAnimationFrame(layoutAll);
};

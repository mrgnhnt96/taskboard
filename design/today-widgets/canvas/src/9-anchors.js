// ── Handoff anchors (data-uh) ──
// Names each screen's sections and members as in blueprint/blueprint.json and spec.json:
// <screen>.<section>.<member>, list rows as <member>.row. Added after each render; nothing visible changes.
const uhSlug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');
function uhAnchors(sec) {
  const sid = S.screen;
  const all = (root, s) => root ? [...root.querySelectorAll(s)] : [];
  const one = (root, s) => root ? root.querySelector(s) : null;
  const put = (el, a) => { if (el) el.setAttribute('data-uh', a); };
  // section: [id, root element, [[member id, selector, rows selector?]]]
  const A = (id, root, members) => {
    if (!root) return; const sa = `${sid}.${id}`; put(root, sa);
    members.forEach(([mid, sel, rows]) => all(root, sel).forEach(el => {
      put(el, `${sa}.${mid}`);
      if (rows) all(el, rows).forEach(r => put(r, `${sa}.${mid}.row`));
    }));
  };
  const main = one(sec, '.main');
  if (S.page !== 'days' || !main) return;
  if (S.arr) {
    A('arrange-bar', one(main, '.arr-bar'), [['title', ':scope > b'], ['position', '.arr-msg'], ['reset-layout', '[data-act="arr-reset"]'], ['cancel', '[data-act="arr-cancel"]'], ['done', '[data-act="arr-done"]']]);
    ['main', 'rail'].forEach(c => A(c === 'main' ? 'main-column' : 'side-column', one(main, `.arr-col[data-col="${c}"]`), [['title', 'h2'], ['cards', '.arr-list', 'li']]));
    return;
  }
  Object.keys(WG).forEach(id => {
    const card = one(main, `.wcard[data-card="${id}"]`); if (!card) return;
    A(uhSlug(WG[id].title), card, [
      ['title', '.w-h h2, .w-h h3'], ['last-run', '.w-h .w-at'], ['more', '.w-h [data-act="menu"]'],
      ['value', ':scope > .w-body > .w-v > b'], ['goal', ':scope > .w-body > .w-v > .w-goal'], ['line', ':scope > .w-body .w-line'],
      ['bars', ':scope > .w-body > .w-bars', 'li'], ['list', ':scope > .w-body .w-list', 'li'], ['show-all', ':scope > .w-body .w-listw .more-line .btn'],
      ['no-runs', ':scope > p.lbl-s'],
      ['status', ':scope > .st, .w-err-box > .st'], ['command', ':scope > .w-cmd, .w-err-box > .w-cmd'], ['schedule', ':scope > .lbl-s:not(p)'],
      ['approve', '[data-act="wapprove"]'], ['dont-run', '[data-act="wdecline"]'],
      ['last-value', '.w-stale'], ['last-good', '.w-err-box > .lbl-s'], ['show-output', '.w-err-box .btn'],
      ['running', ':scope > [role="status"]']
    ]);
  });
  A('run-output', one(sec, '.dlg.w-out'), [['title', 'h2'], ['details', 'dl.kv'], ['output', 'pre'], ['copy-output', '.foot .btn.plain'], ['close', '.foot .btn.pri']]);
}

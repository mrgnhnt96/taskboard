// ── Handoff anchors (data-uh) ──
// Names each screen's sections and members as in blueprint/blueprint.json and spec.json:
// <screen>.<section>.<member>, list rows as <member>.row. Added after each render; nothing visible changes.
function uhAnchors(sec) {
  const sid = S.screen;
  const all = (root, s) => root ? [...root.querySelectorAll(s)] : [];
  const one = (root, s) => root ? root.querySelector(s) : null;
  const put = (el, a) => { if (el) el.setAttribute('data-uh', a); };
  // section: [id, root element, [[member id, selector | fn(root) → elements, rows selector?, parts {sel: name}?]]]
  const A = (id, root, members) => {
    if (!root) return; const sa = `${sid}.${id}`; put(root, sa);
    members.forEach(([mid, sel, rows, parts]) => {
      const els = typeof sel === 'function' ? [].concat(sel(root)).filter(Boolean) : all(root, sel);
      els.forEach(el => {
        put(el, `${sa}.${mid}`);
        if (rows) all(el, rows).forEach(r => put(r, `${sa}.${mid}.row`));
        if (parts) Object.entries(parts).forEach(([ps, pn]) => put(one(el, ps), `${sa}.${mid}.${pn}`));
      });
    });
  };
  const main = one(sec, '.main'); const lp = one(main, '.lp') || one(main, '.col');
  const empty = (root) => A('empty', one(root, '.empty'), [['title', 'b'], ['how', ':scope > span.var']]);

  if (S.overlay === 'search') {
    A('search', one(sec, '.layer .pal'), [['query', '.pal-in'], ['results', '.pal-r', '[role=option]']]);
    return;
  }
  if (S.page === 'releases') {
    A('header', one(lp, '.ph'), [['title', 'h1'], ['summary', '.sum']]);
    A('lines', one(lp, '.ov-w'), [['lines', ':scope > table, :scope > .ov-list', 'tbody tr[data-ref], li.ov-l']]);
    empty(lp);
    return;
  }
  if (S.page === 'line') {
    const lh = one(lp, '.lp-h');
    A('header', lh, [['back', '.sw-back'], ['line', 'h1'], ['summary', '.sum'],
      ['view', '.seg', null, { '[data-arg="builds"]': 'line', '[data-arg="mine"]': 'mine' }], ['channels', '.acts > .pick']]);
    A('in-no-build-yet', one(lp, '.unbuilt'), [['unbuilt', ':scope > button']]);
    const grid = one(lp, '.ch-grid:not([aria-busy])');
    if (grid) A('channels', grid, [
      ...['nightly-beta', 'early-access', 'official'].flatMap(c => {
        const s = one(grid, `section[aria-label="${CH[{ 'nightly-beta': 'nightly', 'early-access': 'ea', official: 'official' }[c]]}"]`);
        return s ? [[c, () => one(s, 'ul.bl'), 'li'], [c + '-more', () => all(s, '.ch-more')]] : [];
      })]);
    const solo = one(lp, ':scope > section[aria-label]');
    if (solo) A(uhSlug(solo.getAttribute('aria-label') + ' builds'), solo, [['builds', '.bl-g', 'li.row'], ['more', '.more-line .btn']]);
    A('your-tasks', one(lp, 'section.grp[aria-label="Your tasks"]'), [['count', '.grp-h .n'], ['tasks', 'table.wk, ul.wk-list', 'tbody tr[data-ref], :scope > li'], ['older', ':scope > .more-line .btn']]);
    A('others-changes-in-your-files', one(lp, 'section.grp.oth'), [['since', '.grp-h .pick'], ['changes', 'ul.rows', 'li.row']]);
    A('task-builds', one(sec, '.insp .insp-b'), [['builds', '.pb', '.pb-line'],
      ['files', 'section[aria-label="Files it changed"] ul', 'li'], ['changed-since', 'section[aria-label="Changed since by others"] ul', 'li'],
      ['pr', 'section[aria-label="Pull request"] p']]);
    empty(lp);
    return;
  }
  if (S.page === 'build') {
    A('header', one(lp, '.lp-h'), [['back', '.sw-back'], ['build', 'h1'], ['summary', '.sum'],
      ['older', () => all(lp, '.bnav .btn')[0]], ['newer', () => all(lp, '.bnav .btn')[1]], ['more', '.bnav .ib']]);
    const bp = one(lp, '.bp');
    A('build-details', one(bp, ':scope > aside'), [['toggle', '.bf-t'], ['bits', 'section[aria-label="Bits on"] ul', 'li'],
      ['also-released', 'section[aria-label="Also released as"] ul', 'li'], ['candidates', 'section[aria-label="Release candidates"] ul', 'li'],
      ['source', 'section[aria-label="Where it came from"] dl']]);
    A('in-this-build', one(bp, '.bp-m'), [['your-tasks-tab', '#bt-yours'], ['others-tab', '#bt-others'], ['scope', '.bl-ctl > .pick, .bl-ctl > span.var'],
      ['touches', '.chip-t'], ['filter', '.bq'], ['rows', '#bpanel', 'li.row']]);
    A('failure', one(bp, ':scope > div:first-child:not(.bp-m)'), [['error', '.err'], ['open-run', () => one(bp, '.btnrow .btn:not(.plain)')],
      ['next', '.btnrow .btn.plain'], ['was-in-it', 'section.was ul', 'li.row']]);
  }
}
const uhSlug = (s) => s.toLowerCase().replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '');

// ── Card bodies: what fits the size Morgan chose. Content never changes a card's size. ──
function lineSvg(vals, goal) {
  const top = Math.max(...vals) * 1.08, bot = Math.min(...vals) * 0.92, n = vals.length - 1;
  const X = (i) => (i / n) * 100, Y = (v) => 100 - ((v - bot) / (top - bot)) * 100;
  const pts = vals.map((v, i) => `${X(i).toFixed(2)},${Y(v).toFixed(2)}`).join(' ');
  return `<svg viewBox="0 0 100 100" preserveAspectRatio="none" aria-hidden="true"><polygon class="ar" points="0,100 ${pts} 100,100"/><polyline class="ln" points="${pts}"/>${goal != null ? `<line class="gl" x1="0" x2="100" y1="${Y(goal)}" y2="${Y(goal)}"/>` : ''}</svg>`;
}
const more = (id, n, noun = '') => `<div class="c-more" hidden><button class="btn plain" data-act="showall" data-arg="${id}" data-total="${n}" data-noun="${noun}">Show all ${n}</button></div>`;
const listRows = (items) => items.map(([a, t, s]) => `<li class="l-row"><span class="t"><span class="num">${a}</span> ${esc(t)}</span><span class="s">${esc(s)}</span></li>`).join('');
const barRows = (bars) => bars.map(([k, pct, v]) => `<li class="b-row"><span class="k" title="${esc(k)}">${esc(k)}</span><span class="bar"><i style="width:${pct}%"></i></span><span class="num">${v}</span></li>`).join('');
const value = (c) => c.value ? `<div class="c-v"><b>${c.value}</b>${c.goalTxt ? `<span class="c-goal">${c.over ? ic('needs', 'i') + ' ' : ''}${c.goalTxt}</span>` : ''}</div>` : '';

function body(id, p, ds) {
  const c = CARDS[id], h = p.h;
  if (ds === 'loading') return `<span class="sk v"></span>${h >= 3 ? '<span class="sk l" style="width:60%"></span>' : ''}${h >= 4 ? '<span class="sk f"></span>' : ''}`;
  const inner = shown(id, c, h);
  if (c.failed && ds !== 'loading') return `<div class="c-errw"><div class="c-stale" aria-hidden="true">${inner}</div><div class="c-err"><div class="c-err-box" role="group" aria-label="Last run failed"><span class="st c-error">${ic('failed', 'i g')}Failed at ${c.at}</span><button class="btn" data-act="lastrun" data-arg="${id}">Show last run</button></div></div></div>`;
  return inner;
}
function shown(id, c, h) {
  switch (c.type) {
    case 'number': {
      const ch = h >= 3 && c.ch ? `<div class="c-ch">${c.ch}</div>` : '';
      const list = c.items && h >= 4 ? `<div class="c-rhs"><ul class="fit">${listRows(c.items)}</ul>${more(id, c.items.length)}</div>` : '';
      return `<div class="c-split"><div class="c-lhs">${value(c)}${ch}</div>${list}</div>`;
    }
    case 'line': {
      const tall = h >= 4;
      return `${value(c)}${tall && c.ch ? `<div class="c-ch">${c.ch}</div>` : ''}<div class="c-line" role="img" aria-label="${c.title}, last ${c.line.length} days">${lineSvg(c.line, c.goal)}</div>${tall ? `<div class="c-ax"><span>${c.from}</span><span>Today</span></div>` : ''}`;
    }
    case 'bars': return `${h >= 5 && c.value ? value(c) : ''}<ul class="fit bars">${barRows(c.bars)}</ul>${more(id, c.total || c.bars.length)}`;
    case 'list': return `${c.value ? value(c) : ''}<ul class="fit">${listRows(c.items)}</ul>${more(id, c.items.length)}`;
    case 'week': {
      const top = Math.max(...WEEK.map(d => d[1]));
      return `${h >= 5 ? `<div class="c-v"><b>${c.value}</b><span class="c-goal">${c.ch}</span></div>` : ''}<div class="wk" role="img" aria-label="Agent time each day this week">${WEEK.map(([d, v, t]) => `<div><span class="h">${v ? v.toFixed(1) : '0'}</span><i class="${t ? 'today' : ''}" style="height:calc((100% - 2.5rem) * ${(v / top).toFixed(3)})${v ? ';min-height:2px' : ''}"></i><span>${d}</span></div>`).join('')}</div>`;
    }
    case 'timeline': return `<div class="tl-ax"><span></span><div><span>9 AM</span><span>12 PM</span><span>3 PM</span><span>6 PM</span></div></div><ul class="fit">${LANES.map(([p, bars]) => `<li class="tl-l"><span>${p}</span><div class="tl-t">${bars.map(([a, b, w]) => `<i class="${w ? 'w' : ''}" style="left:${a}%;width:${b - a}%"></i>`).join('')}</div></li>`).join('')}</ul>${more(id, LANES.length, 'projects')}`;
  }
  return '';
}

function card(id, p, o = {}) {
  const c = CARDS[id], arr = !!o.arr, slug = id.replace(/^w:/, 'w-');
  const label = `${c.title}, ${sizeWords(p)}`;
  const a11y = arr ? `tabindex="0" role="button" aria-roledescription="card" aria-pressed="${S.lift === id}" aria-label="${esc(label)}" aria-describedby="arr-keys" title="Drag to move · Space to pick up"` : `aria-label="${esc(c.title)}"`;
  const loading = o.ds === 'loading';
  const tag = o.tag ? `<span class="size-tag${o.lim ? ' lim' : ''}">${o.tag}</span>` : '';
  return `<section class="card c${c.over && !loading ? ' over' : ''}${o.cls ? ' ' + o.cls : ''}" style="--x:${p.x};--y:${p.y};--w:${p.w};--h:${p.h}${o.style || ''}" data-card="${id}" data-member="card" data-uh="${o.uh}.${slug}" ${a11y}>
  <div class="c-h">${ic('grip', 'i grip')}<h2 title="${esc(c.title)}">${esc(c.title)}</h2>${c.at ? (loading ? `<span class="sk c-at-sk" aria-hidden="true"></span>` : `<span class="c-at">${c.at}</span>`) : ''}${o.noMenu ? tag : `<button class="ib" data-act="menu" data-arg="card:${id}" aria-haspopup="menu" aria-label="More for ${esc(c.title)}" title="More  ⇧F10">${ic('more')}</button>`}</div>
  <div class="c-b"${arr ? ' inert' : ''}>${body(id, p, o.ds)}</div>
  ${arr ? `<span class="rz" data-rz="${id}" aria-hidden="true" title="Drag to resize · ⇧ arrow keys">${ic('corner')}</span>` : ''}${o.noMenu ? '' : tag}
</section>`;
}

// Fit each list to its card: rows that fit, then Show all N
function fitAll(root) {
  root.querySelectorAll('.fit').forEach(ul => {
    const lis = [...ul.children]; const mo = ul.parentElement.querySelector(':scope > .c-more');
    lis.forEach(li => li.hidden = false);
    if (mo) mo.hidden = true;
    const count = () => { const b = ul.getBoundingClientRect().bottom + 0.5; let n = 0; for (const li of lis) { if (li.getBoundingClientRect().bottom <= b) n++; else break; } return n; };
    if (count() >= lis.length) return;
    if (mo) mo.hidden = false;
    const n = count();
    lis.forEach((li, i) => li.hidden = i >= n);
    if (mo) { const b = mo.querySelector('button'); const noun = b.dataset.noun; b.textContent = `Show all ${b.dataset.total}${noun ? ' ' + noun : ''}`; }
  });
}

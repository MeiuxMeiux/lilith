// Guardian portal controls (DD-03): nothing native but text inputs. Toggle chips are
// aria-pressed buttons, the switch is role=switch, the birth-year picker is a button + a
// role=listbox popup (arrows, Home, End, Enter, Escape), the photo drop zone is role=button
// (drop, paste, or Enter/click to browse through a detached picker never put in the page).
export const h = (tag, { attrs = {}, ...props } = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  for (const [k, v] of Object.entries(attrs)) e.setAttribute(k, v);
  e.append(...kids);
  return e;
};
let uid = 0;
export const id = (p) => `hh-${p}-${++uid}`;

/** A labelled text input; `why` is its inline reason line. */
export function field(label, opts = {}) {
  const i = h('input', { type: opts.type || 'text', id: id('f'), className: 'li-hh-input', maxLength: opts.max || 80, autocomplete: opts.auto || 'off' });
  const why = h('p', { id: `${i.id}-why`, className: 'li-hh-why', hidden: true });
  const row = h('div', { className: 'li-hh-field' }, h('label', { htmlFor: i.id, textContent: label }), i, why);
  const say = (t) => { why.textContent = t; why.hidden = !t; i.setAttribute('aria-invalid', String(!!t)); if (t) i.setAttribute('aria-describedby', why.id); };
  return { row, i, say, get: () => i.value.trim() };
}

/** Pressable chips (multi-select); `get()` lists the pressed values. */
export function chips(label, values) {
  const lab = h('span', { id: id('chips'), className: 'li-hh-label', textContent: label });
  const g = h('div', { className: 'li-hh-chips', attrs: { role: 'group', 'aria-labelledby': lab.id } });
  for (const v of values) {
    const b = h('button', { type: 'button', className: 'li-hh-chip', textContent: v, value: v, attrs: { 'aria-pressed': 'false' } });
    b.addEventListener('click', () => b.setAttribute('aria-pressed', String(b.getAttribute('aria-pressed') !== 'true')));
    g.append(b);
  }
  return { row: h('div', { className: 'li-hh-field' }, lab, g), get: () => [...g.children].filter((b) => b.getAttribute('aria-pressed') === 'true').map((b) => b.value) };
}

/** A role=switch button with its label; `on()` reads it. */
export function toggle(label, changed = () => {}) {
  const lab = h('span', { id: id('sw'), className: 'li-hh-switch-label', textContent: label });
  const b = h('button', { type: 'button', className: 'li-hh-switch', attrs: { role: 'switch', 'aria-checked': 'false', 'aria-labelledby': lab.id } }, h('span', { className: 'li-hh-thumb', attrs: { 'aria-hidden': 'true' } }));
  b.on = () => b.getAttribute('aria-checked') === 'true';
  b.addEventListener('click', () => { b.setAttribute('aria-checked', String(!b.on())); changed(b.on()); });
  return { row: h('div', { className: 'li-hh-switch-row' }, b, lab), b };
}

/** Custom listbox: a button showing the pick and a popup list. `get()` -> value or ''. */
export function listbox(label, values, placeholder = 'Pick one') {
  const lab = h('span', { id: id('lb'), className: 'li-hh-label', textContent: label });
  const btn = h('button', { type: 'button', id: id('lbb'), className: 'li-hh-pick', textContent: placeholder, attrs: { 'aria-haspopup': 'listbox', 'aria-expanded': 'false' } });
  btn.setAttribute('aria-labelledby', `${lab.id} ${btn.id}`);
  const ul = h('ul', { id: id('lbl'), className: 'li-hh-options li-scroll', tabIndex: -1, hidden: true, attrs: { role: 'listbox', 'aria-labelledby': lab.id } });
  const opts = values.map((v) => h('li', { id: id('o'), textContent: String(v), attrs: { role: 'option', 'aria-selected': 'false', 'data-value': String(v) } }));
  ul.append(...opts);
  let val = '';
  let at = 0;
  const mark = (i) => { at = Math.max(0, Math.min(opts.length - 1, i)); ul.setAttribute('aria-activedescendant', opts[at].id); opts.forEach((o, j) => o.classList.toggle('li-hh-active', j === at)); opts[at].scrollIntoView?.({ block: 'nearest' }); };
  const open = (o) => { ul.hidden = !o; btn.setAttribute('aria-expanded', String(o)); if (o) { mark(Math.max(0, opts.findIndex((x) => x.dataset.value === val))); ul.focus(); } };
  const choose = (i) => { val = opts[i].dataset.value; btn.textContent = val; opts.forEach((o, j) => o.setAttribute('aria-selected', String(j === i))); open(false); btn.focus(); };
  btn.addEventListener('click', () => open(ul.hidden));
  opts.forEach((o, i) => o.addEventListener('click', () => choose(i)));
  ul.addEventListener('keydown', (e) => {
    const k = { ArrowDown: at + 1, ArrowUp: at - 1, Home: 0, End: opts.length - 1, PageDown: at + 5, PageUp: at - 5 }[e.key];
    if (k !== undefined) { e.preventDefault(); mark(k); } else if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); choose(at); } else if (e.key === 'Escape' || e.key === 'Tab') { open(false); if (e.key === 'Escape') btn.focus(); }
  });
  return { row: h('div', { className: 'li-hh-field li-hh-listbox' }, lab, btn, ul), btn, ul, get: () => val, choose };
}

/** Photo drop zone: `take(file)` gets the first image dropped, pasted or browsed. */
export function drop(label, take) {
  const z = h('div', { className: 'li-hh-drop', tabIndex: 0, textContent: label, attrs: { role: 'button', 'aria-label': `${label}: drop, paste or press Enter to browse` } });
  const browse = () => {
    const i = Object.assign(document.createElement('input'), { type: 'file', accept: 'image/jpeg,image/png,image/webp' });
    i.addEventListener('change', () => i.files?.[0] && take(i.files[0]));
    i.click(); // detached: never part of the page
  };
  z.addEventListener('click', browse);
  z.addEventListener('keydown', (e) => { if (e.key === 'Enter' || e.key === ' ') { e.preventDefault(); browse(); } });
  z.addEventListener('dragover', (e) => { e.preventDefault(); z.classList.add('li-hh-over'); });
  z.addEventListener('dragleave', () => z.classList.remove('li-hh-over'));
  z.addEventListener('drop', (e) => { e.preventDefault(); z.classList.remove('li-hh-over'); const f = e.dataTransfer?.files?.[0]; if (f) take(f); });
  z.addEventListener('paste', (e) => { const f = e.clipboardData?.files?.[0]; if (f) { e.preventDefault(); take(f); } });
  return z;
}

/** A polite status line for a form. */
export const status = () => h('p', { className: 'li-hh-status', attrs: { role: 'status', 'aria-live': 'polite' } });

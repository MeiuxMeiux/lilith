// Flavor gallery (DS-24). The server sends the picks row and the strip (live same-origin
// thumbnails of /?skin=<id>, inert). Two modes (REL2-B): `showcase` (flavors-show.js, an easy
// try-on, nothing stored) for signed-out visitors, so a public page never shows review tools;
// `review` (a client design round: signed in) adds this dock: previous / next, light or dark,
// shortlist, "this one", a 1-5 rating and a comment, plus a phone-width compare. data-mode on
// the section forces either. Choosing a flavor in review PUTs /skin/choice (the visitor cookie)
// and swaps the sheet in place; feedback is POSTed to /skin/feedback (admin to-dos). Toolbar
// arrows move focus; no motion is added. There is no generate button.
import showcase, { swap } from './flavors-show.js';

const KEY = 'li-flavor-fb';
let token = null; // signed in: the session's CSRF token from GET /skin/feedback ('' signed out)
const csrf = async () => (token ??= await fetch('/skin/feedback', { credentials: 'same-origin' })
  .then((r) => r.json()).then((j) => j.csrf || '').catch(() => ''));
const json = async (method, body) => ({
  method, credentials: 'same-origin', body: JSON.stringify(body),
  headers: { 'content-type': 'application/json', accept: 'application/json', 'x-csrf-token': await csrf() },
});

/** Stored feedback per flavor id. */
export function notes() {
  try { return JSON.parse(localStorage.getItem(KEY) || '{}') || {}; } catch { return {}; }
}

export function dark(theme) {
  return theme === 'auto' ? matchMedia('(prefers-color-scheme: dark)').matches : theme === 'dark';
}

function el(tag, cls, text) {
  const e = document.createElement(tag);
  if (cls) e.className = cls;
  if (text != null) e.textContent = text;
  return e;
}

function btn(label, cls, onPress) {
  const b = el('button', cls, label);
  b.type = 'button';
  b.addEventListener('click', onPress);
  return b;
}

/** Wear `id` + `mode` now and keep it (the visitor choice). */
export async function wear(id, mode) {
  const r = await fetch('/skin/choice', await json('PUT', { skin: id, mode }));
  return r.ok && swap(id, mode);
}

/** `showcase` or `review`: data-mode when set, else review only for a signed-in session. */
export const modeOf = async (root) => root.dataset.mode || ((await csrf()) ? 'review' : 'showcase');

function frame(id, name) {
  const f = el('iframe');
  Object.assign(f, { src: `/?skin=${id}`, title: `${name} at phone width`, loading: 'lazy', tabIndex: -1 });
  return f;
}

function compare(ids, names, at) {
  const box = el('div', 'li-flavor-compare');
  box.setAttribute('role', 'dialog');
  box.setAttribute('aria-label', 'Compare two flavors');
  let right = (at + 1) % ids.length;
  const side = (i) => { const f = el('figure'); f.append(frame(ids[i], names[i]), el('figcaption', '', names[i])); return f; };
  const row = el('div', 'li-flavor-compare-row');
  const draw = () => row.replaceChildren(side(at), side(right));
  const next = btn('Next on the right', 'li-flavor-btn', () => { right = (right + 1) % ids.length; if (right === at) right = (right + 1) % ids.length; draw(); });
  const close = btn('Close compare', 'li-flavor-btn', () => box.remove());
  box.addEventListener('keydown', (e) => { if (e.key === 'Escape') box.remove(); });
  draw();
  box.append(row, next, close);
  return box;
}

function roving(bar) {
  bar.addEventListener('keydown', (e) => {
    const keys = { ArrowRight: 1, ArrowLeft: -1 };
    if (!(e.key in keys) || e.target.tagName === 'TEXTAREA') return;
    const all = [...bar.querySelectorAll('button')];
    const i = all.indexOf(document.activeElement);
    all[(i + keys[e.key] + all.length) % all.length]?.focus();
    e.preventDefault();
  });
}

export default async function flavors(root) {
  const cards = [...root.querySelectorAll('.li-flavor')];
  const ids = cards.map((c) => c.dataset.skin);
  const names = cards.map((c) => c.querySelector('.li-flavor-name')?.textContent || c.dataset.skin);
  if (!ids.length || root.dataset.shown) return;
  root.dataset.shown = await modeOf(root);
  if (root.dataset.shown === 'showcase') return showcase(root, ids, names), (root.dataset.hydrated = '');
  const html = document.documentElement;
  const st = { at: Math.max(0, ids.indexOf(html.dataset.skin)), dark: dark(html.dataset.theme), fb: notes() };
  const dock = el('div', 'li-flavor-dock');
  dock.setAttribute('role', 'toolbar');
  dock.setAttribute('aria-label', 'Flavor dock');
  const name = el('span', 'li-flavor-now');
  name.setAttribute('aria-live', 'polite');
  const toggle = (label, key) => btn(label, 'li-flavor-btn', () => save({ [key]: !cur()[key] }));
  const mode = btn('Dark', 'li-flavor-btn', () => { st.dark = !st.dark; go(st.at); });
  const short = toggle('Shortlist', 'shortlist');
  const pick = toggle('This one', 'pick');
  const stars = [1, 2, 3, 4, 5].map((n) => btn(`${n}`, 'li-flavor-star', () => save({ rating: n })));
  stars.forEach((s, i) => s.setAttribute('aria-label', `Rate ${i + 1} of 5`));
  const text = el('textarea', 'li-flavor-comment');
  text.setAttribute('aria-label', 'Comment on this flavor');
  text.maxLength = 2000;
  const send = btn('Send comment', 'li-flavor-btn', () => save({ comment: text.value }));
  const status = el('span', 'li-flavor-status');
  status.setAttribute('role', 'status');
  const cur = () => st.fb[ids[st.at]] || {};
  function paint() {
    const f = cur();
    name.textContent = names[st.at];
    mode.textContent = st.dark ? 'Dark' : 'Light';
    mode.setAttribute('aria-pressed', String(st.dark));
    short.setAttribute('aria-pressed', String(!!f.shortlist));
    pick.setAttribute('aria-pressed', String(!!f.pick));
    stars.forEach((s, i) => s.setAttribute('aria-pressed', String(f.rating === i + 1)));
    text.value = f.comment || '';
    cards.forEach((c, i) => c.toggleAttribute('data-current', i === st.at));
  }
  async function save(change) {
    const f = { ...cur(), ...change, skin: ids[st.at] };
    st.fb[f.skin] = f;
    localStorage.setItem(KEY, JSON.stringify(st.fb));
    paint();
    const r = await fetch('/skin/feedback', await json('POST', f)).catch(() => null);
    status.textContent = r?.ok ? 'Saved' : 'Could not save, try again';
  }
  async function go(i) {
    st.at = (i + ids.length) % ids.length;
    paint();
    const ok = await wear(ids[st.at], st.dark ? 'dark' : 'light').catch(() => false);
    status.textContent = ok ? `Wearing ${names[st.at]}` : 'Could not switch';
  }
  const cmp = btn('Compare', 'li-flavor-btn', () => { root.querySelector('.li-flavor-compare')?.remove(); const c = compare(ids, names, st.at); root.append(c); c.lastChild.focus(); });
  dock.append(btn('Previous', 'li-flavor-btn', () => go(st.at - 1)), name, btn('Next', 'li-flavor-btn', () => go(st.at + 1)),
    mode, short, pick, ...stars, text, send, cmp, status);
  roving(dock);
  root.addEventListener('click', (e) => {
    const t = e.target.closest('.li-flavor-try');
    if (t) go(ids.indexOf(t.dataset.skin));
  });
  root.append(dock);
  paint();
  root.dataset.hydrated = '';
}

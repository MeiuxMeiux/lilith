// Splash section 2, proof strip (splash-fix-1): a plugin block {kind:"plugin",
// name:"proof-strip", text} serves <div data-island="proof-strip"><p>text</p></div>. The island
// reads the same-origin GET /facts.json (instance/splash/facts.sh writes it; never hand-typed)
// and draws a quiet row of measured numbers. Facts missing, unreachable or malformed: the
// served text stays as it is. A null or absent number is left out, never guessed.
import { adopt } from '../kit/motion/sheet.js';

export const API = '/facts.json';
export const CSS = '.ps-on{display:grid;gap:.5rem}' +
  '.ps-row{list-style:none;margin:0;padding:0;display:flex;flex-wrap:wrap;gap:.5rem 1.5rem}' +
  '.ps-row li{display:grid;min-inline-size:0;overflow-wrap:anywhere}' +
  '.ps-row b{font-size:1.5rem;line-height:1.2;color:var(--li-accent)}' +
  '.ps-row span,.ps-when{color:var(--li-muted)}' +
  '.ps-when{margin:0;font-size:.875rem}';

const num = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : null);
const mb = (n) => `${(n / 1048576).toFixed(1)} MB`;
const NAME = /^[A-Za-z0-9._-]{1,60}$/;

/** [[value, label], ...] from a facts.json object; anything not measured is dropped. */
export function items(f) {
  if (!f || typeof f !== 'object' || Array.isArray(f)) return [];
  const out = [];
  const add = (v, label) => num(v) !== null && out.push([String(v), label]);
  add(f.skins, 'skins');
  add(f.plugins, num(f.default_plugins) !== null ? `plugins, ${f.default_plugins} on by default` : 'plugins');
  add(f.tests, 'tests');
  const c = f.cards;
  if (c && num(c.done) !== null && num(c.total)) out.push([`${c.done} / ${c.total}`, 'cards done']);
  for (const i of (Array.isArray(f.installers) ? f.installers : []).slice(0, 4)) {
    if (i && NAME.test(String(i.file)) && num(i.size)) out.push([mb(i.size), i.file]);
  }
  return out;
}

/** The measured day (YYYY-MM-DD) from `generated`, or ''. */
export const day = (g) => (/^\d{4}-\d{2}-\d{2}T/.test(String(g)) ? String(g).slice(0, 10) : '');

const tag = (t, text, className) => Object.assign(document.createElement(t), { textContent: text, ...(className && { className }) });

export default async function proofStrip(el) {
  if (el.dataset.ready) return null;
  el.dataset.ready = '1';
  let f;
  try {
    const r = await fetch(API, { credentials: 'same-origin', headers: { accept: 'application/json' } });
    if (!r.ok) return null;
    f = await r.json();
  } catch {
    return null; // served text stays
  }
  const list = items(f);
  if (!list.length) return null;
  adopt('proof-strip', CSS);
  const ul = tag('ul', '', 'ps-row');
  for (const [v, label] of list) {
    const li = document.createElement('li');
    li.append(tag('b', v), tag('span', label));
    ul.append(li);
  }
  const when = day(f.generated);
  const kids = [ul];
  if (when) kids.push(tag('p', `Measured on ${when}.`, 'ps-when'));
  el.classList.add('ps-on');
  el.replaceChildren(...kids);
  el.dataset.state = 'measured';
  return null;
}

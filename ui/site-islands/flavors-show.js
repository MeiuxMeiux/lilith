// REL2-B flavor gallery, showcase mode (the public splash): an easy skin try-on. Previous /
// the skin's name / next, plus a row of chips, one per skin in the gallery (toggle buttons,
// aria-pressed, one pressed at a time, arrows move: no native select, checkbox or textarea). Choosing one
// swaps the page's skin sheet in place and sets <html data-skin> (faces-fan follows it); the
// URL keeps ?skin=<id> (replaceState), so a shared link opens in that skin. Nothing is stored
// on the server: no visitor cookie, no feedback. Review tools live in flavors.js only.
import { adopt } from '../kit/motion/sheet.js';

const SHEET = /<link[^>]+href="(\/(?:assets|skin)\/[^"]+\.css)"/;
export const CSS = '.li-flavor-show{display:grid;gap:.75rem;justify-items:center;margin-block:1rem}' +
  '.li-flavor-step{display:flex;gap:.75rem;align-items:center;flex-wrap:wrap;justify-content:center}' +
  '.li-flavor-step .li-flavor-now{min-inline-size:10ch;text-align:center;font-weight:700;color:var(--li-fg)}' +
  '.li-flavor-chips{display:flex;gap:.5rem;max-inline-size:100%;overflow-x:auto;padding:.25rem;' +
  'scrollbar-width:thin;scrollbar-color:var(--li-accent) transparent}' +
  '.li-flavor-chip{flex:none;font:inherit;cursor:pointer;padding:.375rem .875rem;border-radius:999px;' +
  'border:1px solid var(--li-border);background:var(--li-surface);color:var(--li-fg)}' +
  '.li-flavor-chip[aria-pressed=true]{background:var(--li-accent);color:var(--li-bg);border-color:var(--li-accent)}' +
  '.li-flavor-chip:focus-visible,.li-flavor-show button:focus-visible{outline:2px solid var(--li-link);outline-offset:2px}';

/** This page's URL with ?skin=<id> set (other params kept). */
export const skinUrl = (href, id) => {
  const u = new URL(href);
  u.searchParams.set('skin', id);
  return `${u.pathname}${u.search}${u.hash}`;
};

/** Swap the skin sheet in place (from a ?skin= preview of this page) and mark <html>. */
export async function swap(id, mode) {
  const html = document.documentElement;
  const q = mode === 'light' || mode === 'dark' ? `&mode=${mode}` : '';
  const page = await fetch(`${location.pathname}?skin=${id}${q}`, { credentials: 'same-origin' });
  if (!page.ok) return false;
  const href = (await page.text()).match(SHEET)?.[1];
  const link = document.querySelector('link[rel="stylesheet"][href^="/assets/skin-"], link[rel="stylesheet"][href^="/skin/"]');
  if (href && link) link.href = href;
  html.dataset.skin = id;
  if (q) html.dataset.theme = mode;
  return true;
}

const tag = (t, cls, text) => Object.assign(document.createElement(t), { className: cls, textContent: text ?? '' });
const button = (label, cls, press) => {
  const b = tag('button', cls, label);
  b.type = 'button';
  b.addEventListener('click', press);
  return b;
};

export default function showcase(root, ids, names) {
  adopt('flavors-show', CSS);
  const html = document.documentElement;
  let at = Math.max(0, ids.indexOf(html.dataset.skin));
  const now = tag('span', 'li-flavor-now');
  now.setAttribute('aria-live', 'polite');
  const row = tag('div', 'li-flavor-chips');
  row.setAttribute('role', 'group');
  row.setAttribute('aria-label', 'Skins');
  const chips = ids.map((id, i) => {
    const c = button(names[i], 'li-flavor-chip', () => go(i));
    c.dataset.skin = id;
    return c;
  });
  const paint = () => {
    now.textContent = names[at];
    chips.forEach((c, i) => {
      c.setAttribute('aria-pressed', String(i === at));
      c.tabIndex = i === at ? 0 : -1;
    });
    root.querySelectorAll('.li-flavor').forEach((c) => c.toggleAttribute('data-current', c.dataset.skin === ids[at]));
  };
  async function go(i, focus = false) {
    at = (i + ids.length) % ids.length;
    paint();
    if (focus) chips[at].focus();
    chips[at].scrollIntoView?.({ block: 'nearest', inline: 'nearest' });
    if (await swap(ids[at], html.dataset.theme).catch(() => false)) history.replaceState(history.state, '', skinUrl(location.href, ids[at]));
  }
  row.addEventListener('keydown', (e) => {
    const k = { ArrowRight: 1, ArrowDown: 1, ArrowLeft: -1, ArrowUp: -1 }[e.key];
    if (!k) return;
    e.preventDefault();
    go(at + k, true);
  });
  root.addEventListener('click', (e) => {
    const t = e.target.closest('.li-flavor-try');
    if (t && ids.includes(t.dataset.skin)) go(ids.indexOf(t.dataset.skin));
  });
  const step = tag('div', 'li-flavor-step');
  step.append(button('Previous skin', 'li-flavor-btn', () => go(at - 1)), now, button('Next skin', 'li-flavor-btn', () => go(at + 1)));
  const box = tag('div', 'li-flavor-show');
  box.setAttribute('role', 'group');
  box.setAttribute('aria-label', 'Try a skin');
  row.append(...chips);
  box.append(step, row);
  root.append(box);
  paint();
}

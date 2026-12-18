// REL-13c pantheon: a plugin block {kind:"plugin", name:"pantheon", text} serves
// <div data-island="pantheon"><p>text</p></div>. The island draws a constellation of the
// house organs; hover or focus a star for its sigil, creature and one line (a polite live
// region). Data attributes only: data-stars="Gate:hound:Checks every door;Guide:owl:..."
// (name:creature:line, at most 12). Sigils and positions come from the name (no art needed).
// Level off (reduced motion) = a static grid with every line shown; no star twinkles.
import { watchLevel } from '../kit/motion/level.js';
import { adopt } from '../kit/motion/sheet.js';

const NS = 'http://www.w3.org/2000/svg';
export const CSS = '.pa-on{display:grid;gap:1rem}' +
  '.pa-sky{position:relative;aspect-ratio:16/9;min-block-size:14rem;border-radius:var(--li-radius);overflow:clip;' +
  'background:radial-gradient(ellipse at 50% 40%,color-mix(in srgb,var(--li-accent) 14%,var(--li-bg)),var(--li-bg))}' +
  '.pa-lines{position:absolute;inset:0;inline-size:100%;block-size:100%}' +
  '.pa-lines path{fill:none;stroke:var(--li-accent);stroke-opacity:.35;stroke-width:.3}' +
  '.pa-star{all:unset;position:absolute;inset-inline-start:var(--pa-x);inset-block-start:var(--pa-y);translate:-50% -50%;' +
  'inline-size:2.75rem;block-size:2.75rem;display:grid;place-items:center;cursor:pointer;border-radius:50%}' +
  '.pa-star::before{content:"";inline-size:.6rem;block-size:.6rem;border-radius:50%;background:var(--li-accent);' +
  'box-shadow:0 0 .8rem var(--li-accent)}' +
  '.pa-star:focus-visible{outline:2px solid var(--li-link)}' +
  '.pa-star span{position:absolute;inline-size:1px;block-size:1px;overflow:hidden;clip-path:inset(50%)}' +
  '.pa-tw .pa-star::before{animation:pa-tw 3s ease-in-out infinite alternate;animation-delay:var(--pa-d)}' +
  '@keyframes pa-tw{to{opacity:.45;scale:.8}}' +
  '.pa-card{display:grid;grid-template-columns:auto 1fr;gap:.25rem 1rem;align-items:center;min-block-size:4.5rem;margin:0}' +
  '.pa-card svg,.pa-grid svg{inline-size:3rem;block-size:3rem;grid-row:span 2;stroke:var(--li-accent);fill:none;stroke-width:3}' +
  '.pa-card b,.pa-card i{margin:0}' +
  '.pa-grid{list-style:none;margin:0;padding:0;display:grid;gap:1rem;grid-template-columns:repeat(auto-fit,minmax(min(100%,14rem),1fr))}' +
  '.pa-grid li{display:grid;grid-template-columns:auto 1fr;gap:.25rem .75rem}';

/** Stars from data-stars: [{name, creature, line}], at most 12, empty names dropped. */
export const stars = (attr) => String(attr || '').split(';').slice(0, 12).map((x) => {
  const [name = '', creature = '', ...rest] = x.split(':').map((p) => p.trim());
  return { name: name.slice(0, 40), creature: creature.slice(0, 40), line: rest.join(':').slice(0, 160) };
}).filter((s) => s.name);

/** FNV-1a hash of a string (deterministic layout and sigils). */
export const hash = (s) => {
  let h = 2166136261;
  for (const c of s) h = Math.imul(h ^ c.codePointAt(0), 16777619) >>> 0;
  return h;
};

/** A star's place in percent: spread across the sky by index, jittered by its name. */
export const place = (name, i, n) => {
  const h = hash(name);
  const x = 8 + ((i + 0.5) / n) * 84 + ((h & 255) / 255 - 0.5) * (60 / n);
  const y = 18 + ((h >>> 8) & 255) / 255 * 64;
  return [Math.round(Math.max(6, Math.min(94, x))), Math.round(y)];
};

/** The sigil: a star polygon of 5..8 points through a circle, its step chosen by the name. */
export function sigil(name) {
  const h = hash(name);
  const k = 5 + (h % 4);
  const step = [2, 1, 2 + ((h >>> 4) & 1), 3][k - 5]; // coprime with k: one closed stroke
  const pts = Array.from({ length: k }, (_, i) => {
    const a = (((i * step) % k) / k) * Math.PI * 2 - Math.PI / 2;
    return `${(24 + 20 * Math.cos(a)).toFixed(1)} ${(24 + 20 * Math.sin(a)).toFixed(1)}`;
  });
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('viewBox', '0 0 48 48');
  svg.setAttribute('aria-hidden', 'true');
  const p = document.createElementNS(NS, 'path');
  p.setAttribute('d', `M${pts.join('L')}Z`);
  svg.append(p);
  return svg;
}

const tag = (t, text) => Object.assign(document.createElement(t), { textContent: text });

function sky(list, show) {
  const box = document.createElement('div');
  box.className = 'pa-sky';
  const lines = document.createElementNS(NS, 'svg');
  lines.setAttribute('class', 'pa-lines');
  lines.setAttribute('viewBox', '0 0 100 100');
  lines.setAttribute('preserveAspectRatio', 'none');
  lines.setAttribute('aria-hidden', 'true');
  const at = list.map((s, i) => place(s.name, i, list.length));
  const path = document.createElementNS(NS, 'path');
  path.setAttribute('d', at.map(([x, y], i) => `${i ? 'L' : 'M'}${x} ${y}`).join(''));
  lines.append(path);
  box.append(lines);
  list.forEach((s, i) => {
    const b = document.createElement('button');
    b.type = 'button';
    b.className = 'pa-star';
    b.style.setProperty('--pa-x', `${at[i][0]}%`);
    b.style.setProperty('--pa-y', `${at[i][1]}%`);
    b.style.setProperty('--pa-d', `${(hash(s.name) % 3000) / 1000}s`);
    b.append(tag('span', s.name));
    for (const ev of ['pointerenter', 'focus', 'click']) b.addEventListener(ev, () => show(s));
    box.append(b);
  });
  return box;
}

function grid(list) {
  const ul = document.createElement('ul');
  ul.className = 'pa-grid';
  for (const s of list) {
    const li = document.createElement('li');
    li.append(sigil(s.name), tag('b', `${s.name}${s.creature ? `, the ${s.creature}` : ''}`), tag('span', s.line));
    ul.append(li);
  }
  return ul;
}

export default function pantheon(el) {
  const list = stars(el.dataset.stars);
  if (!list.length || el.querySelector('.pa-sky,.pa-grid')) return null;
  adopt('pantheon', CSS);
  el.classList.add('pa-on');
  const card = document.createElement('p');
  card.className = 'pa-card';
  card.setAttribute('aria-live', 'polite');
  const show = (s) => card.replaceChildren(sigil(s.name), tag('b', s.name), tag('i', [s.creature, s.line].filter(Boolean).join(': ')));
  let view = null;
  const stop = watchLevel(el, (l) => {
    view?.remove();
    card.remove();
    el.classList.toggle('pa-tw', l === 'full');
    if (l === 'off') return el.append((view = grid(list)));
    el.append((view = sky(list, show)), card);
    show(list[0]);
  });
  return () => stop();
}

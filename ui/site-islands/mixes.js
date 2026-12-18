// Mix cards (DS-25): server cards with a real <button data-provider data-media>; nothing
// third-party loads until a press, then embed.js builds the player; one plays at a time.
// Genre chips become an aria-pressed filter row. With data-bar the player sits in a fixed
// mini bar; for widget providers (WIDGETS mirrors content's mix_list::WIDGETS, the page CSP
// allows only those) it keeps mix + position in sessionStorage for a Resume press (never
// autoplay). Widget PLAY/PAUSE/FINISH/PROGRESS -> data-state + --li-pos (bar + card) only.
import { player } from './embed.js';
import sheen from './motion-sheen.js';
import micro from '../kit/motion/micro.js';

export const WIDGETS = { soundcloud: 'https://w.soundcloud.com' };
export const KEY = 'li-mixbar';
const on = { card: null, btn: null };

/** Filter keys present on the cards, in first-seen order. */
export function genres(cards) {
  const seen = [];
  for (const c of cards) for (const g of (c.dataset.genres || '').split('|')) if (g && !seen.includes(g)) seen.push(g);
  return seen;
}

function frame(src, title) {
  const f = document.createElement('iframe');
  Object.assign(f, { src, title, loading: 'eager', referrerPolicy: 'strict-origin-when-cross-origin', tabIndex: 0 });
  f.allow = 'autoplay; encrypted-media';
  return f;
}

function filter(root, cards) {
  const keys = genres(cards);
  if (keys.length < 2) return;
  const row = document.createElement('div');
  row.className = 'li-mix-filter';
  row.setAttribute('role', 'group');
  row.setAttribute('aria-label', 'Filter by genre');
  const pick = (key) => {
    for (const b of row.children) b.setAttribute('aria-pressed', String(b.dataset.key === key));
    for (const c of cards) c.hidden = !!key && !(c.dataset.genres || '').split('|').includes(key);
  };
  for (const [key, label] of [['', 'All'], ...keys.map((k) => [k, k])]) {
    const b = document.createElement('button');
    Object.assign(b, { type: 'button', textContent: label });
    b.dataset.key = key;
    b.addEventListener('click', () => pick(key));
    row.append(b);
  }
  root.querySelector('.li-mix-list').before(row);
  pick('');
}
let widgetJs;
function widgetApi(origin) {
  widgetJs ??= new Promise((ok, no) => {
    const s = document.createElement('script');
    Object.assign(s, { src: `${origin}/player/api.js`, async: true, onload: () => ok(window.SC), onerror: no });
    document.head.append(s);
  });
  return widgetJs;
}

function save(state) {
  try { state ? sessionStorage.setItem(KEY, JSON.stringify(state)) : sessionStorage.removeItem(KEY); } catch { /* private mode */ }
}
export function saved() {
  try { return JSON.parse(sessionStorage.getItem(KEY) || 'null'); } catch { return null; }
}

/** The fixed mini bar (one per page): a slot for the player and a Close button. */
function bar() {
  let b = document.querySelector('.li-mixbar');
  if (b) return b;
  b = document.createElement('div');
  b.className = 'li-mixbar';
  b.setAttribute('role', 'region');
  b.setAttribute('aria-label', 'Mini player');
  const close = document.createElement('button');
  Object.assign(close, { type: 'button', textContent: 'Close' });
  close.addEventListener('click', () => { save(null); b.remove(); });
  const eq = Object.assign(document.createElement('span'), { className: 'li-mixbar-eq', ariaHidden: 'true' });
  eq.append(...[0, 1, 2].map(() => document.createElement('i')));
  b.append(document.createElement('div'), eq, close);
  document.body.append(b);
  return b;
}

/** Player state onto the bar and the card it came from (ring, progress, idle bars). */
export function mark(b, card, state, pos) {
  for (const el of [b, card].filter(Boolean)) {
    if (state) el.dataset.state = state;
    if (pos != null) el.style.setProperty('--li-pos', String(Math.min(1, Math.max(0, +pos || 0))));
  }
}

function playInBar(m, at = 0, card = null) {
  const src = player(m.provider, m.media);
  if (!src) return;
  const f = frame(src, `Player: ${m.title}`);
  const b = bar();
  b.firstChild.replaceChildren(f);
  for (const c of document.querySelectorAll('.li-mix[data-state]')) delete c.dataset.state;
  save({ ...m, at });
  f.focus({ preventScroll: true });
  const origin = WIDGETS[m.provider];
  if (!origin) return;
  widgetApi(origin).then((SC) => {
    const w = SC?.Widget?.(f);
    if (!w) return;
    const E = SC.Widget.Events;
    w.bind(E.READY, () => at > 0 && w.seekTo(at));
    w.bind(E.PLAY, () => mark(b, card, 'playing'));
    w.bind(E.PAUSE, () => mark(b, card, 'paused'));
    w.bind(E.FINISH, () => mark(b, card, 'done', 1));
    w.bind(E.PLAY_PROGRESS, (e) => (mark(b, card, null, e?.relativePosition), save({ ...m, at: Math.floor(e?.currentPosition || 0) })));
  }).catch(() => {}); // the plain player still plays
}

function restore() {
  const m = saved();
  if (!m || document.querySelector('.li-mixbar') || !player(m.provider, m.media)) return;
  const b = bar();
  const resume = document.createElement('button');
  Object.assign(resume, { type: 'button', textContent: `Resume: ${m.title}` });
  resume.addEventListener('click', () => playInBar(m, m.at || 0), { once: true });
  b.firstChild.replaceChildren(resume);
}

function playInCard(card, btn, m) {
  const src = player(m.provider, m.media);
  if (!src) return;
  if (on.card && on.card !== card) on.card.querySelector('iframe')?.replaceWith(on.btn);
  const f = frame(src, `Player: ${m.title}`);
  btn.replaceWith(f);
  Object.assign(on, { card, btn });
  f.focus({ preventScroll: true });
}

export default function mixes(root) {
  const cards = [...root.querySelectorAll('.li-mix')];
  const withBar = root.hasAttribute('data-bar');
  filter(root, cards);
  for (const c of cards) c.dataset.sheen = ''; // hover light rides the sheen island
  micro(root, 'mixes'), sheen(root);
  for (const card of cards) {
    const btn = card.querySelector('button.li-mix-play');
    if (!btn) continue;
    const m = { provider: btn.dataset.provider, media: btn.dataset.media,
      title: card.querySelector('.li-mix-title')?.textContent || 'Mix' };
    btn.addEventListener('click', () => (withBar ? playInBar(m, 0, card) : playInCard(card, btn, m)));
  }
  if (withBar) restore();
}

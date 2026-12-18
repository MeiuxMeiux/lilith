// Motion setting: upgrades a server [data-island="motion-level"] into three li buttons
// (full / calm / off, aria-pressed; no native radio). Server buttons [data-level] keep their
// labels; missing ones are made. A choice is stored and every live island follows at once.
import { LEVELS, choose, siteLevel } from '../kit/motion/level.js';

const LABEL = { full: 'Full motion', calm: 'Calm', off: 'Motion off' };

export default function level(el) {
  el.setAttribute('role', 'group');
  const btn = (v) => {
    let b = el.querySelector(`button[data-level="${v}"]`);
    if (!b) {
      b = document.createElement('button');
      b.type = 'button';
      b.className = 'li-btn';
      b.dataset.level = v;
      b.textContent = LABEL[v];
      el.append(b);
    }
    return b;
  };
  const bs = LEVELS.map(btn);
  const sync = () => {
    const now = siteLevel(el);
    for (const b of bs) b.setAttribute('aria-pressed', String(b.dataset.level === now));
  };
  for (const b of bs) b.addEventListener('click', () => (choose(b.dataset.level), sync()));
  document.addEventListener('li-motion', sync);
  sync();
  return () => document.removeEventListener('li-motion', sync);
}

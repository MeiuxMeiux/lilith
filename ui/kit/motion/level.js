// Site motion level: full | calm | off. The skin token (data-li-motion = none|subtle|lively on
// an ancestor) sets the base; the owner's site default (<html data-li-motion-default>, admin
// setting) beats it; a visitor choice (localStorage) overrides both; reduced motion forces off. At off every island holds a designed still frame: nothing runs, nothing hides.
export const LEVELS = ['full', 'calm', 'off'];
export const SCALE = { off: 0, calm: 1, full: 2 };
const SKIN = { none: 'off', subtle: 'calm', lively: 'full' };
const KEY = 'li-motion';
const EV = 'li-motion';
const mq = () => globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');

/** The visitor's stored choice, or null. */
export function chosen() {
  try {
    const v = localStorage.getItem(KEY);
    return LEVELS.includes(v) ? v : null;
  } catch {
    return null;
  }
}

/** Store (or clear, for anything not a level) the visitor's choice; live islands follow. */
export function choose(v) {
  try {
    if (LEVELS.includes(v)) localStorage.setItem(KEY, v);
    else localStorage.removeItem(KEY);
  } catch { /* storage off: this page only */ }
  document.dispatchEvent(new CustomEvent(EV, { detail: v }));
}

/** Save-data or a weak device: ambient layers stay off. */
export function lowPower() {
  const n = globalThis.navigator || {};
  return !!n.connection?.saveData || (n.hardwareConcurrency || 8) <= 2 || (n.deviceMemory || 8) <= 2;
}

/** Effective level for an element right now. */
export function siteLevel(el) {
  if (mq()?.matches) return 'off';
  const skin = el?.closest?.('[data-li-motion]')?.getAttribute('data-li-motion');
  const own = globalThis.document?.documentElement?.getAttribute('data-li-motion-default');
  return chosen() || (LEVELS.includes(own) ? own : SKIN[skin]) || 'calm';
}

/** cb(level, scale) now and whenever it changes (reduced motion or a visitor choice). */
export function watchLevel(el, cb) {
  let last;
  const on = () => {
    const l = siteLevel(el);
    if (l !== last) cb((last = l), SCALE[l]);
  };
  const m = mq();
  on();
  m?.addEventListener?.('change', on);
  document.addEventListener(EV, on);
  return () => {
    m?.removeEventListener?.('change', on);
    document.removeEventListener(EV, on);
  };
}

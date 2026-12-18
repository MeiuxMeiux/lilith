// Skin motion preset (skin.toml [motion_preset] -> custom properties on :root): the hero <h1>
// takes --li-fx-heading, any other page-title <h1> --li-fx-subheading, only where no block set
// an effect of its own (already inside <li-textfx>). The real heading stays (LCP painted as
// served); textfx plays a canvas over it, paused off-screen. Level off / reduced motion = the
// plain heading, which is the held final frame; textfx is not even loaded. Section h2s never
// get a chain. Lazy: islands.js imports this only when a preset chain is set.
import { siteLevel } from '../kit/motion/level.js';

/** The li-textfx registry names (kept equal by test); a chain uses these only. */
export const EFFECTS = ['type', 'scramble', 'cascade', 'wipe', 'dissolve', 'glitch', 'dust'];
export const MAX_CHAIN = 3;

/** A custom-property chain ('"wipe+dust"') -> 'wipe+dust', or '' when unknown/too long/repeated. */
export function parse(raw) {
  const s = String(raw ?? '').trim().replace(/^["']|["']$/g, '').trim().toLowerCase();
  if (!s) return '';
  const parts = s.split('+');
  const ok = parts.length <= MAX_CHAIN &&
    parts.every((p, i) => EFFECTS.includes(p) && parts.indexOf(p) === i);
  return ok ? s : '';
}

/** The preset chains as served by the skin sheet. */
export function preset(root = document.documentElement) {
  const cs = getComputedStyle(root);
  return { heading: parse(cs.getPropertyValue('--li-fx-heading')),
    subheading: parse(cs.getPropertyValue('--li-fx-subheading')) };
}

/** Wrap each eligible <h1> in <li-textfx effect>; returns the wrappers made. */
export function wrap(doc, p) {
  const made = [];
  for (const h of doc.querySelectorAll('h1')) {
    if (h.closest('li-textfx')) continue; // the block chose its own effect
    const effect = h.closest('.li-hero') ? p.heading : p.subheading;
    if (!effect) continue;
    const fx = doc.createElement('li-textfx');
    fx.setAttribute('effect', effect);
    fx.dataset.preset = '';
    h.before(fx);
    fx.append(h);
    made.push(fx);
  }
  return made;
}

/** Island entry: el is the page root the loader hands over. */
export default async function motionPreset(el = document.body) {
  if (siteLevel(el) === 'off') return [];
  const made = wrap(el.ownerDocument || document, preset());
  if (!made.length) return made;
  const { default: upgrade } = await import('./textfx.js');
  for (const fx of made) upgrade(fx);
  return made;
}

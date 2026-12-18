// textfx island: an aria-hidden canvas paints over the served heading, which keeps its text.
// Reduced motion = final frame; off-screen = paused; no 2d context or wrapped = plain. CSSOM only.
import { player, PAD_EM } from '../kit/textfx/player.js';
import { watchReduced, watchVisible } from '../kit/motion/gate.js';
import '../kit/textfx/effects.js';

const LINE = 1.8; // taller than this many font sizes = wrapped text: leave it plain

function measure(el, h) {
  const cs = getComputedStyle(h);
  const size = parseFloat(cs.fontSize) || 16;
  const r = document.createRange?.();
  r?.selectNodeContents(h);
  const box = r?.getBoundingClientRect?.() ?? h.getBoundingClientRect();
  const host = el.getBoundingClientRect();
  return {
    size,
    box,
    left: (box.left || 0) - (host.left || 0),
    top: (box.top || 0) - (host.top || 0),
    font: `${cs.fontStyle || 'normal'} ${cs.fontWeight || '400'} ${cs.fontSize || '16px'} ${cs.fontFamily || 'sans-serif'}`,
    ink: cs.color,
    accent: getComputedStyle(el).getPropertyValue('--li-accent').trim(),
  };
}

/** Island entry: the loader calls this with each `[data-island="textfx"]` element. */
export default function upgrade(el) {
  const h = el.querySelector('h1,h2,h3,h4,h5,h6');
  const text = (h?.textContent || '').trim();
  if (!h || !text || el.querySelector('canvas')) return null;
  const m = measure(el, h);
  if (m.box.height && m.box.height > m.size * LINE) return null;
  const canvas = document.createElement('canvas');
  canvas.setAttribute('aria-hidden', 'true');
  let run = null;
  let shown = false;
  const build = (still) => {
    run?.pause();
    run = player(canvas, {
      text, effect: el.getAttribute('effect') || 'type', seed: el.getAttribute('seed') || '0',
      still, font: m.font, size: m.size, width: m.box.width, height: m.box.height,
      ink: m.ink, accent: m.accent,
    });
    if (run && shown) run.play();
    return run;
  };
  if (!build(false)) return null; // no canvas: the heading stays as served
  const pad = m.size * PAD_EM;
  const w = Math.max(1, Math.ceil((m.box.width || 0) + pad * 2));
  const dpr = canvas.width / w || 1;
  // Each side's overhang stops at the viewport edge (a long word at 320).
  const k = (n) => Math.max(0, Math.min(pad, n));
  const x = el.getBoundingClientRect().left + m.left;
  const l = k(x);
  const r = k(document.documentElement.clientWidth - x - m.box.width);
  const clip = document.createElement('span');
  Object.assign(el.style, { position: 'relative', display: 'block' });
  Object.assign(clip.style, {
    position: 'absolute', overflow: 'hidden', pointerEvents: 'none',
    left: `${m.left - l}px`, top: `${m.top - pad}px`, width: `${m.box.width + l + r}px`, height: `${canvas.height / dpr}px`,
  });
  Object.assign(canvas.style, { position: 'absolute', left: `${l - pad}px`, width: `${w}px`, height: '100%' });
  h.style.color = 'transparent'; // keeps its box, stays selectable; the canvas paints
  clip.append(canvas);
  el.append(clip);
  const stopR = watchReduced((reduced) => build(reduced));
  const stopV = watchVisible(el, (v) => {
    shown = v;
    if (v) run?.play();
    else run?.pause();
  });
  return () => {
    stopR();
    stopV();
    run?.pause();
  };
}

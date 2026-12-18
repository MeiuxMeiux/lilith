// li-textfx player: binds a canvas to frame() and a pausable rAF clock. The clock only
// advances while playing (on-screen); still = draw the final frame once and never loop.
// Draws into an OffscreenCanvas buffer when available, then blits to the visible canvas.
import { frame } from './registry.js';
import { layout, paint } from './draw.js';
import { MAX_DPR } from '../motion/gate.js';

export const PAD_EM = 0.75; // canvas overhang per side, matches textfx.css
const HOLD = 900; // ms the final text rests before a loop restarts

/** Build a player or return null when the canvas has no 2d context. */
export function player(canvas, o) {
  const g = canvas.getContext?.('2d');
  if (!g) return null;
  const { text, effect, seed, still, loop = false } = o;
  const d = Math.max(100, Number(o.duration) || 1600);
  const dpr = Math.min(MAX_DPR, globalThis.devicePixelRatio || 1);
  const size = o.size || 16;
  const pad = size * PAD_EM;
  const Off = globalThis.OffscreenCanvas;
  g.font = o.font;
  const L = layout(g, text);
  const w = Math.ceil((o.width || L.width) + pad * 2);
  const h = Math.ceil((o.height || size * 1.4) + pad * 2);
  canvas.width = w * dpr;
  canvas.height = h * dpr;
  let buf = canvas;
  let b = g;
  try {
    const off = Off ? new Off(w * dpr, h * dpr) : null;
    const ob = off?.getContext('2d');
    if (ob) [buf, b] = [off, ob];
  } catch {
    /* no usable OffscreenCanvas: draw straight to the visible canvas */
  }
  b.setTransform?.(dpr, 0, 0, dpr, 0, 0);
  b.font = o.font;
  b.textBaseline = 'middle';
  b.textAlign = 'left';
  const style = { size, pad, base: h / 2, ink: o.ink, accent: o.accent || o.ink };

  const draw = (t) => {
    paint(b, frame(text, effect, t, seed), L, style, w, h);
    if (buf !== canvas) {
      g.clearRect(0, 0, canvas.width, canvas.height);
      g.drawImage(buf, 0, 0);
    }
  };

  let id = 0;
  let last = 0;
  let el = 0;
  let done = false;
  const tick = (now) => {
    id = 0;
    el += last ? Math.min(100, now - last) : 16;
    last = now;
    if (el >= d && !loop) {
      done = true;
      return draw(1);
    }
    if (el >= d + HOLD) el = 0;
    draw(Math.min(1, el / d));
    id = requestAnimationFrame(tick);
  };

  draw(still ? 1 : 0);
  return {
    play() {
      if (still || done || id) return;
      last = 0;
      id = requestAnimationFrame(tick);
    },
    pause() {
      if (id) cancelAnimationFrame(id);
      id = 0;
    },
    get running() {
      return id !== 0;
    },
  };
}

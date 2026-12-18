// Particle field on a 2D canvas: capped count, capped DPR, loop only while visible.
import { MAX_DPR, MAX_PARTICLES, loop } from './gate.js';

export function field(canvas, { count = 48, scale = 1, color = () => '' } = {}) {
  const n = Math.max(0, Math.min(MAX_PARTICLES, Math.round(count * scale)));
  const ctx = canvas.getContext?.('2d');
  const ps = Array.from({ length: n }, () => ({
    x: Math.random(), y: Math.random(), r: 1 + Math.random() * 1.5,
    vx: (Math.random() - 0.5) * 0.00002, vy: (Math.random() - 0.5) * 0.00002,
  }));
  const size = () => {
    const dpr = Math.min(globalThis.devicePixelRatio || 1, MAX_DPR);
    canvas.width = Math.max(1, Math.round((canvas.clientWidth || 300) * dpr));
    canvas.height = Math.max(1, Math.round((canvas.clientHeight || 150) * dpr));
  };
  const draw = (dt) => {
    if (!ctx) return;
    const { width: w, height: h } = canvas;
    ctx.clearRect(0, 0, w, h);
    ctx.fillStyle = color() || 'currentColor';
    for (const p of ps) {
      p.x = (p.x + p.vx * dt + 1) % 1;
      p.y = (p.y + p.vy * dt + 1) % 1;
      ctx.beginPath();
      ctx.arc(p.x * w, p.y * h, p.r * (w / (canvas.clientWidth || w)), 0, 6.2832);
      ctx.fill();
    }
  };
  size();
  const l = loop(draw);
  return {
    count: n,
    start: () => n && l.start(),
    stop: () => l.stop(),
    resize: size,
    get running() {
      return l.running;
    },
  };
}

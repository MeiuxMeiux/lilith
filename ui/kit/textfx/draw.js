// li-textfx canvas painter. Ops come from frame(); this maps glyph units to pixels.
// Colours arrive as resolved values of --li-* tokens; nothing here names a colour.

/** Glyph x positions (prefix widths) for the plain text in the context's current font. */
export function layout(g, text) {
  const chars = Array.from(String(text ?? ''));
  const xs = [0];
  let acc = '';
  for (const ch of chars) {
    acc += ch;
    xs.push(g.measureText(acc).width);
  }
  return { xs, width: xs[xs.length - 1] };
}

/** Pixel x of a (fractional) glyph index. */
function at(L, u) {
  const last = L.xs.length - 1;
  if (last < 1) return 0;
  const i = Math.max(0, Math.min(last - 1, Math.floor(u)));
  const w = L.xs[i + 1] - L.xs[i];
  return L.xs[i] + (u - i) * w;
}

/**
 * Paint one frame. o = { size (px font size), pad (px), base (baseline px), ink, accent }.
 * Clears first; skips ops with alpha 0.
 */
export function paint(g, ops, L, o, w, h) {
  g.clearRect(0, 0, w, h);
  for (const op of ops) {
    if (!(op.a > 0)) continue;
    g.globalAlpha = Math.min(1, op.a);
    if (op.op === 'glyph') {
      const cw = (L.xs[op.i + 1] ?? L.width) - (L.xs[op.i] ?? L.width);
      g.fillStyle = op.tone ? o.accent : o.ink;
      g.fillText(op.ch, o.pad + (L.xs[op.i] ?? L.width) + op.dx * cw, o.base + op.dy * o.size);
    } else if (op.op === 'dot') {
      g.fillStyle = o.accent;
      g.beginPath();
      g.arc(o.pad + at(L, op.x), o.base + op.y * o.size, Math.max(0.5, op.r * o.size), 0, Math.PI * 2);
      g.fill();
    }
  }
  g.globalAlpha = 1;
}

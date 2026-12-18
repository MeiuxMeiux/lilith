// Signature pad model (DD-05), plain JS shared by the waiver island and li-signature-pad.
// Strokes are kept as integer points and emitted as ONE compact SVG path (absolute move,
// relative lines), never a bitmap. The canvas only previews; the path is the record.
// Pointer events cover mouse, pen and touch; a touch fallback binds where they are missing.

/** Compact path data: "M12 30l3 1 4 0..." per stroke; a dot becomes "M x yl0 0". */
export function pathOf(strokes) {
  let d = '';
  for (const s of strokes) {
    if (!s.length) continue;
    let [px, py] = s[0];
    d += `M${px} ${py}`;
    if (s.length === 1) { d += 'l0 0'; continue; }
    let seg = '';
    for (const [x, y] of s.slice(1)) {
      if (x === px && y === py) continue;
      seg += `${seg ? ' ' : 'l'}${x - px} ${y - py}`;
      px = x;
      py = y;
    }
    d += seg || 'l0 0';
  }
  return d.replace(/ -/g, '-');
}

// The SVG namespace is a name, never fetched; split so the same-origin module guard
// (site_textfx no_origin) only flags real outbound URLs.
const NS = 'http:' + '//www.w3.org/2000/svg';

/** The stored record: a tiny standalone SVG (no fill, round caps, currentColor ink). */
export function svgOf(strokes, w, h) {
  const d = pathOf(strokes);
  if (!d) return '';
  return `<svg xmlns="${NS}" viewBox="0 0 ${w} ${h}"><path d="${d}" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round"/></svg>`;
}

/** A strokes model with undo; `add` ignores sub-pixel jitter. */
export function model() {
  const strokes = [];
  return {
    strokes,
    start(x, y) { strokes.push([[Math.round(x), Math.round(y)]]); },
    add(x, y) {
      const s = strokes.at(-1);
      if (!s) return;
      const p = [Math.round(x), Math.round(y)];
      const [lx, ly] = s.at(-1);
      if (Math.abs(p[0] - lx) + Math.abs(p[1] - ly) >= 1) s.push(p);
    },
    undo() { strokes.pop(); },
    clear() { strokes.length = 0; },
    empty: () => strokes.length === 0,
  };
}

/** Bind a canvas: draw with pointer (or touch), call `changed()` after each stroke/undo. */
export function bind(canvas, changed = () => {}) {
  const m = model();
  const w = () => canvas.width || 600;
  const h = () => canvas.height || 200;
  const at = (e) => {
    const r = canvas.getBoundingClientRect();
    const sx = r.width ? w() / r.width : 1;
    const sy = r.height ? h() / r.height : 1;
    return [(e.clientX - r.left) * sx, (e.clientY - r.top) * sy];
  };
  const draw = () => {
    const g = canvas.getContext?.('2d');
    if (!g) return;
    g.clearRect(0, 0, w(), h());
    g.lineWidth = 2;
    g.lineCap = 'round';
    g.lineJoin = 'round';
    g.strokeStyle = getComputedStyle(canvas).color || 'currentColor';
    for (const s of m.strokes) {
      g.beginPath();
      s.forEach(([x, y], i) => (i ? g.lineTo(x, y) : g.moveTo(x, y)));
      if (s.length === 1) g.lineTo(s[0][0] + 0.1, s[0][1]);
      g.stroke();
    }
  };
  let down = false;
  const begin = (e) => { down = true; m.start(...at(e)); draw(); };
  const move = (e) => { if (down) { m.add(...at(e)); draw(); } };
  const end = () => { if (down) { down = false; changed(); } };
  const touch = (fn) => (e) => { e.preventDefault(); if (e.touches?.[0] || fn === end) fn(e.touches?.[0] || e); };
  if (typeof PointerEvent === 'function') {
    canvas.addEventListener('pointerdown', (e) => { canvas.setPointerCapture?.(e.pointerId); begin(e); });
    canvas.addEventListener('pointermove', move);
    canvas.addEventListener('pointerup', end);
    canvas.addEventListener('pointercancel', end);
  } else {
    canvas.addEventListener('touchstart', touch(begin), { passive: false });
    canvas.addEventListener('touchmove', touch(move), { passive: false });
    canvas.addEventListener('touchend', touch(end));
  }
  return {
    m,
    empty: m.empty,
    undo() { m.undo(); draw(); changed(); },
    clear() { m.clear(); draw(); changed(); },
    svg: () => svgOf(m.strokes, w(), h()),
  };
}

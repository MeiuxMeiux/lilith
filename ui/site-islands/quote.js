// Quote island over the skin's section.li-quote (lilith-skin render/quote.rs): a custom hour
// slider (div[role=slider] + minus/plus buttons, step 1 h, clamped min..max) that re-prices
// subtotal, gratuity and total live. Integer cents, gratuity rounded half to even (same rule as
// the server). Nothing native: no range, select or number input.

export const clamp = (n, lo, hi) => Math.min(hi, Math.max(lo, Math.round(Number(n)) || lo));

export function bpsOf(cents, bps) {
  const n = cents * bps, q = Math.floor(n / 10000), r = n - q * 10000;
  return q + (2 * r > 10000 || (2 * r === 10000 && q % 2 === 1) ? 1 : 0);
}

export function price(rate, hours, bps) {
  const sub = rate * hours, tip = bpsOf(sub, bps);
  return { sub, tip, total: sub + tip };
}

export function money(c) {
  const d = String(Math.floor(c / 100)).replace(/\B(?=(\d{3})+$)/g, ','), r = c % 100;
  return `$${d}${r ? `.${String(r).padStart(2, '0')}` : ''}`;
}

export const label = (rate, h, bps) => {
  const p = price(rate, h, bps);
  return `${h} hour${h === 1 ? '' : 's'}: ${money(p.sub)} + ${money(p.tip)} gratuity = ${money(p.total)}`;
};

// The key a slider answers to: the new hours, or null for a key it ignores.
export function keyHours(key, h, lo, hi) {
  const to = { ArrowRight: h + 1, ArrowUp: h + 1, ArrowLeft: h - 1, ArrowDown: h - 1, PageUp: h + 4, PageDown: h - 4, Home: lo, End: hi }[key];
  return to === undefined ? null : clamp(to, lo, hi);
}

const h = (tag, props = {}, ...kids) => {
  const e = Object.assign(document.createElement(tag), props);
  e.append(...kids);
  return e;
};

export default function quote(root) {
  if (root.dataset.ready || !root.matches('.li-quote')) return null;
  const d = root.dataset;
  const [rate, lo, hi, bps] = [+d.rate, +d.min, +d.max, +d.bps];
  if (![rate, lo, hi, bps].every(Number.isFinite) || lo > hi) return null;
  d.ready = '1';
  let at = lo;
  const line = root.querySelector('[data-quote-line]');
  line.setAttribute('aria-live', 'polite');
  line.setAttribute('aria-atomic', 'true');
  const minus = h('button', { type: 'button', className: 'li-quote-step', textContent: '−' });
  const plus = h('button', { type: 'button', className: 'li-quote-step', textContent: '+' });
  minus.setAttribute('aria-label', 'One hour less');
  plus.setAttribute('aria-label', 'One hour more');
  const thumb = h('div', { className: 'li-quote-thumb', tabIndex: 0 });
  thumb.setAttribute('role', 'slider');
  thumb.setAttribute('aria-label', 'Hours');
  thumb.setAttribute('aria-valuemin', String(lo));
  thumb.setAttribute('aria-valuemax', String(hi));
  const track = h('div', { className: 'li-quote-track' }, h('div', { className: 'li-quote-fill' }), thumb);
  root.append(h('div', { className: 'li-quote-slider' }, minus, track, plus));
  const set = (n) => {
    at = clamp(n, lo, hi);
    track.style.setProperty('--li-quote-pos', hi === lo ? '0' : String((at - lo) / (hi - lo)));
    thumb.setAttribute('aria-valuenow', String(at));
    thumb.setAttribute('aria-valuetext', label(rate, at, bps));
    line.textContent = label(rate, at, bps);
    minus.disabled = at <= lo;
    plus.disabled = at >= hi;
    root.dataset.hours = String(at);
  };
  const from = (e) => {
    const r = track.getBoundingClientRect();
    set(lo + ((e.clientX - r.left) / (r.width || 1)) * (hi - lo));
  };
  let drag = false;
  track.addEventListener('pointerdown', (e) => {
    drag = true;
    track.setPointerCapture?.(e.pointerId);
    thumb.focus({ preventScroll: true });
    from(e);
  });
  track.addEventListener('pointermove', (e) => drag && from(e));
  for (const t of ['pointerup', 'pointercancel']) track.addEventListener(t, () => { drag = false; });
  thumb.addEventListener('keydown', (e) => {
    const n = keyHours(e.key, at, lo, hi);
    if (n === null) return;
    e.preventDefault();
    set(n);
  });
  minus.addEventListener('click', () => set(at - 1));
  plus.addEventListener('click', () => set(at + 1));
  set(lo);
  return { set, get hours() { return at; } };
}

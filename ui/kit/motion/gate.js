// Shared gates for li-motion: effective level, off-screen pausing, a pausable rAF loop.
// Intensity scale per skin preset (skin.toml motion = none|subtle|lively).
export const SCALE = { none: 0, subtle: 1, lively: 2 };
export const MAX_DPR = 2; // canvas pixel ratio cap
export const MAX_PARTICLES = 120; // particle-field count cap

export function levelOf(el, attr) {
  const v = attr || el.closest?.('[data-li-motion]')?.getAttribute('data-li-motion') || 'subtle';
  return v in SCALE ? v : 'subtle';
}

/** Live prefers-reduced-motion: cb(reduced) now and on change. Returns a stop fn. */
export function watchReduced(cb) {
  const mq = globalThis.matchMedia?.('(prefers-reduced-motion: reduce)');
  if (!mq) return cb(false) ?? (() => {});
  const on = () => cb(mq.matches);
  on();
  mq.addEventListener?.('change', on);
  return () => mq.removeEventListener?.('change', on);
}

/** IntersectionObserver wrapper: cb(visible). Without IO, treat as visible. */
export function watchVisible(el, cb) {
  if (typeof IntersectionObserver === 'undefined') return cb(true) ?? (() => {});
  const io = new IntersectionObserver((es) => cb(es[es.length - 1].isIntersecting));
  io.observe(el);
  return () => io.disconnect();
}

/** rAF loop that only runs between start() and stop(). fn(dtMs). */
export function loop(fn) {
  let id = 0;
  let last = 0;
  const tick = (t) => {
    fn(last ? t - last : 16);
    last = t;
    id = requestAnimationFrame(tick);
  };
  return {
    start() {
      if (!id) id = requestAnimationFrame(tick);
    },
    stop() {
      if (id) cancelAnimationFrame(id);
      id = 0;
      last = 0;
    },
    get running() {
      return id !== 0;
    },
  };
}

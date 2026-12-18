// One IntersectionObserver shared by every site motion island: observe(el, cb(visible)).
// One callback per element; without IO everything counts as visible (nothing stays hidden).
let io = null;
const subs = new Map();

export function observe(el, cb) {
  if (typeof IntersectionObserver === 'undefined') {
    cb(true);
    return () => {};
  }
  io ??= new IntersectionObserver((es) => {
    for (const e of es) subs.get(e.target)?.(e.isIntersecting);
  });
  subs.set(el, cb);
  io.observe(el);
  return () => {
    subs.delete(el);
    io?.unobserve(el);
  };
}

/** Observer count, for tests: always 0 or 1. */
export const observers = () => (io ? 1 : 0);
/** Tests only: forget the shared observer. */
export function reset() {
  io = null;
  subs.clear();
}

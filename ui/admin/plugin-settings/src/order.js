// Order fields (`x-lilith-order`): the value is the option keys in display order. Saved
// keys come first (unknown ones dropped), the rest follow in schema order.
// reorder mirrors pages/src/gallery.js; a shared module would be hoisted into the eager
// admin core, so each lazy panel keeps its own copy.

/** Move item `from` to index `to`; same array when nothing moves. */
export function reorder(xs, from, to) {
  if (from === to || from < 0 || to < 0 || from >= xs.length || to >= xs.length) return xs;
  const next = [...xs];
  next.splice(to, 0, next.splice(from, 1)[0]);
  return next;
}

/** The full option list in the saved order. */
export function ordered(f, v) {
  const saved = (Array.isArray(v) ? v : []).filter((x, i, a) => f.options.includes(x) && a.indexOf(x) === i);
  return [...saved, ...f.options.filter((o) => !saved.includes(o))];
}

const isSet = (v) => v !== undefined && v !== null && v !== '' && !(Array.isArray(v) && !v.length);

/** The rows to show: `f.linked` options (sibling properties) only when their sibling holds a value. */
export function shown(f, v, siblings) {
  const linked = f.linked ?? [];
  return ordered(f, v).filter((o) => !linked.includes(o) || isSet(siblings?.[o]));
}

/** Saved order after a move among the shown rows: shown first, then the hidden ones as they were. */
export function moved(f, v, next) {
  return [...next, ...ordered(f, v).filter((o) => !next.includes(o))];
}

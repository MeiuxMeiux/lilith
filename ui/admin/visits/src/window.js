// Virtual window for long tables: past LIMIT rows only the rows in view (plus OVERSCAN on
// each side) are in the DOM; spacers above and below keep the scroll height true. Rows are
// a fixed ROW px tall (the css pins it). Pure.
export const LIMIT = 200;
export const ROW = 32;
export const VIEW = 12; // rows the scroller shows (max-block-size = VIEW * ROW)
export const OVERSCAN = 6;

/** Which rows to render for a scroll offset: { start, end, before, after } (px spacers). */
export function slice(count, scrollTop = 0, view = VIEW) {
  if (count <= LIMIT) return { start: 0, end: count, before: 0, after: 0 };
  const first = Math.min(Math.max(0, Math.floor(scrollTop / ROW)), Math.max(0, count - view));
  const start = Math.max(0, first - OVERSCAN);
  const end = Math.min(count, first + view + OVERSCAN);
  return { start, end, before: start * ROW, after: (count - end) * ROW };
}

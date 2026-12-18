// Windowing for long lists: only the rows near the viewport are in the DOM. Rows have one
// fixed height (from a CSS token, measured once); spacers above and below keep the
// scrollbar honest. Pure math here so it is unit-tested without layout.

/** {start, end, top, bottom}: rows [start, end) are drawn, spacers are top/bottom px. */
export function slice(total, rowPx, scrollTop, viewPx, over = 6) {
  const n = Number.isSafeInteger(total) && total > 0 ? total : 0;
  if (!n || !(rowPx > 0)) return { start: 0, end: n, top: 0, bottom: 0 };
  const first = Math.floor(Math.max(0, scrollTop) / rowPx);
  const seen = Math.ceil(Math.max(viewPx, rowPx) / rowPx);
  const start = Math.max(0, Math.min(n - 1, first - over));
  const end = Math.min(n, first + seen + over);
  return { start, end, top: start * rowPx, bottom: (n - end) * rowPx };
}

/** Svelte action: keep an element's block size at `px` through the CSSOM (no style attr). */
export function height(el, px) {
  const set = (v) => el.style.setProperty('block-size', `${Math.max(0, v | 0)}px`);
  set(px);
  return { update: set };
}

/** True when the list is scrolled within `px` of its end (time to fetch the next page). */
export const nearEnd = (el, px = 200) => el.scrollHeight - el.scrollTop - el.clientHeight < px;

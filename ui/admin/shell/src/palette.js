// Palette commands (card H14-03). Built from the perm-filtered registry list only, so a
// user never sees a command for a page RBAC hides. Order matters: with an empty query the
// palette keeps document order, so pins come first, then recents, then every other entry,
// then actions. Each entry appears once. Values: `go:<id>`, `pin:<id>`, `unpin:<id>`,
// `:rail`, `:density`, `:reload`.
import { resolve, toggle } from './rail.js';
import { safe } from './search.js';

const where = (e) => [e.group, e.sub].filter(Boolean).join(' / ');
const words = (e) => [...e.keywords, e.group, e.sub].filter(Boolean).join(' ');

/** Commands [{ value, text, hint, keywords }] for `list` (visible entries) and rail state. */
export function commands(list, ui, current = '') {
  const pins = resolve(ui.pins, list);
  const recents = resolve(ui.recents, list).filter((e) => !ui.pins.includes(e.id));
  const seen = new Set([...pins, ...recents].map((e) => e.id));
  const go = (e, hint) => ({ value: `go:${e.id}`, text: `Go to ${e.label}`, hint, keywords: words(e) });
  const out = [
    ...pins.map((e) => go(e, 'Pinned')),
    ...recents.map((e) => go(e, 'Recent')),
    ...list.filter((e) => !seen.has(e.id)).map((e) => go(e, e.hint || where(e))),
  ];
  const here = list.find((e) => e.id === current);
  if (here) {
    const pinned = ui.pins.includes(here.id);
    out.push({ value: `${pinned ? 'unpin' : 'pin'}:${here.id}`, text: `${pinned ? 'Unpin' : 'Pin'} ${here.label}`, hint: '', keywords: 'favourite star' });
  }
  out.push(
    { value: ':rail', text: ui.collapsed ? 'Expand menu' : 'Collapse menu', hint: '', keywords: 'sidebar rail' },
    { value: ':density', text: ui.density === 'compact' ? 'Comfortable rows' : 'Compact rows', hint: '', keywords: 'density spacing' },
    { value: ':reload', text: 'Reload navigation', hint: '', keywords: 'refresh' },
  );
  return out;
}

/** [action, arg] for a command value: `go:<id>` -> ['go', id]; `url:<u>` keeps u's colons. */
export function parse(value) {
  const m = /^:?([a-z]+):?([\s\S]*)$/.exec(value) ?? [];
  return [m[1] ?? '', m[2] ?? ''];
}

/** The palette's Search group for a searcher state: its hits, or one quiet inert line. */
export const found = (s) => (s.error ? [{ value: ':none', title: s.error, snippet: '' }] : s.hits);

/** The shell's command handlers; `get()` reads the live rail state, `set(patch)` saves it. */
export const actions = (go, set, get, reload) => ({
  go, reload,
  pin: (id) => set({ pins: toggle(get().pins, id) }),
  unpin: (id) => set({ pins: toggle(get().pins, id) }),
  rail: () => set({ collapsed: !get().collapsed }),
  density: () => set({ density: get().density === 'compact' ? 'comfortable' : 'compact' }),
  url: (u) => safe(u) && location.assign(safe(u)),
});

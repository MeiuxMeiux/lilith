// Rail state (card H14-02): collapsed rail, closed groups, density, pins and recents,
// remembered per user in localStorage. Storage may be missing or throw (private window,
// blocked site data); every read and write is wrapped and the shell renders from
// defaults without it. Nothing here is a menu item: entries come from the registry.

const WORD = /^[a-z0-9][a-z0-9_.:@-]{0,63}$/i;
const ID = /^[a-z0-9][a-z0-9-]{0,47}$/;
export const PREFIX = 'lilith.admin.nav.v1';
export const DENSITIES = ['compact', 'comfortable'];
export const MAX_RECENTS = 5;
export const MAX_PINS = 12;

export const defaults = () => ({ collapsed: false, closed: [], density: 'compact', pins: [], recents: [] });

/** Storage key for a user (`user` from the nav document); a shared key when absent. */
export const storageKey = (user) => (typeof user === 'string' && WORD.test(user) ? `${PREFIX}:${user}` : PREFIX);

const ids = (v, max) => (Array.isArray(v) ? [...new Set(v.filter((x) => typeof x === 'string' && ID.test(x)))].slice(0, max) : []);
const keys = (v) => (Array.isArray(v) ? [...new Set(v.filter((x) => typeof x === 'string' && x.length <= 140))].slice(0, 200) : []);

/** Validate a stored value into a full state; anything malformed falls back per field. */
export function clean(v) {
  const d = defaults();
  if (!v || typeof v !== 'object') return d;
  return {
    collapsed: v.collapsed === true,
    closed: keys(v.closed),
    density: DENSITIES.includes(v.density) ? v.density : d.density,
    pins: ids(v.pins, MAX_PINS),
    recents: ids(v.recents, MAX_RECENTS),
  };
}

function store(s) {
  try {
    return s === undefined ? globalThis.localStorage ?? null : s;
  } catch {
    return null; // the accessor itself can throw when site data is blocked
  }
}

/** Read state for `key`; defaults when storage is missing, throws or holds junk. */
export function load(key, s) {
  try {
    const raw = store(s)?.getItem(key);
    return clean(raw ? JSON.parse(raw) : null);
  } catch {
    return defaults();
  }
}

/** Write state; false when storage is missing or refuses (the UI keeps working). */
export function save(key, state, s) {
  try {
    const st = store(s);
    if (!st) return false;
    st.setItem(key, JSON.stringify(clean(state)));
    return true;
  } catch {
    return false;
  }
}

/** Add or remove `x` from a list (returns a new list). */
export const toggle = (list, x) => (list.includes(x) ? list.filter((y) => y !== x) : [...list, x]);

/** Most recent first, deduplicated, capped. */
export const remember = (recents, id, max = MAX_RECENTS) => [id, ...recents.filter((r) => r !== id)].slice(0, max);

/** Disclosure key of a group, sub-group or its "More" list: "Content", "Content/Media", "Content/~more". */
export const groupKey = (...parts) => parts.filter(Boolean).join('/');

/** A safe element id for a disclosure key. */
export const domId = (k) => `g-${k.toLowerCase().replace(/[^a-z0-9]+/g, '-')}`;

/** One letter (or digit) for an icon tile when no icon art is shipped. */
export const initial = (s) => (/[\p{L}\p{N}]/u.exec(s ?? '')?.[0] ?? '?').toUpperCase();

/** Breadcrumb trail for an entry: [group, sub?, label]. */
export const crumbs = (e) => (e ? [e.group, e.sub, e.label].filter(Boolean) : []);

/** Does a tree group (or sub-group) hold the entry `id`? */
export const holds = (g, id) =>
  !!id && (g.items.some((e) => e.id === id) || g.more.some((e) => e.id === id) || (g.subs ?? []).some((s) => holds(s, id)));

/** Entries for ids that are still visible (pins/recents of a page the user lost drop out). */
export const resolve = (list, visible) => list.map((id) => visible.find((e) => e.id === id)).filter(Boolean);

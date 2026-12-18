// Nav registry (card H14-01). Core and plugins register entries from their manifests
// ([[nav]] in plugin.toml, same shape as lilith-sdk NavEntry):
//   { id, label, icon?, group?, order?, perm?, badge?, keywords?[], tag?, hint? }
// The shell builds its menu from registered entries only; this file holds no menu item.
// `group` may be "Top/Sub" for one level of sub-groups. RBAC is re-checked live by the
// server on every request; filtering here only decides what is listed.

const ID = /^[a-z0-9][a-z0-9-]{0,47}$/;
const TAG = /^li-[a-z0-9]+(-[a-z0-9]+)*$/; // one segment is a valid element too (li-backups)
const WORD = /^[a-z0-9][a-z0-9_.:-]{0,63}$/;
const text = (v, max) => (typeof v === 'string' ? v.trim().slice(0, max) : '');

/** Top-level group order (data, not menu items); unknown groups sort by name before `last`. */
export const GROUP_ORDER = ['Home', 'Clients', 'Content', 'Growth', 'Build & Release', 'Fleet'];
export const GROUP_LAST = ['Settings'];
export const FALLBACK_GROUP = 'Plugins';
/** More than this many siblings in a (sub-)group go to `more` (rendered as "More"). */
export const OVERFLOW = 8;

/** Validate one entry; null when unsafe or incomplete. */
export function normalize(e) {
  if (!e || typeof e !== 'object') return null;
  const id = text(e.id, 48);
  const label = text(e.label, 64);
  if (!ID.test(id) || !label) return null;
  const tag = text(e.tag, 64);
  if (tag && !TAG.test(tag)) return null;
  const icon = text(e.icon, 32);
  const perm = text(e.perm, 64);
  const badge = text(e.badge, 32);
  const [top, sub] = text(e.group, 65).split('/').map((s) => s.trim().slice(0, 32));
  return {
    id,
    label,
    tag,
    icon: WORD.test(icon) ? icon : '',
    group: top || FALLBACK_GROUP,
    sub: sub || '',
    order: Number.isInteger(e.order) ? e.order : 1000,
    // A malformed perm is never matched (only `*` sees it), never widened to "everyone".
    perm: WORD.test(perm) ? perm : perm ? '\u0000deny' : '',
    badge: WORD.test(badge) ? badge : '',
    count: Number.isInteger(e.count) && e.count > 0 ? e.count : 0, // live, from src/badges.js
    hint: text(e.hint, 16),
    keywords: (Array.isArray(e.keywords) ? e.keywords : []).map((k) => text(k, 32)).filter(Boolean).slice(0, 16),
  };
}

/** A registry: `register(entries, source?)` returns refused ids; `entries()` is a copy. */
export function createRegistry() {
  const byId = new Map();
  return {
    register(list, source = '') {
      const refused = [];
      for (const raw of Array.isArray(list) ? list : [list]) {
        const e = normalize(raw);
        if (!e || byId.has(e.id)) refused.push(text(raw?.id, 48));
        else byId.set(e.id, { ...e, source: text(source, 64) });
      }
      return refused;
    },
    unregister(source) {
      for (const [id, e] of byId) if (e.source === source) byId.delete(id);
    },
    entries: () => [...byId.values()],
  };
}

/** Registry from a server nav document ({ panels: [...] }); only `enabled: true` count. */
export function fromDoc(doc) {
  const reg = createRegistry();
  const list = Array.isArray(doc?.panels) ? doc.panels : [];
  for (const p of list) if (p?.enabled === true) reg.register(p, text(p.plugin, 64));
  return reg;
}

/** Can a holder of `perms` see an entry needing `perm`? `*` and `ns.*` are wildcards. */
export function allowed(perm, perms) {
  if (!perm) return true;
  const held = perms instanceof Set ? perms : new Set(perms ?? []);
  if (held.has('*') || held.has(perm)) return true;
  const parts = perm.split('.');
  for (let i = parts.length - 1; i > 0; i--) if (held.has(`${parts.slice(0, i).join('.')}.*`)) return true;
  return false;
}

const byOrder = (a, b) => a.order - b.order || a.label.localeCompare(b.label) || a.id.localeCompare(b.id);

function rank(group, order, last) {
  const i = order.indexOf(group);
  if (i >= 0) return [0, i, ''];
  const j = last.indexOf(group);
  return j >= 0 ? [2, j, ''] : [1, 0, group.toLowerCase()];
}

function cmpGroup(order, last) {
  return (a, b) => {
    const [x, y] = [rank(a, order, last), rank(b, order, last)];
    return x[0] - y[0] || x[1] - y[1] || x[2].localeCompare(y[2]);
  };
}

function split(items, max) {
  const sorted = [...items].sort(byOrder);
  return { items: sorted.slice(0, max), more: sorted.slice(max) };
}

/**
 * Grouped tree: [{ group, items, more, subs: [{ group, items, more }] }].
 * Options: perms (array|Set), order/last (group order), overflow (default 8).
 */
export function tree(entries, opts = {}) {
  const { perms = [], order = GROUP_ORDER, last = GROUP_LAST, overflow = OVERFLOW } = opts;
  const held = new Set(perms);
  const top = new Map();
  for (const e of entries ?? []) {
    if (!allowed(e.perm, held)) continue;
    const g = top.get(e.group) ?? top.set(e.group, { direct: [], subs: new Map() }).get(e.group);
    if (e.sub) (g.subs.get(e.sub) ?? g.subs.set(e.sub, []).get(e.sub)).push(e);
    else g.direct.push(e);
  }
  return [...top.keys()].sort(cmpGroup(order, last)).map((group) => {
    const g = top.get(group);
    const subs = [...g.subs.keys()]
      .sort((a, b) => a.localeCompare(b))
      .map((s) => ({ group: s, ...split(g.subs.get(s), overflow) }));
    return { group, ...split(g.direct, overflow), subs };
  });
}

/** Flat visible list (palette input): every allowed entry, tree order, `more` included. */
export function flat(entries, opts = {}) {
  return tree(entries, opts).flatMap((g) => [...g.items, ...g.more, ...g.subs.flatMap((s) => [...s.items, ...s.more])]);
}

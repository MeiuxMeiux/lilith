// Ariadne spaces (W3-05b). The server lists only the spaces and panels the user may open
// (live RBAC, scoped grants included), the landing space and `rail` (more than one
// space). The shell never re-filters by perms: it only groups what it was given.
//   spaces: [{ id, label, icon?, landing? }]   panels[].space ('' + personal = Account)
const ID = /^[a-z0-9][a-z0-9-]{0,47}$/;
const text = (v, max) => (typeof v === 'string' ? v.trim().slice(0, max) : '');

/** Validated space list from a nav document (bad or duplicate ids dropped). */
export function spaces(doc) {
  const seen = new Set();
  const out = [];
  for (const s of Array.isArray(doc?.spaces) ? doc.spaces : []) {
    const id = text(s?.id, 48);
    if (!ID.test(id) || seen.has(id)) continue;
    seen.add(id);
    const landing = text(s.landing, 48);
    out.push({ id, label: text(s.label, 64) || id, icon: text(s.icon, 32), landing: ID.test(landing) ? landing : '' });
  }
  return out;
}

/** Panel id -> { space, personal } from the document (entries lose unknown fields). */
export function placement(doc) {
  const m = new Map();
  for (const p of Array.isArray(doc?.panels) ? doc.panels : []) {
    const id = text(p?.id, 48);
    if (ID.test(id) && !m.has(id)) m.set(id, { space: text(p.space, 48), personal: p.personal === true });
  }
  return m;
}

/** The landing space id: the document's when listed, else the first space. */
export const landingOf = (doc, list) => (list.some((s) => s.id === doc?.landing) ? doc.landing : list[0]?.id ?? '');

/** Entries shown in the rail for `space` (personal panels live in the header). */
export const inSpace = (entries, space) => entries.filter((e) => !e.personal && e.space === space);

/** The space an entry id belongs to ('' when unknown or personal). */
export const spaceOf = (entries, id) => entries.find((e) => e.id === id && !e.personal)?.space ?? '';

/** The panel to open when entering `space`: its landing if listed, else its first entry. */
export function entry(entries, list, space) {
  const mine = inSpace(entries, space);
  const want = list.find((s) => s.id === space)?.landing;
  return (mine.find((e) => e.id === want) ?? mine[0])?.id ?? '';
}

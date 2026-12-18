// Activity log (BURN A2-06, lilithd; mocked in tests). Read only.
// GET /admin/api/audit?person&action&from&to&before -> { rows: [{seq, ts, who, name, action,
//   words, target, detail}], next: seq|null, people: [{id, name}], chain: {intact, rows|at} }
import { csv, href } from '../../reports/src/csv.js';

export const AUDIT = '/admin/api/audit';
/** Action groups for the filter (a prefix match on the server). */
export const KINDS = [
  { value: '', label: 'Everything' },
  { value: 'rbac.', label: 'People and roles' },
  { value: 'waivers.', label: 'Waivers' },
  { value: 'runs.', label: 'Trips' },
  { value: 'plugin', label: 'Settings and plugins' },
];

/** Local day `YYYY-MM-DD` -> ms at its start (or its end with `end`). */
export function dayMs(day, end = false) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(day ?? '')) return null;
  const t = new Date(`${day}T00:00:00`).getTime();
  return end ? t + 86_400_000 - 1 : t;
}

export function query(f, before) {
  const p = new URLSearchParams();
  if (f.person) p.set('person', f.person);
  if (f.action) p.set('action', f.action);
  const from = dayMs(f.from), to = dayMs(f.to, true);
  if (from !== null) p.set('from', String(from));
  if (to !== null) p.set('to', String(to));
  if (before) p.set('before', String(before));
  const s = p.toString();
  return s ? `${AUDIT}?${s}` : AUDIT;
}

/** One page, shape-checked. */
export async function page(api, f, before) {
  const v = await api.get(query(f, before));
  const rows = (Array.isArray(v?.rows) ? v.rows : []).filter((r) => Number.isInteger(r?.seq));
  const people = (Array.isArray(v?.people) ? v.people : []).filter((p) => typeof p?.id === 'string');
  return { rows, next: Number.isInteger(v?.next) ? v.next : null, people, chain: v?.chain ?? null };
}

/** "role: editor -> admin, version: 3" from the allowlisted details. */
export function details(d) {
  const e = Object.entries(d && typeof d === 'object' ? d : {});
  const fromTo = d?.from !== undefined && d?.to !== undefined ? [`${d.from} -> ${d.to}`] : [];
  return [...fromTo, ...e.filter(([k]) => k !== 'from' && k !== 'to').map(([k, v]) => `${k}: ${v}`)].join(', ');
}

export const who = (r) => r.name || (r.who?.length === 26 ? 'A removed person' : r.who || 'System');
export const when = (ts) => new Date(ts).toLocaleString();

/** CSV of the rows shown (formula-safe cells). */
export const csvHref = (rows) => href({
  cols: ['When', 'Who', 'What', 'Target', 'Details'],
  rows: rows.map((r) => [new Date(r.ts).toISOString(), who(r), r.words, r.target, details(r.detail)]),
});
export { csv };

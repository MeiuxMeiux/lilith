// Who isn't ready (BURN-DOUBLE-A2-04): filters, sorts and a CSV over the households list in
// the browser. The CSV carries names and missing items only: never allergy, dietary or
// medical fields. The season-end date (retention) is a household.manage setting:
// PUT /p/household/api/admin/settings { season_end_ms }. There is no purge button here.
import { csv, href } from '../../reports/src/csv.js';
import { allowed } from '../../shell/src/registry.js';
import { BASE } from './api.js';

export const FILTERS = [
  { value: 'contact', label: 'No emergency contact', test: (r) => !r.contacts },
  { value: 'pickup', label: 'No pickup person', test: (r) => !r.pickups },
  { value: 'allergy', label: 'Allergy flag', test: (r) => r.kids.some((k) => k.allergy) },
  { value: 'notes', label: 'Notes on file', test: (r) => r.kids.some((k) => k.notes) },
];
export const SORTS = [{ value: 'name', label: 'Name' }, { value: 'missing', label: 'Most missing' }];

/** Chip options with a count badge per filter. */
export const options = (rows) => FILTERS.map((f) => ({ value: f.value, label: f.label, badge: String(rows.filter(f.test).length) }));

/** Rows matching every picked filter, sorted. */
export function view(rows, picks = [], sort = 'name') {
  const on = FILTERS.filter((f) => picks.includes(f.value));
  const out = rows.filter((r) => on.every((f) => f.test(r)));
  const name = (a, b) => a.guardian.localeCompare(b.guardian) || a.id.localeCompare(b.id);
  return out.sort(sort === 'missing' ? (a, b) => b.warn.length - a.warn.length || name(a, b) : name);
}

const table = (rows) => ({
  cols: ['Guardian', 'Kids', 'Missing'],
  rows: rows.map((r) => [r.guardian, r.kids.map((k) => k.name).join('; '), r.warn.join('; ') || 'nothing']),
});
export const csvText = (rows) => csv(table(rows));
export const csvHref = (rows) => href(table(rows));

export const MANAGE = 'household.manage';
/** True when the live nav perms carry household.manage. */
export async function canManage(api) {
  const nav = await api.get('/admin/api/nav').catch(() => null);
  return allowed(MANAGE, Array.isArray(nav?.perms) ? nav.perms : []);
}

/** Save the season end (end of that day, local time). */
export async function seasonEnd(api, day) {
  if (!/^\d{4}-\d{2}-\d{2}$/.test(String(day ?? ''))) throw Object.assign(new Error('Pick the season end day.'), { kind: 'input' });
  const ms = new Date(`${day}T23:59:59`).getTime();
  if (!Number.isFinite(ms)) throw Object.assign(new Error('Pick the season end day.'), { kind: 'input' });
  return api.put(`${BASE}/settings`, { season_end_ms: ms });
}

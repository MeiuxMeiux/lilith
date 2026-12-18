// Trips list tools (A1-07): status of a trip, search + status filter + sort over the loaded
// range, bulk Open/Close (one PUT per trip, failures listed by trip) and the CSV export
// (formula-safe cells, src/csv.js). Pure apart from `setOpen`, which goes through `patch`.
import { hm, money, patch, why, ymd } from './api.js';
import { lines } from './csv.js';

export const STATUSES = [{ value: 'all', label: 'All' }, { value: 'open', label: 'Open' }, { value: 'closed', label: 'Closed' }, { value: 'full', label: 'Full' }, { value: 'cancelled', label: 'Cancelled' }];
export const SORTS = [{ value: 'soonest', label: 'Soonest' }, { value: 'latest', label: 'Latest' }, { value: 'fullest', label: 'Fullest' }, { value: 'title', label: 'Name' }];
const WORD = { open: 'Open', closed: 'Closed', full: 'Full', cancelled: 'Cancelled' };

export const taken = (r) => r.held + r.booked;
/** cancelled > full (every seat taken or held) > open > closed. */
export const status = (r) => (r.cancelled ? 'cancelled' : r.seats > 0 && taken(r) >= r.seats ? 'full' : r.open ? 'open' : 'closed');

/** Trips whose title, template or local day holds `q`, of status `st`, in order `by`. */
export function find(list, q = '', st = 'all', by = 'soonest') {
  const t = String(q).trim().toLowerCase();
  const fill = (r) => (r.seats ? taken(r) / r.seats : 0);
  const cmp = { latest: (a, b) => b.starts - a.starts, fullest: (a, b) => fill(b) - fill(a) || a.starts - b.starts, title: (a, b) => a.title.localeCompare(b.title) || a.starts - b.starts }[by] || ((a, b) => a.starts - b.starts);
  return list.filter((r) => (st === 'all' || status(r) === st) && (!t || `${r.title} ${r.template} ${ymd(r.starts, r.tz)}`.toLowerCase().includes(t))).sort(cmp);
}

/** Ids of `picked` trips a bulk Open (open=true) or Close would change: never cancelled, not already so. */
export const changes = (list, picked, open) => list.filter((r) => picked.includes(r.id) && !r.cancelled && r.open !== open).map((r) => r.id);

/** One PUT per trip, in turn; -> { done: [id], failed: [{ id, why }] }. A failure does not stop the rest. */
export async function setOpen(api, ids, open) {
  const done = [];
  const failed = [];
  for (const id of ids) {
    try { await patch(api, id, { open }); done.push(id); } catch (e) { failed.push({ id, why: why(e) }); }
  }
  return { done, failed };
}

/** CSV of the shown trips: day, time, title, status, seats, taken, held, list price. */
export function csv(list) {
  const head = ['Day', 'Time', 'Trip', 'Template', 'Status', 'Seats', 'Taken', 'Held', 'List price', 'Promo'];
  const body = list.map((r) => [ymd(r.starts, r.tz), hm(r.starts, r.tz), r.title, r.template, WORD[status(r)], r.seats, taken(r), r.held, money(r.list), r.promo ? `${r.promo.name} ${money(r.promo.price)}` : '']);
  return lines([head, ...body]);
}

/** [from, to] (YYYY-MM-DD) of the month holding `d`. */
export const month = (d) => [`${d.slice(0, 7)}-01`, new Date(Date.UTC(+d.slice(0, 4), +d.slice(5, 7), 0)).toISOString().slice(0, 10)];

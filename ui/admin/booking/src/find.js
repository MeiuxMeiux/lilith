// Requests at scale: search, sort, CSV and bulk decline, all in the browser. Search matches
// every word against name, email, venue, city and message. Bulk decline goes one request at
// a time through the decline route, sends no mail, and lists each failure with its reason.
import { csv, href } from '../../reports/src/csv.js';
import { MOVES, act } from './api.js';
import { day, when } from './mail.js';
import { STATUS, why } from './words.js';

export const SORTS = [
  { value: 'date', label: 'Event date' },
  { value: 'newest', label: 'Newest' },
];

const hay = (r) => [r.name, r.email, r.details.venue, r.details.city, r.details.message].filter(Boolean).join(' ').toLowerCase();

/** Rows matching every word of `q`, in `sort` order (date = soonest first; newest = last asked first). */
export function find(rows, q = '', sort = 'date') {
  const words = String(q).toLowerCase().split(/\s+/).filter(Boolean);
  const hit = words.length ? rows.filter((r) => words.every((w) => hay(r).includes(w))) : [...rows];
  return sort === 'newest' ? hit.sort((a, b) => b.created_ms - a.created_ms || a.start_ms - b.start_ms) : hit.sort((a, b) => a.start_ms - b.start_ms);
}

/** "3 of 50 requests" (or "50 requests" when nothing is filtered out). */
export const count = (n, of) => (n === of ? `${n} request${n === 1 ? '' : 's'}` : `${n} of ${of} requests`);

const COLS = ['Date', 'Time', 'Status', 'Name', 'Email', 'Phone', 'Venue', 'City', 'Kind', 'Guests', 'Budget', 'Message'];
const D = ['phone', 'venue', 'city', 'kind', 'guests', 'budget', 'message'];

/** The table for the rows on screen; cells are made formula-safe by the shared csv rules. */
export const table = (rows) => ({ cols: COLS, rows: rows.map((r) => [day(r.start_ms, r.tz), when(r.start_ms, r.tz), STATUS[r.status], r.name, r.email, ...D.map((k) => r.details[k] ?? '')]) });
export const csvText = (rows) => csv(table(rows));
export const csvHref = (rows) => href(table(rows));

/** Can this request be declined in bulk? */
export const declinable = (r) => (MOVES[r.status] ?? []).includes('decline');

/** Decline each request in turn (no mail). Resolves to {done: [request], failed: [{r, why}]}. */
export async function declineAll(api, rows) {
  const done = [];
  const failed = [];
  for (const r of rows) {
    try {
      const status = await act(api, r.id, 'decline');
      done.push({ ...r, status: status || 'declined' });
    } catch (e) {
      failed.push({ r, why: why(e, true) });
    }
  }
  return { done, failed };
}

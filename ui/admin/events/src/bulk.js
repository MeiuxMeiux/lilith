// The events list at scale: search, sort, bulk status moves and CSV, all in the browser.
// Bulk writes go one row at a time through the update route, which replaces the whole row,
// so `apply` starts from the full stored event. A private-kind event is never made public
// in bulk: Announce skips it and the panel says so.
import { csv, href } from '../../reports/src/csv.js';
import { event, save } from './api.js';
import { KIND, STATUS } from './words.js';
import { wall } from './zone.js';

export const SORTS = [
  { value: 'date', label: 'Date' },
  { value: 'title', label: 'Title' },
];

export const ACTIONS = [
  { value: 'announce', label: 'Announce', done: 'announced' },
  { value: 'hide', label: 'Hide', done: 'hidden' },
  { value: 'cancel', label: 'Cancel', done: 'cancelled' },
  { value: 'past', label: 'Mark past', done: 'marked past' },
];

const fold = (s) => String(s ?? '').toLocaleLowerCase().normalize('NFKD').replace(/[̀-ͯ]/g, '');

/** Rows whose title, venue name or city hold every word of `q` (case and accents ignored). */
export function find(rows, q, place = () => '') {
  const words = fold(q).split(/\s+/).filter(Boolean);
  if (!words.length) return rows;
  return rows.filter((e) => {
    const hay = fold([e.title, place(e), e.city].join(' '));
    return words.every((w) => hay.includes(w));
  });
}

/** A sorted copy: by start (soonest first) or by title (then start). */
export function order(rows, by = 'date') {
  const t = (a, b) => a.title.localeCompare(b.title, undefined, { sensitivity: 'base' });
  const d = (a, b) => a.starts_at - b.starts_at;
  return [...rows].sort(by === 'title' ? (a, b) => t(a, b) || d(a, b) : (a, b) => d(a, b) || t(a, b));
}

/** The full row after `action`, or null when it must be skipped (private kind on Announce). */
export function apply(e, action) {
  const x = event(e);
  if (action === 'announce') return x.kind === 'private' ? null : { ...x, status: 'announced', public: true };
  if (action === 'hide') return { ...x, public: false };
  if (action === 'cancel') return { ...x, status: 'cancelled' };
  if (action === 'past') return { ...x, status: 'past' };
  return null;
}

/**
 * Save `action` on each row in turn. `onrow(next)` runs after each saved row so the list
 * stays true even when a later row fails. -> {saved: [Event], skipped: [Event], failed: [{e, err}]}
 */
export async function bulk(api, rows, action, onrow = () => {}) {
  const out = { saved: [], skipped: [], failed: [] };
  for (const e of rows) {
    const next = apply(e, action);
    if (!next) {
      out.skipped.push(e);
      continue;
    }
    try {
      await save(api, next);
      out.saved.push(next);
      onrow(next);
    } catch (err) {
      if (err?.status === 403) throw err;
      out.failed.push({ e, err });
    }
  }
  return out;
}

/** The CSV table for the shown rows; private notes only when `notes` is on. */
export function table(rows, place = () => '', notes = false) {
  const cols = ['title', 'date', 'start', 'time_zone', 'kind', 'status', 'public', 'venue', 'city', 'tickets'];
  if (notes) cols.push('private_notes');
  return {
    cols,
    rows: rows.map((e) => {
      const w = wall(e.starts_at, e.tz) ?? { date: '', time: '' };
      const r = [e.title, w.date, w.time, e.tz, KIND[e.kind], STATUS[e.status], e.public ? 'yes' : 'no', place(e), e.city, e.ticket_url];
      if (notes) r.push(e.notes_private);
      return r;
    }),
  };
}

export const csvText = (rows, place, notes) => csv(table(rows, place, notes));
export const csvHref = (rows, place, notes) => href(table(rows, place, notes));

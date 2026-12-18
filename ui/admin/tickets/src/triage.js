// Triage at speed: the Open view (new, triaged, in progress) is the default; sort by newest,
// oldest or most comments; Move to offers only the moves legal for every picked ticket; the
// moves run one at a time and a failed ticket stays picked with its reason; Export CSV of the
// rows on screen through the shared formula-safe cells (reports/src/csv.js).
import { href } from '../../reports/src/csv.js';
import { MOVES, STATUSES, setStatus } from './api.js';
import { KIND, STATUS, when, why } from './words.js';

export const OPEN = ['new', 'triaged', 'in_progress'];
export const SORTS = [
  { value: 'newest', label: 'Newest' },
  { value: 'oldest', label: 'Oldest' },
  { value: 'comments', label: 'Most comments' },
];

/** The status the server is asked for: 'open' is a view of several, so it asks for all. */
export const asked = (status) => (status === 'open' ? '' : status);

/** The rows the status menu shows ('open' = new, triaged, in progress). */
export const shown = (rows, status) => (status === 'open' ? rows.filter((r) => OPEN.includes(r.status)) : rows);

const newest = (a, b) => b.created - a.created || b.number - a.number;
const ORDER = { newest, oldest: (a, b) => -newest(a, b), comments: (a, b) => b.comments - a.comments || newest(a, b) };

/** A sorted copy (unknown sort = newest). */
export const sorted = (rows, by = 'newest') => [...rows].sort(ORDER[by] ?? newest);

/** The moves legal for every picked ticket, in status order ([] for none picked). */
export const common = (picked) => (picked.length ? STATUSES.filter((s) => picked.every((r) => (MOVES[r.status] ?? []).includes(s))) : []);

/** Move each ticket in turn. Resolves to {done: [id], failed: [{r, why}]}. */
export async function moveAll(api, picked, to) {
  const done = [];
  const failed = [];
  for (const r of picked) {
    try {
      await setStatus(api, r.id, to);
      done.push(r.id);
    } catch (e) {
      failed.push({ r, why: e?.body?.error === 'bad_transition' ? `It can no longer move to ${STATUS[to]}; it changed elsewhere.` : why(e) });
    }
  }
  return { done, failed };
}

const COLS = ['Number', 'Title', 'Kind', 'Status', 'Created', 'Comments', 'Screenshots'];
/** The table for the rows on screen. */
export const table = (rows) => ({ cols: COLS, rows: rows.map((r) => [r.number, r.title, KIND[r.kind], STATUS[r.status], when(r.created), r.comments, r.shots]) });

/** Save the rows on screen as tickets.csv (a data: download; ticket text never becomes a link). */
export function save(rows, doc = document) {
  const a = doc.createElement('a');
  a.href = href(table(rows));
  a.download = 'tickets.csv';
  a.click();
}

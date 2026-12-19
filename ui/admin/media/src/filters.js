// Library at scale: type + to-do filters, sorts, total size, the next item to fix, and the
// bulk details merge (credit, licence, consent; a blank field leaves the item's value alone,
// and alt text + focal point are always kept, since the meta POST replaces the whole Meta).
import { CONSENTS, meta, setMeta } from './api.js';
import { todo } from './library.js';

export const TYPES = [
  { value: '', label: 'All types' },
  { value: 'image', label: 'Images' },
  { value: 'audio', label: 'Audio' },
  { value: 'pdf', label: 'PDFs' },
];
export const NEEDS = [
  { value: '', label: 'Everything' },
  { value: 'todo', label: 'Has something to do' },
  { value: 'alt', label: 'Needs alt text' },
  { value: 'licence', label: 'Needs a licence' },
  { value: 'person', label: 'Shows a person' },
  { value: 'retired', label: 'Retired' },
];
export const SORTS = [
  { value: 'new', label: 'Newest' },
  { value: 'big', label: 'Largest' },
  { value: 'name', label: 'Name' },
];

/** The item's name in lists: its alt text, else its credit, else its file type. */
export const name = (i) => i.meta.alt.trim() || i.meta.credit.trim() || i.mime || i.id;

const typeOf = (i) => (i.mime === 'application/pdf' ? 'pdf' : i.kind || (i.mime.split('/')[0] ?? ''));
function need(i, n) {
  if (n === 'todo') return todo(i).length > 0;
  if (n === 'alt' || n === 'licence') return todo(i).includes(n);
  if (n === 'person') return i.meta.has_person;
  return true;
}
const SORT = {
  new: (a, b) => b.created_at - a.created_at,
  big: (a, b) => b.bytes - a.bytes || b.created_at - a.created_at,
  name: (a, b) => name(a).localeCompare(name(b), undefined, { sensitivity: 'base' }) || b.created_at - a.created_at,
};

/** Filter by type and need, then sort (newest by default). `list` is already searched. */
export const narrow = (list, { type = '', needs = '', sort = 'new' } = {}) =>
  list.filter((i) => (!type || typeOf(i) === type) && need(i, needs)).sort(SORT[sort] ?? SORT.new);

export const total = (list) => list.reduce((n, i) => n + i.bytes, 0);

/** The next item after `id` (wrapping) in `list` that still has something to do, or null. */
export function next(list, id) {
  const at = list.findIndex((i) => i.id === id);
  const order = [...list.slice(at + 1), ...list.slice(0, Math.max(at, 0))];
  return order.find((i) => i.id !== id && todo(i).length) ?? null;
}

/** The whole Meta to send for `m` with the bulk `patch` applied; blanks change nothing. */
export function merge(m, patch) {
  const x = meta(m);
  const credit = patch?.credit?.trim();
  const licence = patch?.licence?.trim();
  if (credit) x.credit = credit;
  if (licence) x.licence = licence;
  if (CONSENTS.includes(patch?.consent)) x.consent = patch.consent;
  return x;
}

export const blank = (p) => !p?.credit?.trim() && !p?.licence?.trim() && !CONSENTS.includes(p?.consent);

/** Save `patch` on each item in turn; a 403 stops the run. -> {saved: [id], failed: [{i, err}]} */
export async function bulkMeta(api, items, patch) {
  const out = { saved: [], failed: [] };
  for (const i of items) {
    try {
      await setMeta(api, i.id, merge(i.meta, patch));
      out.saved.push(i.id);
    } catch (err) {
      if (err?.status === 403) throw err;
      out.failed.push({ i, err });
    }
  }
  return out;
}

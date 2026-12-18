// Tree bookkeeping for the pages panel: the root list, children lists by parent id (lazy)
// and which branches are open. Plain functions over the panel's reactive state.
import { children } from './api.js';

/** Every listed row with `id` takes `fields` (status chip, renamed title or slug). */
export function patch(t, id, fields) {
  for (const n of [t.roots, ...Object.values(t.kids)].flat()) if (n.id === id) Object.assign(n, fields);
}

/** A created row joins its parent's list; the parent opens (fetching its children once). */
export async function insert(api, t, n, parent) {
  if (!parent) return void t.roots.push(n);
  for (const p of [t.roots, ...Object.values(t.kids)].flat()) if (p.id === parent) p.children += 1;
  if (!t.kids[parent]) t.kids[parent] = await children(api, parent);
  if (!t.kids[parent].some((k) => k.id === n.id)) t.kids[parent].push(n);
  t.opened[parent] = true;
}

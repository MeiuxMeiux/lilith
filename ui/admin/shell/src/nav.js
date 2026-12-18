// Nav model. The server derives the nav JSON from enabled plugin manifests and the shell
// fetches it at runtime, so a plugin panel appears or disappears with its enabled flag
// without rebuilding the shell. Shape (fixture: ui/admin/shell/test/fixtures/nav.json):
//   { product, user?, spaces[], landing, rail, panels: [{ id, label, tag, space, personal?,
//     group?, plugin?, enabled, hint?, icon?, order?, badge?, keywords?[] }] }   (registry fields: src/registry.js)
// Only enabled panels with a safe id and an `li-*` custom-element tag survive; the shell
// never evaluates markup or URLs from this document. Core panels (the skin builder,
// tag li-skin-builder) come through the same document with an empty `plugin`.

import { fromDoc } from './registry.js';
import { landingOf, placement, spaces } from './spaces.js';

const ID = /^[a-z0-9][a-z0-9-]{0,47}$/;
const TAG = /^li-[a-z0-9]+(-[a-z0-9]+)*$/; // one segment is a valid element too (li-backups)
const text = (v, max) => (typeof v === 'string' ? v.trim().slice(0, max) : '');

/** Validate and filter a nav document into the panels to show. */
export function panels(doc) {
  const list = Array.isArray(doc?.panels) ? doc.panels : [];
  const seen = new Set();
  const out = [];
  for (const p of list) {
    if (!p || p.enabled !== true) continue;
    const id = text(p.id, 48);
    const tag = text(p.tag, 64);
    if (!ID.test(id) || !TAG.test(tag) || seen.has(id)) continue;
    seen.add(id);
    out.push({
      id,
      tag,
      label: text(p.label, 64) || id,
      group: text(p.group, 32) || 'Plugins',
      plugin: text(p.plugin, 64),
      hint: text(p.hint, 16),
    });
  }
  return out;
}

/** Panels grouped in first-seen order: [{ group, items }]. */
export function groups(list) {
  const m = new Map();
  for (const p of list) (m.get(p.group) ?? m.set(p.group, []).get(p.group)).push(p);
  return [...m].map(([group, items]) => ({ group, items }));
}

/** Panel id from a location hash like `#/p/skins`; '' when none. */
export function fromHash(hash) {
  const m = /^#\/p\/([a-z0-9-]+)$/.exec(hash ?? '');
  return m ? m[1] : '';
}

export const toHash = (id) => `#/p/${id}`;

/**
 * Shell model from the server nav document: registry entries (each with `space` and
 * `personal`), the spaces, the landing space, `rail`, an opaque `user` id for remembered
 * state. The server already filtered by live RBAC (scoped grants are not in `perms`), so
 * the shell does not re-filter: entry perms are cleared here and every entry is listed.
 */
export function model(doc) {
  const at = placement(doc);
  const entries = fromDoc(doc)
    .entries()
    .filter((e) => e.tag)
    .map((e) => ({ ...e, perm: '', ...(at.get(e.id) ?? { space: '', personal: false }) }));
  const list = spaces(doc);
  const landing = landingOf(doc, list);
  return { entries, spaces: list, landing, rail: doc?.rail === true && list.length > 1, user: text(doc?.user, 64), product: text(doc?.product, 64) };
}

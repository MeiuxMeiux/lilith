// H14-02 rail state: remembered per user, storage optional (missing, throwing, junk).
import { describe, expect, it } from 'vitest';
import { clean, crumbs, defaults, domId, groupKey, holds, initial, load, MAX_RECENTS, PREFIX, remember, resolve, save, storageKey, toggle } from '../src/rail.js';
import { normalize, tree } from '../src/registry.js';

const mem = () => {
  const m = new Map();
  return { getItem: (k) => (m.has(k) ? m.get(k) : null), setItem: (k, v) => m.set(k, String(v)), m };
};
const throwing = { getItem() { throw new Error('blocked'); }, setItem() { throw new Error('quota'); } };

describe('rail state', () => {
  it('round-trips through storage under a per-user key', () => {
    const s = mem();
    const st = { ...defaults(), collapsed: true, closed: ['Content', 'Content/Media'], density: 'comfortable', pins: ['events'], recents: ['skins'] };
    expect(save(storageKey('u-1'), st, s)).toBe(true);
    expect([...s.m.keys()]).toEqual([`${PREFIX}:u-1`]);
    expect(load(storageKey('u-1'), s)).toEqual(st);
    expect(load(storageKey('u-2'), s)).toEqual(defaults()); // another user starts fresh
  });

  it('missing, throwing or junk storage falls back to defaults and never throws', () => {
    expect(load('k', null)).toEqual(defaults());
    expect(save('k', defaults(), null)).toBe(false);
    expect(load('k', throwing)).toEqual(defaults());
    expect(save('k', defaults(), throwing)).toBe(false);
    const s = mem();
    s.setItem('k', '{not json');
    expect(load('k', s)).toEqual(defaults());
  });

  it('cleans each field: bad ids, unknown density, caps', () => {
    const v = clean({ collapsed: 'yes', density: 'huge', pins: ['ok', '../x', 'ok', 5], recents: Array.from({ length: 9 }, (_, i) => `r${i}`), closed: 'x' });
    expect(v).toEqual({ collapsed: false, closed: [], density: 'compact', pins: ['ok'], recents: ['r0', 'r1', 'r2', 'r3', 'r4'] });
    expect(clean(null)).toEqual(defaults());
  });

  it('storage keys never carry an unsafe user id', () => {
    expect(storageKey('')).toBe(PREFIX);
    expect(storageKey('a b<script>')).toBe(PREFIX);
    expect(storageKey(undefined)).toBe(PREFIX);
  });

  it('toggle, remember, group keys, ids, initials', () => {
    expect(toggle(['a'], 'b')).toEqual(['a', 'b']);
    expect(toggle(['a', 'b'], 'a')).toEqual(['b']);
    let r = [];
    for (const id of ['a', 'b', 'c', 'a', 'd', 'e', 'f']) r = remember(r, id);
    expect(r).toEqual(['f', 'e', 'd', 'a', 'c']);
    expect(r.length).toBe(MAX_RECENTS);
    expect(groupKey('Content', '', 'Media')).toBe('Content/Media');
    expect(domId('Build & Release/~more')).toBe('g-build-release-more');
    expect([initial('events'), initial('  9 lives'), initial('')]).toEqual(['E', '9', '?']);
  });

  it('breadcrumbs, holds and resolve follow the tree', () => {
    const e = normalize({ id: 'm1', label: 'Photos', group: 'Content/Media' });
    expect(crumbs(e)).toEqual(['Content', 'Media', 'Photos']);
    expect(crumbs(null)).toEqual([]);
    const t = tree([e, normalize({ id: 'h', label: 'Home', group: 'Home' })]);
    expect(holds(t.find((g) => g.group === 'Content'), 'm1')).toBe(true);
    expect(holds(t.find((g) => g.group === 'Home'), 'm1')).toBe(false);
    expect(resolve(['h', 'gone', 'm1'], [e, t[0].items[0]]).map((x) => x.id)).toEqual(['h', 'm1']);
  });
});

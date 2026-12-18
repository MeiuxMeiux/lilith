// H14-01 nav registry: grouping, ordering, perm filtering, overflow as data, and a guard
// that no menu item is hard-coded in the shell (fixture product "Nocturne").
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { allowed, createRegistry, flat, fromDoc, normalize, OVERFLOW, tree } from '../src/registry.js';
import { navDoc } from './mock.js';

const GROUPS = ['Settings', 'Fleet', 'Nocturne Lab', 'Content', 'Home', 'Clients', 'Growth', 'Build & Release'];

// 40 fake entries: 5 per group, registered in a scrambled order, some with perms.
function fake() {
  const out = [];
  for (let i = 0; i < 40; i++) {
    const g = GROUPS[i % 8];
    out.push({ id: `e${i}`, label: `Entry ${String(i).padStart(2, '0')}`, group: g, order: 40 - i, perm: i % 10 === 3 ? 'nocturne_events.view' : '', keywords: ['k'] });
  }
  return out;
}

describe('nav registry', () => {
  it('groups 40 fake entries in group order, plugin groups before Settings', () => {
    const reg = createRegistry();
    expect(reg.register(fake(), 'nocturne-events')).toEqual([]);
    const t = tree(reg.entries(), { perms: ['*'] });
    expect(t.map((g) => g.group)).toEqual(['Home', 'Clients', 'Content', 'Growth', 'Build & Release', 'Fleet', 'Nocturne Lab', 'Settings']);
    expect(t.every((g) => g.items.length === 5 && g.more.length === 0)).toBe(true);
    expect(t.flatMap((g) => g.items).length).toBe(40);
    const home = t.find((g) => g.group === 'Home').items;
    expect(home.map((e) => e.order)).toEqual([...home.map((e) => e.order)].sort((a, b) => a - b));
    expect(new Set(t.find((g) => g.group === 'Fleet').items.map((e) => e.group))).toEqual(new Set(['Fleet']));
  });

  it('filters by permission; wildcards `*` and `ns.*`', () => {
    const reg = createRegistry();
    reg.register(fake());
    expect(flat(reg.entries(), { perms: [] }).length).toBe(36);
    expect(flat(reg.entries(), { perms: ['nocturne_events.view'] }).length).toBe(40);
    expect(flat(reg.entries(), { perms: ['nocturne_events.*'] }).length).toBe(40);
    expect(allowed('nocturne_events.view', ['nocturne_guests.*'])).toBe(false);
    expect(allowed('', [])).toBe(true);
    const bad = normalize({ id: 'x', label: 'X', perm: 'not a perm!' });
    expect(allowed(bad.perm, ['member'])).toBe(false);
  });

  it('puts siblings past 8 into `more`, sub-groups split on "/"', () => {
    const many = Array.from({ length: 11 }, (_, i) => ({ id: `m${i}`, label: `M${i}`, group: 'Content/Media', order: i }));
    const t = tree([...many, { id: 'top', label: 'Top', group: 'Content' }].map(normalize));
    const sub = t[0].subs[0];
    expect([t[0].group, sub.group, t[0].items.length]).toEqual(['Content', 'Media', 1]);
    expect([sub.items.length, sub.more.length, OVERFLOW]).toEqual([8, 3, 8]);
    expect(sub.more.map((e) => e.id)).toEqual(['m8', 'm9', 'm10']);
  });

  it('refuses unsafe or duplicate entries; ungrouped go to Plugins; unregister by source', () => {
    const reg = createRegistry();
    const refused = reg.register([{ id: '../x', label: 'X' }, { id: 'a', label: '' }, { id: 'b', label: 'B', tag: 'div' }, { id: 'c', label: 'C' }, { id: 'c', label: 'C2' }], 'p1');
    expect(refused).toEqual(['../x', 'a', 'b', 'c']);
    expect(reg.entries().map((e) => [e.id, e.group])).toEqual([['c', 'Plugins']]);
    reg.unregister('p1');
    expect(reg.entries()).toEqual([]);
  });

  it('accepts single-segment li-* tags (li-backups) and refuses non-li or malformed ones', () => {
    expect(normalize({ id: 'backups', label: 'Backups', tag: 'li-backups' })?.tag).toBe('li-backups');
    for (const tag of ['li-', 'li--x', 'backups', 'li-X', 'li-a-']) expect(normalize({ id: 'x', label: 'X', tag })).toBeNull();
  });

  it('builds from the server nav document, enabled panels only', () => {
    expect(fromDoc(navDoc()).entries().map((e) => e.id)).toEqual(['skins', 'events']);
    expect(fromDoc(null).entries()).toEqual([]);
  });
});

describe('no hard-coded menu item in the shell', () => {
  const files = ['components', 'src'].flatMap((d) => readdirSync(d).map((f) => join(d, f)));
  it('no literal panel link, go: command or label/id object literal', () => {
    for (const f of files) {
      const src = readFileSync(f, 'utf8');
      expect(src, f).not.toMatch(/href="#\/p\/[a-z]|value="go:[a-z]|\{\s*id:\s*'[a-z][^']*',\s*label:/);
    }
  });
});

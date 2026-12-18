// H14-03 palette commands: perm-filtered registry input, pins and recents first, keyword
// search, and a 200-entry budget for the work done per keystroke and per nav render.
import { describe, expect, it } from 'vitest';
import { commands } from '../src/palette.js';
import { defaults } from '../src/rail.js';
import { createRegistry, flat, tree } from '../src/registry.js';
import { score } from '../../../kit/components/CommandPalette.svelte';

const GROUPS = ['Home', 'Clients', 'Content/Media', 'Growth', 'Fleet', 'Settings', 'Nocturne Lab'];
function entries(n) {
  const reg = createRegistry();
  reg.register(Array.from({ length: n }, (_, i) => ({
    id: `e${i}`, label: `Entry ${i}`, tag: 'li-nocturne-entry', group: GROUPS[i % GROUPS.length], order: i,
    perm: i % 5 === 0 ? 'nocturne_events.view' : '', keywords: i === 7 ? ['attendees', 'rsvp'] : [],
  })));
  return reg.entries();
}

describe('palette commands', () => {
  it('lists only entries the user may see (perm filter happens before the palette)', () => {
    const all = entries(20);
    const none = commands(flat(all, { perms: [] }), defaults()).filter((c) => c.value.startsWith('go:'));
    const some = commands(flat(all, { perms: ['nocturne_events.*'] }), defaults()).filter((c) => c.value.startsWith('go:'));
    expect(none.length).toBe(16);
    expect(some.length).toBe(20);
    expect(none.some((c) => c.value === 'go:e5')).toBe(false);
  });

  it('pins, then recents, then the rest, each entry once; actions last', () => {
    const list = flat(entries(10), { perms: ['*'] });
    const ui = { ...defaults(), pins: ['e3', 'gone'], recents: ['e3', 'e4', 'e1'] };
    const c = commands(list, ui, 'e4');
    expect(c.slice(0, 3).map((x) => [x.value, x.hint])).toEqual([['go:e3', 'Pinned'], ['go:e4', 'Recent'], ['go:e1', 'Recent']]);
    const gos = c.filter((x) => x.value.startsWith('go:')).map((x) => x.value);
    expect(new Set(gos).size).toBe(gos.length);
    expect(gos.length).toBe(10);
    expect(c.slice(-4).map((x) => x.value)).toEqual(['pin:e4', ':rail', ':density', ':reload']);
    expect(commands(list, ui, 'e3').find((x) => x.value === 'unpin:e3').text).toBe('Unpin Entry 3');
  });

  it('hints show the group path; keywords carry entry keywords and groups', () => {
    const list = flat(entries(10), { perms: ['*'] });
    const c = commands(list, defaults());
    const e2 = c.find((x) => x.value === 'go:e2');
    expect(e2.hint).toBe('Content / Media');
    const e7 = c.find((x) => x.value === 'go:e7');
    expect(e7.keywords).toContain('attendees');
    expect(score(e7.keywords, 'rsvp')).toBeGreaterThan(0);
    expect(score(e7.text, 'rsvp')).toBe(0);
  });

  it('action labels follow the rail state', () => {
    const c = commands([], { ...defaults(), collapsed: true, density: 'comfortable' });
    expect(c.map((x) => x.text)).toEqual(['Expand menu', 'Compact rows', 'Reload navigation']);
  });
});

describe('200-entry budget (happy-dom has no layout; this times the per-interaction JS)', () => {
  it('tree + flat + commands + one keystroke of scoring stay under 16 ms', () => {
    const all = entries(200);
    const t0 = performance.now();
    const t = tree(all, { perms: ['*'] });
    const list = flat(all, { perms: ['*'] });
    const c = commands(list, { ...defaults(), pins: ['e1'], recents: ['e2'] }, 'e3');
    const hits = c.map((x) => Math.max(score(x.text, 'ent19'), score(x.keywords, 'ent19'))).filter((s) => s > 0);
    const ms = performance.now() - t0;
    expect(t.reduce((n, g) => n + g.items.length + g.more.length + g.subs.reduce((m, s) => m + s.items.length + s.more.length, 0), 0)).toBe(200);
    expect(hits.length).toBeGreaterThan(0);
    expect(ms).toBeLessThan(16);
  });
});

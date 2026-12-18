import { describe, expect, it } from 'vitest';
import { fromHash, groups, panels, toHash } from '../src/nav.js';
import { navDoc } from './mock.js';

describe('nav model', () => {
  it('keeps enabled panels only, in order', () => {
    expect(panels(navDoc()).map((p) => p.id)).toEqual(['skins', 'events']);
  });

  it('drops unsafe tags/ids, duplicates and non-true enabled flags', () => {
    const doc = { panels: [
      { id: 'a', tag: 'div', enabled: true },
      { id: 'b', tag: 'li-x"><img', enabled: true },
      { id: '../c', tag: 'li-ok-x', enabled: true },
      { id: 'd', tag: 'li-ok-x', enabled: 'true' },
      { id: 'e', tag: 'li-ok-x', enabled: true },
      { id: 'e', tag: 'li-ok-y', enabled: true },
    ] };
    expect(panels(doc).map((p) => [p.id, p.tag, p.group])).toEqual([['e', 'li-ok-x', 'Plugins']]);
    expect(panels(null)).toEqual([]);
  });

  it('groups in first-seen order and round-trips hashes', () => {
    expect(groups(panels(navDoc())).map((g) => g.group)).toEqual(['Appearance', 'Plugins']);
    expect(fromHash(toHash('events'))).toBe('events');
    expect(fromHash('#/p/../x')).toBe('');
  });
});

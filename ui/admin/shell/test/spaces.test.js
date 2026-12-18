// W3-05b spaces model: validation, placement, landing, entry panel; perms never filter.
import { describe, expect, it } from 'vitest';
import { model } from '../src/nav.js';
import { entry, inSpace, landingOf, spaceOf, spaces } from '../src/spaces.js';
import doc from './fixtures/nav-spaces.json';

describe('spaces model', () => {
  it('keeps safe, unique spaces and drops bad landings', () => {
    const d = { spaces: [{ id: 'desk', label: 'Desk' }, { id: 'desk' }, { id: '../x' }, { id: 'news', landing: '<b>' }, null] };
    expect(spaces(d)).toEqual([
      { id: 'desk', label: 'Desk', icon: '', landing: '' },
      { id: 'news', label: 'news', icon: '', landing: '' },
    ]);
    expect(spaces(null)).toEqual([]);
  });

  it('model: entries carry space/personal, perms are not re-checked, landing and rail', () => {
    const m = model(doc);
    expect(m.entries.map((e) => [e.id, e.space, e.personal])).toContainEqual(['nocturne-news-queue', 'newsroom', false]);
    expect(m.entries.find((e) => e.id === 'account').personal).toBe(true);
    expect(m.entries.every((e) => e.perm === '')).toBe(true);
    expect([m.landing, m.rail, m.spaces.length]).toEqual(['desk', true, 3]);
  });

  it('rail needs more than one space; an unknown landing falls back to the first space', () => {
    const one = { ...doc, spaces: [doc.spaces[1]], landing: 'nope' };
    expect([model(one).rail, model(one).landing]).toEqual([false, 'desk']);
    expect(landingOf({}, [])).toBe('');
  });

  it('inSpace / spaceOf / entry', () => {
    const { entries, spaces: list } = model(doc);
    expect(inSpace(entries, 'desk').map((e) => e.id)).toEqual(['nocturne-desk-drafts', 'nocturne-desk-posts']);
    expect(spaceOf(entries, 'nocturne-news-queue')).toBe('newsroom');
    expect(spaceOf(entries, 'account')).toBe('');
    expect(entry(entries, list, 'desk')).toBe('nocturne-desk-drafts');
    expect(entry(entries, [{ id: 'desk', landing: 'gone' }], 'desk')).toBe('nocturne-desk-drafts');
    expect(entry(entries, list, 'nope')).toBe('');
  });
});

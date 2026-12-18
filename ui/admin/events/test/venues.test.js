// The Venues view: the Events | Venues switch, search, edit (events.manage), 403 in words.
import { describe, expect, it } from 'vitest';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { B } from './mock.js';

const open = async (opts) => {
  const m = await mount(opts);
  await change(q(m.el, 'li-segmented[data-view]'), { value: 'venues' });
  return m;
};

describe('li-events Venues view', () => {
  it('the view switch shows venues with their event count, and back to events', async () => {
    const { el, s } = await open();
    expect(qa(el, '[data-venue-row]').map((r) => r.dataset.venueRow)).toEqual(['v1']);
    expect(text(el, '[data-venue-row="v1"] [data-uses]')).toBe('1 event');
    expect(q(el, '[data-list]')).toBeNull();
    expect(s.calls).toEqual([]);
    await change(q(el, 'li-segmented[data-view]'), { value: 'events' });
    expect(q(el, '[data-venues]')).toBeNull();
    expect(q(el, '[data-list]')).not.toBeNull();
  });

  it('search narrows by name, city or address and says when nothing matches', async () => {
    const { el } = await open();
    await type(el, 'venue-search', 'leeds');
    expect(qa(el, '[data-venue-row]').length).toBe(1);
    await type(el, 'venue-search', 'nowhere');
    expect(qa(el, '[data-venue-row]').length).toBe(0);
    expect(text(el, '[data-venues-empty]')).toBe('No venues match that search.');
  });

  it('edit sends the whole venue and the event list shows the new name', async () => {
    const { el, s } = await open();
    await act(el, 'venue-edit');
    expect(text(el, '[data-venue-warn]')).toContain('1 event');
    await type(el, 'venue-name', 'The New Vault');
    await type(el, 'venue-url', 'https://vault.example');
    await act(el, 'venue-save');
    expect(s.last(`${B}/venues/v1`)).toEqual({ id: 'v1', name: 'The New Vault', city: 'Leeds', address: '', url: 'https://vault.example' });
    expect(text(el, '[data-venue-done]')).toBe('Saved The New Vault.');
    await change(q(el, 'li-segmented[data-view]'), { value: 'events' });
    expect(text(el, '[data-event="e1"]')).toContain('The New Vault');
  });

  it('a blank name sends nothing; a 403 says it needs events.manage', async () => {
    const { el, s } = await open({ noManage: true });
    await act(el, 'venue-edit');
    await type(el, 'venue-name', '  ');
    await act(el, 'venue-save');
    expect(text(el, '[data-venue-edit-err]')).toBe('Give the venue a name.');
    expect(s.calls).toEqual([]);
    await type(el, 'venue-name', 'Vault');
    await act(el, 'venue-save');
    expect(text(el, '[data-venue-edit-err]')).toBe('Editing venues needs events.manage.');
  });
});

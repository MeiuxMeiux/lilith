// Retire and restore (card A2-08): Retire in Detail, the 409 names the page, Show > Retired
// lists what left with Restore, bulk retire asks first and names what it skipped.
import { describe, expect, it } from 'vitest';
import { act, fire, mount, q, qa, text } from './helpers.js';
import { MOON } from './mock.js';

const M = (id, alt) => ({ ...MOON, id, meta: { ...MOON.meta, alt } });
const SEED = [M('a', 'Moon over the Vault'), M('b', 'Crowd'), M('c', 'Flyer')];
const ids = (el) => qa(el, '[data-item]').map((n) => n.dataset.item);
const show = (el, value) => fire(q(el, 'li-select[data-field="needs"]'), 'change', { value });
const tickIt = (el, id) => fire(q(el, `[data-item="${id}"] li-check[data-pick]`), 'change', { checked: true });
const open = (el, id) => act(el, 'open', `[data-item="${id}"]`);

describe('retire and restore', () => {
  it('Retire in Detail is refused with the page named, then retires once unused', async () => {
    const { el, s } = await mount({ seed: SEED });
    s.uses.a = [{ owner: 'Home', published: true }];
    await open(el, 'a');
    await act(el, 'retire', '[data-detail]');
    expect(text(el, '.err[role="alert"]')).toBe('Still shown on Home. Take it off first.');
    expect(ids(el)).toContain('a');
    s.uses.a = [{ owner: 'Home', published: false }];
    await act(el, 'retire', '[data-detail]');
    expect(ids(el)).not.toContain('a');
    expect(q(el, '[data-detail]')).toBeNull();
    expect(text(el, '[data-done]')).toMatch(/^Retired\./);
    const post = s.calls.find((c) => c.path === '/p/media/items/a/retire');
    expect(post.headers.get('x-csrf-token')).toBe('csrf-nocturne');
  });

  it('Show > Retired lists retired files; Restore brings one back unchanged', async () => {
    const { el, s } = await mount({ seed: SEED });
    await open(el, 'b');
    await act(el, 'retire', '[data-detail]');
    await show(el, 'retired');
    expect(q(el, '[data-grid]')).toBeNull();
    expect(qa(el, '[data-retired-item]').map((n) => n.dataset.retiredItem)).toEqual(['b']);
    await act(el, 'restore', '[data-retired-item="b"]');
    expect(text(el, '[data-restored]')).toBe('Restored Crowd.');
    expect(q(el, '[data-retired-empty]')).not.toBeNull();
    await show(el, '');
    expect(ids(el)).toContain('b');
    expect(s.items.find((i) => i.id === 'b').meta.alt).toBe('Crowd');
  });

  it('bulk retire asks first, lists names, skips an item in use and names its page', async () => {
    const { el, s } = await mount({ seed: SEED });
    s.uses.c = [{ owner: 'Tour page', published: true }];
    await tickIt(el, 'a');
    await tickIt(el, 'c');
    await act(el, 'bulk-retire');
    expect(s.calls.some((c) => c.path === '/p/media/retire')).toBe(false);
    expect(qa(el, '[data-retire-confirm] li').map((n) => n.textContent)).toEqual(['Moon over the Vault', 'Flyer']);
    await act(el, 'retire-go');
    expect(s.calls.find((c) => c.path === '/p/media/retire').body).toEqual({ ids: ['a', 'c'] });
    expect(text(el, '[data-retire-done]')).toMatch(/^Retired 1 item\./);
    expect(text(el, '[data-retire-failed]')).toBe('Flyer: Still shown on Tour page. Take it off first.');
    expect(ids(el).sort()).toEqual(['b', 'c']);
    expect(q(el, '[data-retire-confirm]')).toBeNull();
  });

  it('an upload-only role is told no, and the library stays open', async () => {
    const { el } = await mount({ seed: SEED, uploadOnly: true });
    await open(el, 'a');
    await act(el, 'retire', '[data-detail]');
    expect(text(el, '.err[role="alert"]')).toBe('Your role cannot do that here.');
    expect(q(el, '[data-denied]')).toBeNull();
    await show(el, 'retired');
    expect(text(el, '[data-retired] .err')).toBe('Your role cannot do that here.');
  });
});

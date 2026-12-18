// Library at scale: filters, sorts, total size, Next to fix and bulk details.
import { describe, expect, it } from 'vitest';
import { act, fire, mount, q, qa, text, type, wait } from './helpers.js';
import { MOON } from './mock.js';
import { meta } from '../src/api.js';
import { merge, narrow, next, total } from '../src/filters.js';

const M = (id, o = {}, m = {}) => ({ ...MOON, id, created_at: o.created_at ?? 1, ...o, meta: { ...MOON.meta, ...m } });
const SEED = [
  M('a', { bytes: 9000, created_at: 3 }, { alt: '', licence: '', focal_x: 0.2, focal_y: 0.8 }),
  M('b', { bytes: 90000, created_at: 2 }, { alt: 'Crowd at the Vault', licence: '', has_person: true }),
  M('c', { kind: 'audio', mime: 'audio/mpeg', bytes: 500, created_at: 1 }, { alt: '', licence: 'owned', credit: 'Zed' }),
  M('d', { kind: 'file', mime: 'application/pdf', bytes: 100, created_at: 4 }, { alt: 'Rider', licence: 'owned' }),
];
const ids = (el) => qa(el, '[data-item]').map((n) => n.dataset.item);
const sel = (el, k, value) => fire(q(el, `li-select[data-field="${k}"]`), 'change', { value });
const tickIt = (el, id) => fire(q(el, `[data-item="${id}"] li-check[data-pick]`), 'change', { checked: true });

describe('media filters (pure)', () => {
  const items = SEED.map((i) => ({ ...i, meta: meta(i.meta) }));
  it('filters by type and need, sorts newest, largest or by name', () => {
    expect(narrow(items, { type: 'pdf' }).map((i) => i.id)).toEqual(['d']);
    expect(narrow(items, { type: 'image', needs: 'licence' }).map((i) => i.id)).toEqual(['a', 'b']);
    expect(narrow(items, { needs: 'alt' }).map((i) => i.id)).toEqual(['a']);
    expect(narrow(items, { needs: 'person' }).map((i) => i.id)).toEqual(['b']);
    expect(narrow(items, { sort: 'big' }).map((i) => i.id)).toEqual(['b', 'a', 'c', 'd']);
    expect(narrow(items, { sort: 'name' }).map((i) => i.id)).toEqual(['b', 'a', 'd', 'c']);
    expect(total(items)).toBe(99600);
  });
  it('next to fix skips done items and wraps', () => {
    const l = narrow(items);
    expect(next(l, 'a')?.id).toBe('b');
    expect(next(l, 'b')?.id).toBe('a');
    expect(next([items[3]], 'd')).toBeNull();
  });
  it('merge keeps alt and focal point; blanks change nothing', () => {
    const m = meta(SEED[0].meta);
    expect(merge(m, { credit: ' ', licence: 'CC BY 4.0', consent: '' })).toEqual({ ...m, licence: 'CC BY 4.0' });
    expect(merge(m, { credit: 'Ana', consent: 'ours' })).toMatchObject({ credit: 'Ana', consent: 'ours', alt: '', focal_x: 0.2, focal_y: 0.8 });
  });
});

describe('li-admin-media at scale', () => {
  it('shows counts and library size; the to-do chip opens that filter', async () => {
    const { el } = await mount({ seed: SEED });
    expect(text(el, '[data-total]')).toBe('4 items · 100 kB in the library');
    await act(el, 'todo');
    expect(ids(el)).toEqual(['a', 'b']);
    await sel(el, 'sort', 'big');
    expect(ids(el)).toEqual(['b', 'a']);
    expect(text(el, '[data-total]')).toMatch(/^2 of 4 items/);
  });

  it('one save sets licence + credit on 20 items without touching alt or focal points', async () => {
    const seed = Array.from({ length: 20 }, (_, n) => M(`i${n}`, { created_at: n }, { alt: `Pic ${n}`, licence: '', focal_x: n / 20 }));
    const { el, s } = await mount({ seed });
    for (const i of seed) await tickIt(el, i.id);
    expect(text(el, '[data-bulk] h3')).toBe('Details for 20 items');
    await type(q(el, 'li-input[data-field="bulk-licence"]'), 'owned');
    await type(q(el, 'li-input[data-field="bulk-credit"]'), 'Nocturne crew');
    await act(el, 'bulk-save');
    await wait();
    expect(s.calls.filter((c) => c.method === 'POST')).toHaveLength(20);
    s.items.forEach((i, n) => expect(i.meta).toMatchObject({ alt: `Pic ${n}`, focal_x: n / 20, licence: 'owned', credit: 'Nocturne crew' }));
    expect(text(el, '[data-bulk-done]')).toBe('Saved details on 20 items.');
    expect(q(el, '[data-bulk]')).toBeNull();
  });

  it('all-blank details cannot be saved', async () => {
    const { el } = await mount({ seed: SEED });
    await tickIt(el, 'a');
    expect(q(el, 'li-button[data-act="bulk-save"]').disabled).toBe(true);
  });

  it('a refused generated + person item is named; the others still save', async () => {
    const { el, s } = await mount({ seed: SEED });
    await tickIt(el, 'a');
    await tickIt(el, 'b');
    await fire(q(el, 'li-select[data-field="bulk-consent"]'), 'change', { value: 'generated' });
    await act(el, 'bulk-save');
    expect(s.items.find((i) => i.id === 'a').meta.consent).toBe('generated');
    expect(s.items.find((i) => i.id === 'b').meta.consent).toBe('owner_supplied');
    expect(text(el, '[data-bulk-done]')).toBe('Saved details on 1 item.');
    expect(text(el, '[data-bulk-failed]')).toBe('Crowd at the Vault: The library refused that file (a generated image of a person is never allowed).');
  });

  it('an upload-only role gets No access on a bulk save, after one try', async () => {
    const { el, s } = await mount({ seed: SEED, uploadOnly: true });
    await tickIt(el, 'a');
    await tickIt(el, 'b');
    await type(q(el, 'li-input[data-field="bulk-licence"]'), 'owned');
    await act(el, 'bulk-save');
    expect(s.calls.filter((c) => c.method === 'POST')).toHaveLength(1);
    expect(text(el, '[data-denied]')).toMatch(/^No access/);
  });

  it('Next to fix moves through the to-do list', async () => {
    const { el } = await mount({ seed: SEED });
    await act(el, 'open', '[data-item="a"]');
    await act(el, 'next');
    expect(q(el, '[data-detail]').dataset.detail).toBe('b');
  });
});

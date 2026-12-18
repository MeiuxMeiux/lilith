// li-media-picker: images only, single Choose emits {items:[{id, src, alt}]} with the best
// variant as src; multiple keeps the order checked; drop inside uploads and pre-checks.
import { afterEach, describe, expect, it } from 'vitest';
import { act, fire, mount, q, qa, wait } from './helpers.js';
import { MOON, png } from './mock.js';

afterEach(() => document.body.replaceChildren());
const PDF = { ...MOON, id: 'p1', kind: 'file', mime: 'application/pdf' };
const SUN = { ...MOON, id: 'm9', created_at: 5, meta: { ...MOON.meta, alt: 'The sun' } };
const catchPick = (el) => {
  const got = [];
  el.addEventListener('pick', (e) => got.push(e.detail));
  return got;
};

describe('picker', () => {
  it('closed: no requests; open: lists images only', async () => {
    const { el, s } = await mount({ seed: [MOON, PDF] }, 'li-media-picker');
    expect(s.calls).toEqual([]);
    el.open = true;
    await wait();
    expect(qa(el, '[data-item]').map((n) => n.dataset.item)).toEqual(['m0']);
  });

  it('single: Choose emits the best raster variant as src and the alt', async () => {
    const { el } = await mount({}, 'li-media-picker', { open: true });
    const got = catchPick(el);
    await act(el, 'choose', '[data-item="m0"]');
    expect(got).toEqual([{ items: [{ id: 'm0', src: '/p/media/m0/w390.jpg', alt: 'A full moon' }] }]);
    expect(el.open).toBe(false);
  });

  it('multiple: Add selected keeps the order checked; a drop uploads and pre-checks', async () => {
    const { el } = await mount({ seed: [MOON, SUN] }, 'li-media-picker', { open: true, multiple: true });
    const got = catchPick(el);
    await fire(q(el, 'li-check[data-pick="m0"]'), 'change', { checked: true });
    await fire(q(el, 'li-check[data-pick="m9"]'), 'change', { checked: true });
    await fire(q(el, 'li-file-drop[data-drop]'), 'files', { files: [png('n.png')], rejected: [] });
    expect(q(el, 'li-check[data-pick="m1"]').checked).toBe(true);
    await act(el, 'add');
    expect(got[0].items.map((i) => i.id)).toEqual(['m0', 'm9', 'm1']);
  });
});

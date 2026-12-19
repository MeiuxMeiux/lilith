// Staff previews after a reload (card A2-05): with no local preview in this session,
// grid tiles load the smallest cut lazily over the colour block, the block stays on error,
// crop previews use a larger cut, and the picker shows the same tiles.
import { afterEach, describe, expect, it } from 'vitest';
import { act, mount, q, qa, wait } from './helpers.js';
import { crop, tile } from '../src/library.js';

afterEach(() => document.body.replaceChildren());

describe('staff previews', () => {
  it('a fresh load shows yesterday\'s upload: lazy small tile over the colour block', async () => {
    const { el } = await mount();
    const thumb = q(el, '[data-item="m0"] [data-thumb]');
    expect(thumb.style.getPropertyValue('--tint')).toBe('#223344');
    expect(thumb.dataset.state).toBe('loading');
    const img = thumb.querySelector('img');
    expect(img.getAttribute('src')).toBe('/p/media/items/m0/preview/small');
    expect(img.getAttribute('loading')).toBe('lazy');
    expect(img.classList.contains('shown')).toBe(false);
    img.dispatchEvent(new Event('load'));
    await wait();
    expect(thumb.dataset.state).toBe('shown');
    expect(img.classList.contains('shown')).toBe(true);
  });

  it('a failed load keeps the colour block and the kind label', async () => {
    const { el } = await mount();
    const thumb = q(el, '[data-item="m0"] [data-thumb]');
    thumb.querySelector('img').dispatchEvent(new Event('error'));
    await wait();
    expect(thumb.dataset.state).toBe('error');
    expect(thumb.querySelector('img')).toBeNull();
    expect(thumb.textContent.trim()).toBe('image');
    expect(thumb.style.getPropertyValue('--tint')).toBe('#223344');
  });

  it('opening an item after a reload gives crop previews from the large cut', async () => {
    const { el } = await mount();
    await act(el, 'open', '[data-item="m0"]');
    expect(q(el, '[data-crops-later]')).toBeNull();
    const srcs = qa(el, '[data-crops] img').map((n) => n.getAttribute('src'));
    expect(srcs).toEqual(['/p/media/items/m0/preview/large', '/p/media/items/m0/preview/large']);
    expect(q(el, 'li-focal-point[data-field="focal"]').src).toBe('/p/media/items/m0/preview/large');
  });

  it('non-images get no preview URL; ids are encoded', () => {
    expect(tile({ id: 'a1', kind: 'audio' })).toBe('');
    expect(crop({ id: 'x/y', kind: 'image' })).toBe('/p/media/items/x%2Fy/preview/large');
    expect(tile(null)).toBe('');
  });
});

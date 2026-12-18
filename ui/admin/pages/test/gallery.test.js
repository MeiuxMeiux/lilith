// Gallery block end to end in the editor: shown as a form (not "kept"), alt per image,
// reorder by keyboard (Alt+Arrow on a handle, focus follows, the block itself stays put)
// and by drag, remove, Add images through li-media-picker, the image block's library pick,
// and the save PUT carrying the edited gallery. Pure reorder/add/problems at the end.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { client } from '../../shell/src/api.js';
import { server as media } from '../../media/test/mock.js';
import { add, problems, reorder } from '../src/gallery.js';
import { act, change, key, pick, q, qa, type, wait } from './helpers.js';
import { B, server } from './mock.js';

afterEach(() => document.body.replaceChildren());
const G = (n) => ({ src: `/p/media/g${n}/w390.jpg`, alt: `Shot ${n}` });

async function mount(img = { kind: 'image', src: '/media/moon.webp', alt: 'Moon' }) {
  const s = server();
  const m = media();
  s.blocks = [{ kind: 'gallery', images: [G(1), G(2), G(3)] }, img];
  const api = client({ fetch: (u, i) => (String(u).startsWith('/p/media') ? m.fetch(u, i) : s.fetch(u, i)), csrf: () => 'csrf-nocturne' });
  const el = document.createElement('li-admin-pages');
  el.api = api;
  document.body.append(el);
  await wait();
  await pick(el, s);
  return { el, s };
}
const alts = (el) => qa(el, '[data-img] li-input[data-field="img-alt"]').map((n) => n.value);
const saved = async (el, s) => (await act(el, 'save'), s.calls.find((c) => c.url === `${B}/2/blocks`).body.blocks);

describe('gallery block', () => {
  it('keyboard and drag reorder, alt edit, remove: the PUT carries the result', async () => {
    const { el, s } = await mount();
    expect(q(el, '[data-block="0"] [data-kept]')).toBeNull();
    expect(alts(el)).toEqual(['Shot 1', 'Shot 2', 'Shot 3']);
    await key(q(el, '[data-img="0"] [data-img-handle]'), 'ArrowDown', { altKey: true });
    expect(alts(el)).toEqual(['Shot 2', 'Shot 1', 'Shot 3']);
    expect(el.shadowRoot.activeElement).toBe(q(el, '[data-img="1"] [data-img-handle]'));
    expect(q(el, '[data-block="0"]').dataset.kind).toBe('gallery');
    const item = (i) => q(el, `[data-img="${i}"]`);
    item(2).dispatchEvent(new Event('dragstart', { bubbles: true }));
    item(0).dispatchEvent(new Event('drop', { bubbles: true, cancelable: true }));
    await wait();
    expect(alts(el)).toEqual(['Shot 3', 'Shot 2', 'Shot 1']);
    await type(q(el, '[data-img="0"] li-input[data-field="img-alt"]'), 'Crowd');
    await act(el, 'img-remove', '[data-img="2"]');
    const [g] = await saved(el, s);
    expect(g).toEqual({ kind: 'gallery', images: [{ ...G(3), alt: 'Crowd' }, G(2)] });
  });

  it('Add images opens the picker (multiple) and appends the picks in order', async () => {
    const { el, s } = await mount();
    await act(el, 'gallery-add');
    const pk = q(el, '[data-block="0"] li-media-picker');
    expect(pk.open).toBe(true);
    await change(pk.shadowRoot.querySelector('li-check[data-pick="m0"]'), { checked: true });
    pk.shadowRoot.querySelector('li-button[data-act="add"]').click();
    await wait();
    expect(alts(el)).toEqual(['Shot 1', 'Shot 2', 'Shot 3', 'A full moon']);
    const [g] = await saved(el, s);
    expect(g.images[3]).toEqual({ src: '/p/media/m0/w390.jpg', alt: 'A full moon' });
  });

  it('the image block picks from the library: src set, empty alt filled', async () => {
    const { el, s } = await mount({ kind: 'image', src: '', alt: '' });
    await act(el, 'image-pick', '[data-block="1"]');
    const pk = q(el, '[data-block="1"] li-media-picker');
    pk.shadowRoot.querySelector('[data-item="m0"] li-button[data-act="choose"]').click();
    await wait();
    const [, img] = await saved(el, s);
    expect(img).toEqual({ kind: 'image', src: '/p/media/m0/w390.jpg', alt: 'A full moon' });
  });

  it('pure helpers: reorder edges, add skips duplicates, problems', () => {
    expect(reorder([1, 2, 3], 0, 2)).toEqual([2, 3, 1]);
    const xs = [1, 2];
    expect(reorder(xs, 0, 5)).toBe(xs);
    expect(add([G(1)], [G(1), { src: '/p/media/x/a.jpg' }])).toEqual([G(1), { src: '/p/media/x/a.jpg', alt: '' }]);
    expect(problems({ images: [] })[0]).toMatch(/at least one/);
    expect(problems({ images: [G(1), { src: 'a', alt: ' ' }] })[0]).toMatch(/image 2 needs alt/);
  });
});

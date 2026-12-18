// The library panel: grid + to-do badges, drop 3 images (raw upload, CSRF, one by one),
// edit alt / licence / focal point (meta POST body exact), crop previews follow the focal
// point, where-used, search, 403 = No access, upload refusal in plain words.
import { afterEach, describe, expect, it } from 'vitest';
import { act, fire, mount, q, qa, text, type } from './helpers.js';
import { png } from './mock.js';

afterEach(() => document.body.replaceChildren());
const drop = (el, files) => fire(q(el, 'li-file-drop[data-drop]'), 'files', { files, rejected: [] });

describe('library', () => {
  it('lists items; a complete item has no to-do badge', async () => {
    const { el, s } = await mount();
    expect(s.lines()).toEqual(['GET /p/media/items']);
    expect(qa(el, '[data-item]').map((n) => n.dataset.item)).toEqual(['m0']);
    expect(qa(el, '[data-todo]')).toEqual([]);
    expect(q(el, '[data-left]')).toBeNull();
  });

  it('drop 3 images: three raw uploads with CSRF, badges for missing alt + licence, the last opens', async () => {
    const { el, s } = await mount();
    s.calls.length = 0;
    await drop(el, [png('a.png'), png('b.png'), png('c.png')]);
    const ups = s.calls.filter((c) => c.path === '/p/media/upload');
    expect(ups).toHaveLength(3);
    expect(ups[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(ups[0].headers.get('content-type')).toBe('image/png');
    expect(ups[0].body).toBeInstanceOf(File);
    expect(ups[0].query.get('consent')).toBe('owner_supplied');
    expect(text(el, '[data-done]')).toBe('Uploaded 3 files.');
    expect(qa(el, '[data-item]').map((n) => n.dataset.item)).toEqual(['m3', 'm2', 'm1', 'm0']);
    expect(qa(el, '[data-item="m1"] [data-todo]').map((n) => n.dataset.todo)).toEqual(['alt', 'licence']);
    expect(text(el, '[data-left]')).toBe('3 to do');
    expect(q(el, '[data-detail="m3"]')).not.toBeNull();
  });

  it('set alt, licence and focal point: the meta POST carries the whole Meta; badges clear', async () => {
    const { el, s } = await mount();
    await drop(el, [png('a.png')]);
    await type(q(el, 'li-input[data-field="alt"]'), 'Crowd at night');
    await type(q(el, 'li-input[data-field="licence"]'), 'owned');
    await fire(q(el, 'li-focal-point[data-field="focal"]'), 'focal', { x: 0.25, y: 0.75 });
    const img = q(el, '[data-crop="phone"] img');
    expect(img.style.getPropertyValue('object-position')).toBe('25% 75%');
    expect(q(el, '[data-crop="desktop"] img').getAttribute('class')).toBe('ratio-desktop');
    s.calls.length = 0;
    await act(el, 'save', '[data-detail]');
    const post = s.calls.find((c) => c.path === '/p/media/items/m1/meta');
    expect(post.method).toBe('POST');
    expect(post.body).toEqual({ alt: 'Crowd at night', credit: '', licence: 'owned', source_url: '', consent: 'owner_supplied', has_person: false, focal_x: 0.25, focal_y: 0.75 });
    expect(qa(el, '[data-item="m1"] [data-todo]')).toEqual([]);
    expect(text(el, '[data-done]')).toBe('Saved.');
  });

  it('where-used lists owners with published chips; unused says so', async () => {
    const { el, s } = await mount();
    s.uses.m0 = [{ owner: 'page:2', published: true }];
    await act(el, 'open', '[data-item="m0"]');
    expect(text(el, '[data-uses]')).toMatch(/page:2\s*published/);
    s.uses.m0 = [];
    await act(el, 'close');
    await act(el, 'open', '[data-item="m0"]');
    expect(q(el, '[data-unused]')).not.toBeNull();
  });

  it('search filters by alt, credit, licence or type', async () => {
    const { el } = await mount();
    await drop(el, [png('a.png')]);
    await type(q(el, 'li-input[data-field="q"]'), 'moon');
    expect(qa(el, '[data-item]').map((n) => n.dataset.item)).toEqual(['m0']);
  });

  it('403 shows No access; a refused upload says why', async () => {
    const { el } = await mount({ denied: true });
    expect(q(el, '[data-denied]')).not.toBeNull();
    const r = await mount({ refuse: { status: 413, error: 'too_large' } });
    await drop(r.el, [png('big.png')]);
    expect(text(r.el, '[role="alert"]')).toBe('That file is too large for the library.');
  });
});

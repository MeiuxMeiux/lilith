// The post fields panel against the mock pages server plus a mock post route (fixture
// "Nocturne"): shown for kind `post` only; excerpt count; cover from the picker with alt
// required; tag chips add/remove; Save PUTs only what changed; a refused tag is explained.
import { afterEach, describe, expect, it } from 'vitest';
import { client } from '../../shell/src/api.js';
import { act, key, pick, q, qa, text, type, wait } from './helpers.js';
import { B, json, server } from './mock.js';

afterEach(() => document.body.replaceChildren());
const POST = `${B}/2/post`;

async function mount(kind = 'post') {
  const s = server();
  s.nodes[2] = { kind };
  s.post = { excerpt: 'Night notes.', cover: null, tags: ['radio'] };
  const base = s.fetch;
  const fetch = async (url, init = {}) => {
    if (String(url) !== POST) return base(url, init);
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: POST, method, body });
    if (method === 'PUT' && body.tags?.includes('nope')) return json({ error: 'bad_tag', tag: 'nope' }, 422);
    if (method === 'PUT') {
      const cover = 'cover' in body ? body.cover && { ...body.cover, src: `/media/${body.cover.media}.webp` } : s.post.cover;
      s.post = { ...s.post, ...body, cover };
    }
    return json(s.post);
  };
  s.api = client({ fetch, csrf: () => 'csrf-nocturne' });
  const el = document.createElement('li-admin-pages');
  el.api = s.api;
  document.body.append(el);
  await wait();
  await pick(el, s, 2);
  return { el, s };
}
const field = (el, f) => q(el, `[data-post] li-input[data-field="${f}"]`);
const tags = (el) => qa(el, '[data-post] [data-tag]').map((n) => n.dataset.tag);

describe('post fields', () => {
  it('only a post gets them; a page shows none and never calls the post route', async () => {
    const { el, s } = await mount('page');
    expect(q(el, '[data-post]')).toBeNull();
    expect(s.lines()).not.toContain(`GET ${POST}`);
  });

  it('loads excerpt and tags; the excerpt hint counts characters', async () => {
    const { el } = await mount();
    expect(field(el, 'excerpt').value).toBe('Night notes.');
    expect(field(el, 'excerpt').hint).toMatch(/^12 \/ 200/);
    expect(tags(el)).toEqual(['radio']);
    expect(q(el, '[data-preview-link]').getAttribute('href')).toBe(`${B}/2/preview`);
  });

  it('nothing changed = no request', async () => {
    const { el, s } = await mount();
    await act(el, 'post-save');
    expect(s.lines()).toEqual([]);
    expect(text(el, '[data-post-saved]')).toBe('Nothing changed.');
  });

  it('cover from the picker needs alt, then saves by media id with tags and excerpt', async () => {
    const { el, s } = await mount();
    const picker = q(el, '[data-post] li-media-picker');
    picker.dispatchEvent(new CustomEvent('pick', { detail: { items: [{ id: 'm7', src: '/media/m7.webp', alt: '' }] } }));
    await wait();
    expect(q(el, '[data-cover] img').getAttribute('src')).toBe('/media/m7.webp');
    await act(el, 'post-save');
    expect(s.lines()).toEqual([]);
    expect(field(el, 'cover-alt').error).toBe('Alt text is required.');
    await type(field(el, 'cover-alt'), 'The moon over the bay');
    await type(field(el, 'tag'), '#late, night radio');
    await act(el, 'tag-add');
    expect(tags(el)).toEqual(['radio', 'late', 'night']);
    await act(el, 'tag-remove', '[data-tag="radio"]');
    await type(field(el, 'excerpt'), ' New show tonight. ');
    await act(el, 'post-save');
    expect(s.calls.map((c) => [c.method, c.url, c.body])).toEqual([['PUT', POST, {
      excerpt: 'New show tonight.', cover: { media: 'm7', alt: 'The moon over the bay' }, tags: ['late', 'night'],
    }]]);
    expect(text(el, '[data-post-saved]')).toBe('Post details saved.');
  });

  it('Enter adds a tag; a bad tag stays typed with the reason; a refused tag is explained', async () => {
    const { el, s } = await mount();
    await type(field(el, 'tag'), 'two words!');
    await key(field(el, 'tag'), 'Enter');
    expect(field(el, 'tag').error).toMatch(/letters, numbers/);
    expect(field(el, 'tag').value).toBe('two words!');
    await type(field(el, 'tag'), 'nope');
    await key(field(el, 'tag'), 'Enter');
    expect(tags(el)).toEqual(['radio', 'nope']);
    await act(el, 'post-save');
    expect(s.lines()).toEqual([`PUT ${POST}`]);
    expect(text(el, '[data-err="post"]')).toMatch(/^"nope" cannot be a tag/);
  });

  it('a too-long excerpt blocks the save', async () => {
    const { el, s } = await mount();
    await type(field(el, 'excerpt'), 'x'.repeat(201));
    expect(field(el, 'excerpt').error).toBe('Too long by 1.');
    await act(el, 'post-save');
    expect(s.lines()).toEqual([]);
  });
});

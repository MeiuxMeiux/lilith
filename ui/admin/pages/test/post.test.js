// Post fields (src/post.js): tag chips (add, paste, dedupe, remove, the tag_key rules), cover
// from a media pick (alt required), excerpt cap, schedule from day + time (future only), the
// changed-fields patch and the calls against a recording client (fixture product "Nocturne").
import { describe, expect, it } from 'vitest';
import {
  EXCERPT_MAX, TAGS_MAX, addTags, coverFromPick, diff, isPost, load, parts, post, postUrl,
  previewUrl, problems, removeTag, schedule, store, tagProblem,
} from '../src/post.js';

const fake = (answer) => {
  const calls = [];
  const rec = (method) => async (url, body) => (calls.push({ method, url, body }), answer);
  return { calls, get: rec('GET'), put: rec('PUT'), post: rec('POST') };
};
const BLANK = post({});

describe('tags', () => {
  it('adds typed and pasted tags, dropping # and repeats (case-insensitive)', () => {
    let r = addTags([], '#night');
    expect(r).toEqual({ tags: ['night'], error: '' });
    r = addTags(r.tags, 'Radio, NIGHT  late_show\n#crew-notes');
    expect(r).toEqual({ tags: ['night', 'Radio', 'late_show', 'crew-notes'], error: '' });
    expect(addTags(r.tags, 'radio').tags).toBe(r.tags);
  });

  it('keeps the list and names the bad tag on a refusal', () => {
    const r = addTags(['night'], 'ok bad.tag');
    expect(r.tags).toEqual(['night']);
    expect(r.error).toBe('"bad.tag": Tags use letters, numbers, - and _ only (no spaces).');
    expect(tagProblem('x'.repeat(49))).toMatch(/at most 48/);
    expect(tagProblem('ночь')).toBe('');
    expect(addTags(Array.from({ length: TAGS_MAX }, (_, i) => `t${i}`), 'one').error).toMatch(/at most 12 tags/);
  });

  it('removes one chip by index; out of range changes nothing', () => {
    const t = ['a', 'b', 'c'];
    expect(removeTag(t, 1)).toEqual(['a', 'c']);
    expect(removeTag(t, 5)).toBe(t);
  });
});

describe('cover and excerpt', () => {
  it('takes the first picked library item and needs alt text', () => {
    const c = coverFromPick({ items: [{ id: 'm7', src: '/p/media/m7/w1280', alt: '' }, { id: 'm8', src: '/x' }] });
    expect(c).toEqual({ media: 'm7', src: '/p/media/m7/w1280', alt: '' });
    expect(problems({ excerpt: '', cover: c })).toEqual(['The cover needs alt text (describe it for screen readers).']);
    expect(problems({ excerpt: '', cover: { ...c, alt: 'Moon over the mast' } })).toEqual([]);
    expect(coverFromPick({ items: [] })).toBeNull();
  });

  it('caps the excerpt at the site summary length; empty is allowed', () => {
    expect(problems({ excerpt: 'x'.repeat(EXCERPT_MAX), cover: null })).toEqual([]);
    expect(problems({ excerpt: 'x'.repeat(EXCERPT_MAX + 1), cover: null })[0]).toMatch(/at most 200 characters \(now 201\)/);
  });
});

describe('schedule', () => {
  const now = new Date(2026, 11, 7, 22, 30).getTime();
  it('combines a local day and time into at_ms, future only', () => {
    expect(schedule('2026-12-07', '22:31', now)).toEqual({ at_ms: new Date(2026, 11, 7, 22, 31).getTime() });
    expect(schedule('2026-12-07', '22:30', now).error).toMatch(/future/);
    expect(schedule('2026-02-30', '09:00', now).error).toMatch(/does not exist/);
    expect(schedule('', '09:00', now).error).toBe('Pick a day.');
    expect(schedule('2026-12-08', '', now).error).toBe('Pick a time.');
  });

  it('splits a stored at_ms back into picker values', () => {
    expect(parts(new Date(2027, 0, 3, 9, 5).getTime())).toEqual({ date: '2027-01-03', time: '09:05' });
    expect(parts(0)).toEqual({ date: '', time: '' });
  });
});

describe('patch and calls', () => {
  it('sends only what changed, cover by media id, no dimensions', () => {
    const was = post({ excerpt: 'Old', tags: ['night'] });
    const now = { excerpt: ' New words ', cover: { media: 'm7', src: '/p/media/m7/w1280', alt: ' Moon ' }, tags: ['night'] };
    expect(diff(was, now)).toEqual({ excerpt: 'New words', cover: { media: 'm7', alt: 'Moon' } });
    expect(diff(was, { ...was, cover: null })).toEqual({});
    expect(diff(post({ cover: { media: 'm7', src: '/s', alt: 'a' } }), BLANK)).toEqual({ cover: null });
    expect(diff(was, { ...was, tags: [] })).toEqual({ tags: [] });
  });

  it('loads and stores through the shell client on the post route', async () => {
    const api = fake({ excerpt: 'Late show notes', cover: { media: 'm7', src: '/p/media/m7/w1280', alt: 'Moon' }, tags: ['night', 3] });
    expect(await load(api, 9)).toEqual({ excerpt: 'Late show notes', cover: { media: 'm7', src: '/p/media/m7/w1280', alt: 'Moon' }, tags: ['night'] });
    await store(api, 9, { tags: ['night', 'crew'] });
    expect(api.calls).toEqual([
      { method: 'GET', url: '/admin/api/pages/9/post', body: undefined },
      { method: 'PUT', url: '/admin/api/pages/9/post', body: { tags: ['night', 'crew'] } },
    ]);
    expect(postUrl('a b')).toBe('/admin/api/pages/a%20b/post');
    expect(previewUrl(9)).toBe('/admin/api/pages/9/preview');
    expect(isPost({ kind: 'post' }) && !isPost({ kind: 'page' })).toBe(true);
    await expect(load(null, 9)).rejects.toThrow(/not ready/);
  });
});

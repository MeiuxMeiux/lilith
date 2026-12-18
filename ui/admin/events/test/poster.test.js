// Poster (DS-48): the saved event's server-rendered PNG, a size switch and a download.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { change, mount, q, wait } from './helpers.js';
import { posterUrl, rev } from '../src/api.js';

const edit = async (el, id) => (q(el, `[data-event="${id}"] li-button[data-act="edit"]`).click(), await wait());

describe('poster', () => {
  afterEach(() => vi.restoreAllMocks());

  it('previews the feed size, switches to story and downloads that PNG', async () => {
    const { el } = await mount();
    await edit(el, 'e1');
    const img = () => q(el, '[data-poster-img]');
    expect(img().getAttribute('src')).toMatch(/^\/p\/events\/admin\/events\/e1\/poster\/feed\.png\?v=\w+$/);
    expect([img().getAttribute('width'), img().getAttribute('height')]).toEqual(['1080', '1350']);
    await change(q(el, 'li-segmented[data-field="poster-size"]'), { value: 'story' });
    expect(img().getAttribute('src')).toContain('/poster/story.png?v=');
    const seen = [];
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function () {
      seen.push([this.getAttribute('href'), this.download]);
    });
    q(el, 'li-button[data-act="poster-download"]').click();
    expect(seen).toEqual([[img().getAttribute('src'), 'poster-story.png']]);
  });

  it('a saved edit changes the preview URL; ids are encoded', () => {
    const e = { id: 'a/b', title: 'Nocturne', starts_at: 1, tz: 'UTC' };
    expect(posterUrl(e, 'a4')).toMatch(/\/events\/a%2Fb\/poster\/a4\.png\?v=/);
    expect(rev(e)).not.toBe(rev({ ...e, title: 'Nocturne Encore' }));
    expect(rev(e)).toBe(rev({ ...e }));
  });
});

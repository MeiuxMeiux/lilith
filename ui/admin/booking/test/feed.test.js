import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, change, mount, q, text } from './helpers.js';
import { FEED } from './mock.js';

afterEach(() => document.body.replaceChildren());

const calendar = async (opts) => {
  const m = await mount(opts);
  await change(q(m.el, 'li-segmented[data-view]'), { value: 'calendar' });
  return m;
};
const posts = (s) => s.calls.filter((c) => c.method === 'POST' && c.url === FEED);

describe('li-booking calendar link', () => {
  it('asks first (a new link stops the old one); Cancel sends nothing', async () => {
    const { el, s } = await calendar();
    await act(el, 'feed');
    expect(text(el, '[data-feed-confirm]')).toContain('stops the old one');
    await act(el, 'feed-cancel');
    expect(q(el, '[data-feed-confirm]')).toBeNull();
    expect(posts(s)).toHaveLength(0);
  });

  it('confirm mints once, shows the link and copies it', async () => {
    const write = vi.fn(async () => {});
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: write }, configurable: true });
    const { el, s } = await calendar();
    await act(el, 'feed');
    await act(el, 'feed-go');
    expect(posts(s)).toHaveLength(1);
    expect(text(el, '[data-feed-url]')).toBe('https://nocturne.test/p/calendar/feed/tok1.ics');
    await act(el, 'feed-copy');
    expect(write).toHaveBeenCalledWith('https://nocturne.test/p/calendar/feed/tok1.ics');
    expect(text(el, '[data-feed-copied]')).toBe('Copied.');
    await act(el, 'feed-done');
    expect(q(el, '[data-feed-url]')).toBeNull();
  });

  it('403 and 404 come back as plain words', async () => {
    const no = await calendar({ feed: 403 });
    await act(no.el, 'feed');
    await act(no.el, 'feed-go');
    expect(text(no.el, '[data-feed-err]')).toContain('calendar.manage');
    document.body.replaceChildren();
    const off = await calendar({ feed: 404 });
    await act(off.el, 'feed');
    await act(off.el, 'feed-go');
    expect(text(off.el, '[data-feed-err]')).toBe('The calendar feed is not on for this site.');
  });
});

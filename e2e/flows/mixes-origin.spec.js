// DS-86: the mixes origin guard after DS-82, in a real browser. With SoundCloud enabled, a
// SoundCloud mix gets a play button whose press loads only the w.soundcloud.com player; a
// mix from any other origin is served as a plain "Listen" link (no play button, no frame,
// not in the page CSP) and nothing third-party loads for it. Every third-party request is
// answered by a local stub (no network). Nocturne only.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

const OTHER = 'https://player.example.net/nocturne/late-set';
const MIXES = [
  { title: 'Late Set', url: 'https://soundcloud.com/nocturne/late-set', genres: ['House'] },
  { title: 'Elsewhere', url: OTHER, genres: ['House'] },
];

test('mixes: SoundCloud loads on a press, another origin stays a plain link', async ({ browser }) => {
  const o = await owner(browser, 'mixorigin', { stepped: true });
  const { page, base, ctx } = o;
  const third = [];
  await ctx.route((u) => !u.href.startsWith(base), (r) => {
    third.push(r.request().url());
    r.fulfill({ status: 200, contentType: 'text/html', body: '<p>player</p>' });
  });
  try {
    await shellApi(page, 'put', '/admin/api/plugins/content', { enabled: true });
    await shellApi(page, 'put', '/admin/api/plugins/content/settings', { settings: { embed_providers: ['soundcloud'] } });
    const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug: 'mixes', title: 'Mixes' });
    const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
    await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, {
      base_rev: rev, blocks: [{ kind: 'mix_list', title: 'Mixes', mixes: MIXES }],
    });
    await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });

    const res = await page.goto(`${base}/mixes`);
    const csp = res.headers()['content-security-policy'];
    expect(csp).toContain('https://w.soundcloud.com');
    expect(csp, 'other origin not in the CSP').not.toContain('example.net');
    await expect(page.locator('.li-mixes[data-hydrated]')).toBeAttached();
    expect(third, 'nothing third-party before a press').toEqual([]);

    const cards = page.locator('.li-mix');
    await test.step('the other origin is a plain link, never a player', async () => {
      const other = cards.nth(1);
      await expect(other.locator('button.li-mix-play')).toHaveCount(0);
      await expect(other.locator('a.li-mix-link')).toHaveAttribute('href', OTHER);
      expect(await page.locator('[data-provider]:not([data-provider="soundcloud"])').count()).toBe(0);
    });

    await test.step('the SoundCloud press loads only the w.soundcloud.com player', async () => {
      await cards.nth(0).locator('button.li-mix-play').click();
      const frame = cards.nth(0).locator('iframe');
      await expect(frame).toBeAttached();
      expect(await frame.getAttribute('src')).toMatch(/^https:\/\/w\.soundcloud\.com\/player\/\?/);
      await expect(page.locator('iframe')).toHaveCount(1);
      await expect.poll(() => third.length).toBeGreaterThan(0);
      expect(third.every((u) => u.startsWith('https://w.soundcloud.com/player/?'))).toBe(true);
      expect(third.some((u) => u.includes('example.net')), 'other origin never requested').toBe(false);
    });
    expect(o.errors).toEqual([]);
  } finally {
    await o.close();
  }
});

// DS-25: mix cards in a real browser. Nothing third-party loads before a click; the chip
// row filters; Enter/Space on a card's play button loads its player and one player plays
// at a time; with the bar on the player sits in the mini bar, the widget script is the
// only extra script (CSP allows it on that page only), and the next page offers Resume
// without loading anything. Every third-party request is answered by a local stub (no
// network); overflow, native controls and scrollbars measured at 320..1920. Nocturne only.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

const SC = 'https://soundcloud.com/nocturne/';
const mix = (slug, title, genres) => ({ title, url: SC + slug, length: '58:12', genres });
const MIXES = [mix('late-set', 'Late Set', ['House', 'Disco']), mix('warm-up', 'Warm Up', ['Disco']),
  mix('dawn', 'Dawn Patrol With A Rather Long Title For Wrapping', ['Techno'])];
const STUB_JS = 'window.SC={Widget:Object.assign(()=>({bind(){},seekTo(){}}),{Events:{READY:"r",PLAY_PROGRESS:"p"}})};';

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Mixes' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

test('mixes: click-to-load cards, chip filter, one player, keyboard, mini bar', async ({ browser }) => {
  const o = await owner(browser, 'mixes', { stepped: true });
  const { page, base, ctx } = o;
  const third = [];
  await ctx.route((u) => !u.href.startsWith(base), (r) => {
    third.push(r.request().url());
    const js = r.request().url().endsWith('/player/api.js');
    r.fulfill({ status: 200, contentType: js ? 'text/javascript' : 'text/html', body: js ? STUB_JS : '<p>player</p>' });
  });
  try {
    await shellApi(page, 'put', '/admin/api/plugins/content', { enabled: true });
    await shellApi(page, 'put', '/admin/api/plugins/content/settings', { settings: { embed_providers: ['soundcloud'] } });
    await publish(page, 'mixes', [{ kind: 'mix_list', title: 'Mixes', mixes: MIXES }]);
    await publish(page, 'bar', [{ kind: 'mix_list', title: 'Mixes', bar: true, mixes: MIXES }]);

    const res = await page.goto(`${base}/mixes`);
    expect(res.headers()['content-security-policy']).toContain("script-src 'self';");
    const cards = page.locator('.li-mix');
    await expect(page.locator('.li-mixes[data-hydrated]')).toBeAttached();
    expect(third, 'nothing third-party before a click').toEqual([]);
    await expect(page.locator('iframe')).toHaveCount(0);

    await test.step('chips filter', async () => {
      const chips = page.locator('.li-mix-filter button');
      await expect(chips).toHaveText(['All', 'house', 'disco', 'techno']);
      await chips.filter({ hasText: 'techno' }).click();
      await expect(cards.filter({ visible: true })).toHaveCount(1);
      await expect(chips.filter({ hasText: 'techno' })).toHaveAttribute('aria-pressed', 'true');
      await chips.first().click();
      await expect(cards.filter({ visible: true })).toHaveCount(3);
    });

    await test.step('keyboard play, one player at a time', async () => {
      await cards.nth(0).locator('button.li-mix-play').focus();
      await page.keyboard.press('Enter');
      await expect(cards.nth(0).locator('iframe')).toBeAttached();
      await cards.nth(1).locator('button.li-mix-play').focus();
      await page.keyboard.press('Space');
      await expect(cards.nth(1).locator('iframe')).toBeAttached();
      await expect(page.locator('iframe')).toHaveCount(1);
      await expect(cards.nth(0).locator('button.li-mix-play')).toBeAttached();
      expect(third.every((u) => u.startsWith('https://w.soundcloud.com/player/?'))).toBe(true);
      expect(third.some((u) => u.endsWith('/api.js')), 'no widget script without the bar').toBe(false);
    });

    for (const w of [320, 390, 768, 1440, 1920]) {
      await page.setViewportSize({ width: w, height: 900 });
      const m = await page.evaluate(measure, { panel: null });
      expect(Math.max(m.page.html, m.page.body), `overflow at ${w}: ${JSON.stringify(m.page.culprits)}`).toBeLessThanOrEqual(0);
      expect(m.native, `native controls at ${w}`).toEqual([]);
      expect(m.colors, `default scrollbars at ${w}`).toEqual([]);
    }

    await test.step('mini bar: widget script on that page only, Resume on the next', async () => {
      third.length = 0;
      const bar = await page.goto(`${base}/bar`);
      expect(bar.headers()['content-security-policy']).toContain("script-src 'self' https://w.soundcloud.com;");
      await expect(page.locator('.li-mixes[data-hydrated]')).toBeAttached();
      expect(third).toEqual([]);
      await page.locator('button.li-mix-play').first().click();
      await expect(page.locator('.li-mixbar iframe')).toBeAttached();
      await expect(page.locator('.li-mix iframe')).toHaveCount(0);
      await expect.poll(() => third.some((u) => u === 'https://w.soundcloud.com/player/api.js')).toBe(true);
      third.length = 0;
      await page.goto(`${base}/bar`);
      await expect(page.locator('.li-mixbar button', { hasText: 'Resume: Late Set' })).toBeVisible();
      expect(third, 'resume waits for a press').toEqual([]);
      await page.locator('.li-mixbar button', { hasText: 'Resume' }).click();
      await expect(page.locator('.li-mixbar iframe')).toBeAttached();
    });
    expect(o.errors).toEqual([]);
  } finally {
    await o.close();
  }
});

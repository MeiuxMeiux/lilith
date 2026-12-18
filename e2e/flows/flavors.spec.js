// DS-24: the flavor gallery in a real browser. Thumbnails are lazy, inert same-origin
// frames of /?skin=<id> (the only frames allowed, by this origin only). Trying a flavor
// re-skins the whole site at once and the choice persists across pages; the dock is a
// keyboard toolbar (arrows move focus, Enter presses); light/dark toggles; a rating and a
// comment land as admin to-dos; compare shows two flavors at phone width. No generate
// button anywhere; overflow, native controls and scrollbars measured at 320..1920.
import { test, expect } from '@playwright/test';
import { owner, expectShell } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

const FLAVORS = [
  { id: 'nocturne', name: 'Nocturne', idea: 'Deep night, one warm accent' },
  { id: 'paper', name: 'Paper', idea: 'Ink on cream', note: 'Lighter, calmer' },
  { id: 'velvet', name: 'Velvet', idea: 'Soft and rich' },
];

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Flavors' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

test('flavors: try re-skins and persists, keyboard dock, rating to-do, compare', async ({ browser }) => {
  const o = await owner(browser, 'flavors', { stepped: true });
  const { page, base, ctx } = o;
  const third = [];
  await ctx.route((u) => !u.href.startsWith(base), (r) => { third.push(r.request().url()); r.abort(); });
  try {
    await shellApi(page, 'put', '/admin/api/plugins/content', { enabled: true });
    await publish(page, 'flavors', [{ kind: 'flavor_gallery', title: 'Flavors', picks: ['paper'], flavors: FLAVORS }]);
    await publish(page, 'about', [{ kind: 'heading', level: 2, text: 'About Nocturne' }]);
    const admin = await shellApi(page, 'get', '/admin/api/skin/feedback');

    await page.goto(`${base}/flavors`);
    const root = page.locator('.li-flavors');
    await expect(root).toHaveAttribute('data-hydrated', '');
    const thumbs = page.locator('.li-flavor-thumb iframe');
    await expect(thumbs).toHaveCount(3);
    await expect(thumbs.first()).toHaveAttribute('loading', 'lazy');
    await expect(thumbs.first()).toHaveAttribute('src', '/?skin=paper');
    await expect(page.locator('.li-flavor-picks button')).toHaveText(['Paper']);
    await expect(page.getByRole('button', { name: /generate/i })).toHaveCount(0);

    await test.step('try a flavor: whole site re-skins and persists', async () => {
      await page.locator('.li-flavor-picks button', { hasText: 'Paper' }).click();
      await expect(page.locator('html')).toHaveAttribute('data-skin', 'paper');
      await expect(page.locator('.li-flavor-status')).toHaveText('Wearing Paper');
      await page.goto(`${base}/about`);
      await expect(page.locator('html')).toHaveAttribute('data-skin', 'paper');
      await page.goto(`${base}/flavors`);
      await expect(root).toHaveAttribute('data-hydrated', '');
      await expect(page.locator('.li-flavor-now')).toHaveText('Paper');
    });

    await test.step('dock is keyboard-operable', async () => {
      const dock = page.getByRole('toolbar', { name: 'Flavor dock' });
      await dock.getByRole('button', { name: 'Previous' }).focus();
      await page.keyboard.press('ArrowRight'); // -> Next
      await expect(dock.getByRole('button', { name: 'Next' })).toBeFocused();
      await page.keyboard.press('Enter');
      await expect(page.locator('html')).toHaveAttribute('data-skin', 'nocturne');
      const mode = dock.locator('.li-flavor-btn[aria-pressed]').first();
      const was = await mode.getAttribute('aria-pressed');
      await mode.focus();
      await page.keyboard.press('Enter');
      await expect(mode).not.toHaveAttribute('aria-pressed', was);
      await expect(page.locator('html')).toHaveAttribute('data-theme', was === 'true' ? 'light' : 'dark');
    });

    await test.step('rating and comment land as admin to-dos', async () => {
      const dock = page.getByRole('toolbar', { name: 'Flavor dock' });
      await dock.getByRole('button', { name: 'Rate 4 of 5' }).click();
      await expect(page.locator('.li-flavor-status')).toHaveText('Saved');
      await dock.getByRole('textbox', { name: 'Comment on this flavor' }).fill('Nocturne needs more gold');
      await dock.getByRole('button', { name: 'Send comment' }).click();
      await expect(page.locator('.li-flavor-status')).toHaveText('Saved');
      await page.goto(`${base}/admin/`);
      await expectShell(page);
      const { todos } = await shellApi(page, 'get', '/admin/api/skin/feedback');
      const t = todos.find((x) => x.skin === 'nocturne');
      expect(todos.length).toBeGreaterThan(admin.todos.length);
      expect([t.rating, t.comment, t.done]).toEqual([4, 'Nocturne needs more gold', false]);
      await page.goto(`${base}/flavors`);
      await expect(root).toHaveAttribute('data-hydrated', '');
    });

    await test.step('compare two at phone width', async () => {
      await page.setViewportSize({ width: 390, height: 844 });
      await page.getByRole('button', { name: 'Compare' }).click();
      const cmp = page.getByRole('dialog', { name: 'Compare two flavors' });
      await expect(cmp.locator('iframe')).toHaveCount(2);
      const [a, b] = await cmp.locator('iframe').evaluateAll((fs) => fs.map((f) => f.getAttribute('src')));
      expect(a).not.toEqual(b);
      await page.keyboard.press('Escape');
      await expect(cmp).toHaveCount(0);
    });

    for (const w of [320, 390, 768, 1440, 1920]) {
      await page.setViewportSize({ width: w, height: 900 });
      const m = await page.evaluate(measure, { panel: null });
      expect(Math.max(m.page.html, m.page.body), `overflow at ${w}: ${JSON.stringify(m.page.culprits)}`).toBeLessThanOrEqual(0);
      expect(m.native, `native controls at ${w}`).toEqual([]);
      expect(m.colors, `default scrollbars at ${w}`).toEqual([]);
    }
    expect(third, 'nothing outbound').toEqual([]);
    expect(o.errors).toEqual([]);
  } finally {
    await o.close();
  }
});

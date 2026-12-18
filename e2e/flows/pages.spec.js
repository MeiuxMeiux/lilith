// BETA-E2E-02: create the root page (slug `home`), give it a heading block, save, publish,
// and see it on the public `/`. Pages is listed only while the Content plugin is on. Before publishing, `/` does not show it.
import { test, expect } from '@playwright/test';
import { owner, panel } from '../rig/owner.js';

const HEADING = 'Nocturne opens at dusk';

test('pages: publish the home page and see it on /', async ({ browser }) => {
  const o = await owner(browser, 'pages', { stepped: true }); // enabling a plugin needs step-up
  const { page, base } = o;
  const pages = page.locator('li-admin-pages');
  const site = async () => {
    const r = await page.request.get(`${base}/`);
    return { status: r.status(), body: await r.text() };
  };
  try {
    await test.step('turn the Content plugin on (Pages needs it)', async () => {
      const plugins = await panel(page, base, 'plugins');
      const card = plugins.locator('li-plugin-card').filter({ has: page.getByRole('switch', { name: 'Enable Content' }) });
      await card.getByRole('switch', { name: 'Enable Content' }).click();
      await expect(card.getByText('Content is on.')).toBeVisible();
    });

    await test.step('create a draft home page', async () => {
      await panel(page, base, 'pages');
      const create = pages.locator('[data-meta="create"]');
      await create.getByLabel('Title').fill('Home');
      await create.getByLabel('Slug').fill('home');
      await create.getByRole('button', { name: 'Create draft page' }).click();
      await expect(pages.locator('[data-result]')).toHaveText('Created draft page /home.');
    });

    await test.step('add a heading block and save', async () => {
      const ed = pages.locator('[data-editor]');
      await ed.getByRole('combobox', { name: 'Block kind' }).click();
      await ed.getByRole('option', { name: 'Heading', exact: true }).click();
      await ed.getByRole('button', { name: 'Add block' }).click();
      await ed.locator('[data-block="0"]').getByLabel('Heading text').fill(HEADING);
      await ed.getByRole('button', { name: 'Save', exact: true }).click();
      await expect(ed.getByText(/Saved revision \d+\./)).toBeVisible();
      expect((await site()).body, 'a draft is not public').not.toContain(HEADING);
    });

    await test.step('publish, then / shows it', async () => {
      await pages.locator('[data-status]').getByRole('button', { name: 'Publish', exact: true }).click();
      await expect(pages.locator('[data-result]')).toHaveText('Status: published.');
      await expect(pages.locator('[data-status] [data-chip="published"]')).toBeVisible();
      const s = await site();
      expect(s.status).toBe(200);
      expect(s.body).toContain(HEADING);
      const pub = await o.ctx.newPage();
      await pub.goto(`${base}/`);
      await expect(pub.getByRole('heading', { name: HEADING })).toBeVisible();
      await pub.close();
    });
    expect(o.errors, 'no uncaught page errors').toEqual([]);
  } finally {
    await o.close();
  }
});

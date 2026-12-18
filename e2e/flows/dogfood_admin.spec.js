// DOGFOOD-14: the generated Nocturne product's admin, as its owner meets it. Runs only from
// `just dogfood --admin` (DOGFOOD_BASE + DOGFOOD_SETUP from a --dev loopback boot); skipped in
// `just e2e`. Setup link -> owner passkey on a CDP virtual authenticator (lives only in this
// browser context) -> /admin not blank -> About in the block editor: edit the seeded "Our story"
// body in place (DOGFOOD-16) and add a heading -> save, publish -> GET /about shows both -> sign
// out, sign in. The shell then runs `lilith audit verify`.
import { test, expect } from '@playwright/test';
import { authenticator, panel } from '../rig/owner.js';

const base = process.env.DOGFOOD_BASE;
const link = process.env.DOGFOOD_SETUP;
const EDIT = 'Nocturne stays up late';
const BODY = 'A small team that still likes quiet software.';
// The seeded body: a rich_text span as the seed stores it (raw text blocks never reach the store).
const SEEDED_BODY = 'li-input[data-field="span-text"] input';

// The shell is up (header visible). Its product label is soft: a wrong name is a gap, not a stop.
async function shell(page) {
  const top = page.locator('li-admin-shell header.top');
  await expect(top).toBeVisible();
  await expect.soft(top.locator('.product'), 'GAP header product name').toHaveText('Nocturne');
}

test.skip(!base || !link, 'dogfood only: run `just dogfood --admin`');

test('dogfood admin: setup, edit About, publish, see it live, sign in again', async ({ browser }) => {
  const ctx = await browser.newContext();
  const page = await ctx.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(String(e)));
  const auth = await authenticator(page);
  const pages = page.locator('li-admin-pages');
  const about = async () => (await page.request.get(`${base}/about`)).text();

  await test.step('setup link: register the owner passkey', async () => {
    await page.goto(link);
    await page.getByLabel('Your name').fill('Nocturne Owner');
    await page.getByRole('button', { name: 'Create passkey' }).click();
    await expect(page.getByRole('heading', { name: 'Save your recovery codes' })).toBeVisible();
    await page.getByRole('checkbox', { name: 'I saved these codes somewhere safe' }).click();
    await page.getByRole('button', { name: 'I saved them' }).click();
    await page.getByRole('button', { name: 'Later' }).click();
    expect(await auth.count(), 'one passkey on the authenticator').toBe(1);
  });

  await test.step('/admin is the shell, not blank', async () => {
    await expect(page).toHaveURL(new RegExp(`${base}/admin`));
    await shell(page);
  });

  await test.step('open About in the block editor', async () => {
    await panel(page, base, 'pages');
    await pages.locator('[data-act="open"]', { hasText: 'About' }).click();
    await expect(pages.locator('[data-editor] [data-blocks]')).toBeVisible();
  });

  await test.step('edit the seeded "Our story" body in place', async () => {
    const body = pages.locator('[data-editor] [data-block]').locator(SEEDED_BODY).first();
    await expect(body).toHaveValue('A small team that likes quiet software.');
    await body.fill(BODY);
    await expect(pages.locator('[data-editor] [data-kept]')).toHaveCount(0);
  });

  await test.step('add a heading, save, publish', async () => {
    const ed = pages.locator('[data-editor]');
    await ed.getByRole('combobox', { name: 'Block kind' }).click();
    await ed.getByRole('option', { name: 'Heading', exact: true }).click();
    await ed.getByRole('button', { name: 'Add block' }).click();
    await ed.locator('[data-block]').last().getByLabel('Heading text').fill(EDIT);
    await ed.getByRole('button', { name: 'Save', exact: true }).click();
    await expect(ed.getByText(/Saved revision \d+\./)).toBeVisible();
    const pub = pages.locator('[data-status]').getByRole('button', { name: 'Publish' });
    if (await pub.isVisible()) {
      await pub.click();
      await expect(pages.locator('[data-result]')).toHaveText('Status: published.');
    }
    await expect(pages.locator('[data-status] [data-chip="published"]')).toBeVisible();
  });

  await test.step('GET /about shows both edits live, heading kept', async () => {
    const html = await about();
    expect(html).toContain(EDIT);
    expect(html).toContain(BODY);
    expect(html).toContain('Our story');
  });

  await test.step('sign out, sign in again with the passkey', async () => {
    const top = page.locator('li-admin-shell header.top');
    await top.getByRole('button', { name: 'Sign out' }).click();
    await page.getByRole('button', { name: 'Sign in with a passkey' }).click();
    await shell(page);
  });

  expect(errors, 'no uncaught page errors').toEqual([]);
  await ctx.close();
});

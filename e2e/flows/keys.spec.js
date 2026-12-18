// BETA-E2E-02: the vault is write-only in the browser. A fake test value typed into a key
// card (never a real key) comes back as fingerprint + last four only: not in the field, the
// DOM (shadow roots included), any API response, nor after a reload.
import { test, expect } from '@playwright/test';
import { owner, panel, stepUp } from '../rig/owner.js';

const FAKE = 'nocturne-fake-test-value-K9Q4';

/** Every text and attribute value in the document, walking open shadow roots. */
const domText = (page) =>
  page.evaluate(() => {
    const out = [];
    const walk = (root) => {
      for (const el of root.querySelectorAll('*')) {
        out.push(el.textContent ?? '', ...[...el.attributes].map((a) => a.value));
        if ('value' in el && typeof el.value === 'string') out.push(el.value);
        if (el.shadowRoot) walk(el.shadowRoot);
      }
    };
    walk(document);
    return out.join('\n');
  });

test('keys: vault shows fingerprint and last four only', async ({ browser }) => {
  const o = await owner(browser, 'keys');
  const { page, base } = o;
  const bodies = [];
  page.on('response', async (r) => {
    if (!r.url().includes('/admin/api/')) return;
    try {
      bodies.push(await r.text());
    } catch {}
  });
  try {
    await panel(page, base, 'keys');
    const card = page.locator('li-secret-card').first();
    const name = (await card.getByRole('heading', { level: 3 }).textContent()).trim();
    expect(name).toMatch(/^[a-z][a-z0-9_.-]+$/);

    await test.step('type a fake value and save (through step-up)', async () => {
      await card.getByLabel('Paste the key').fill(FAKE);
      await card.getByRole('button', { name: 'Save key' }).click();
      await stepUp(page).getByRole('button', { name: 'Confirm with passkey' }).click();
      await expect(card.locator('[data-summary]')).toContainText('ends in K9Q4');
      await expect(card.locator('[data-summary]')).toContainText(/Fingerprint \S+/);
    });

    await test.step('the value is nowhere in the page or the API answers', async () => {
      expect(await domText(page), 'value absent from the DOM').not.toContain(FAKE);
      expect(bodies.join('\n'), 'value absent from every admin API response').not.toContain(FAKE);
      expect(bodies.join('\n')).not.toContain('fake-test-value');
    });

    await test.step('after a reload: still last four only', async () => {
      await page.reload();
      const again = page.locator('li-secret-card').filter({ has: page.getByRole('heading', { name, exact: true }) });
      await expect(again.locator('[data-summary]')).toContainText('ends in K9Q4');
      await expect(again.getByLabel('Paste the key'), 'no field holds the value').toHaveCount(0);
      const list = await page.evaluate(async () => (await fetch('/admin/api/vault/secrets')).text());
      expect(list).toContain(name);
      expect(list).not.toContain(FAKE);
      expect(await domText(page)).not.toContain(FAKE);
    });
    expect(o.errors, 'no uncaught page errors').toEqual([]);
  } finally {
    await o.close();
  }
});

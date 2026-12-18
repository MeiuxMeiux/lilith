// BETA-E2E-02: a vault key write on a session that is not stepped up opens the passkey
// step-up prompt. Cancel = nothing written; Confirm = the write goes through on the retry;
// a second write inside the 5-minute window does not prompt again. The value is a fake
// test string typed in the GUI, never a real key.
import { test, expect } from '@playwright/test';
import { owner, panel, stepUp } from '../rig/owner.js';

const FAKE = 'nocturne-fake-test-value-0001';
const FAKE2 = 'nocturne-fake-test-value-0002';

test('step-up: key write prompts once, cancel writes nothing', async ({ browser }) => {
  const o = await owner(browser, 'stepup');
  const { page, base } = o;
  const vaultWrites = [];
  page.on('response', (r) => {
    if (r.request().method() === 'PUT' && r.url().includes('/admin/api/vault/secrets/')) vaultWrites.push(r.status());
  });
  try {
    await panel(page, base, 'keys');
    const card = page.locator('li-secret-card').first();
    await expect(card).toBeVisible();
    const modal = stepUp(page).getByText('Confirm it\'s you');

    await test.step('cancel the prompt: the key is not saved', async () => {
      await card.getByLabel('Paste the key').fill(FAKE);
      await card.getByRole('button', { name: 'Save key' }).click();
      await expect(modal).toBeVisible();
      await stepUp(page).getByRole('button', { name: 'Cancel' }).click();
      await expect(modal).toBeHidden();
      await expect(card.locator('[data-summary]')).toHaveText('Not set yet.');
      expect(vaultWrites.filter((s) => s < 300), 'no successful write').toEqual([]);
    });

    await test.step('confirm with the passkey: the retry saves it', async () => {
      await card.getByLabel('Paste the key').fill(FAKE);
      await card.getByRole('button', { name: 'Save key' }).click();
      await expect(modal).toBeVisible();
      await stepUp(page).getByRole('button', { name: 'Confirm with passkey' }).click();
      await expect(modal).toBeHidden();
      await expect(card.locator('[data-summary]')).toContainText('ends in 0001');
    });

    await test.step('inside 5 minutes a second write does not prompt', async () => {
      await card.getByRole('button', { name: 'Replace' }).click();
      await card.getByLabel('New key').fill(FAKE2);
      await card.getByRole('button', { name: 'Save key' }).click();
      await expect(card.locator('[data-summary]')).toContainText('ends in 0002');
      await expect(modal).toBeHidden();
    });
    expect(vaultWrites.filter((s) => s < 300), 'two successful writes').toHaveLength(2);
    expect(o.errors, 'no uncaught page errors').toEqual([]);
  } finally {
    await o.close();
  }
});

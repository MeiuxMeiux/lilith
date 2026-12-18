// OH-39: co-owner end to end. Owner A invites B as owner (step-up), B redeems the link at
// /admin/invite on a second virtual authenticator and lands signed in; both are listed as
// owners; A starts the 24 hour removal notice, B sees it and cancels. 390 and 1440 wide.
// Two browser contexts = two people, each with its own authenticator. Fixture "Nocturne".
import { test, expect } from '@playwright/test';
import { authenticator, expectShell, owner, panel, stepUp } from '../rig/owner.js';

const owners = (p) => p.locator('li-account-owners ul[aria-label="Owners"] li.row');

/** Click, confirm with the passkey if the step-up prompt opens, then wait for `done`. */
async function act(page, click, done) {
  await click();
  const confirm = stepUp(page).getByRole('button', { name: 'Confirm with passkey' });
  await expect(confirm.or(done).first()).toBeVisible();
  if (await confirm.isVisible()) await confirm.click();
  await expect(done).toBeVisible();
}

for (const [width, height, tag] of [[390, 844, 'narrow'], [1440, 900, 'wide']]) {
  test(`co-owner: invite, redeem, listed, removal cancelled (${width})`, async ({ browser }) => {
    const o = await owner(browser, `coowner${tag}`);
    const { page, base } = o;
    await page.setViewportSize({ width, height });
    let link = '';
    const ctx2 = await browser.newContext({ viewport: { width, height } });
    try {
      await test.step('A mints an owner invite behind the step-up', async () => {
        const acct = await panel(page, base, 'account');
        await acct.getByRole('combobox', { name: 'Invite as' }).click();
        await page.getByRole('option', { name: 'owner', exact: true }).click();
        await expect(acct.locator('[data-warn]')).toContainText('A co-owner can do everything you can');
        const shown = acct.locator('code[data-secret]');
        await act(page, () => acct.getByRole('button', { name: 'Create invite link' }).click(), shown);
        link = (await shown.textContent()).trim();
        expect(link).toMatch(new RegExp(`^${base}/admin/invite#[0-9a-f]{64}$`));
        await acct.getByRole('button', { name: 'Done' }).click();
      });

      const p2 = await ctx2.newPage();
      const errors = [];
      p2.on('pageerror', (e) => errors.push(String(e)));
      await test.step('B redeems with a passkey and is signed in', async () => {
        const a2 = await authenticator(p2);
        await p2.goto(link);
        await expect(p2.getByRole('heading', { name: 'Accept your invite' })).toBeVisible();
        await expect(p2, 'token wiped from the address bar').toHaveURL(`${base}/admin/invite`);
        await p2.getByLabel('Your name').fill('Nocturne Co');
        await p2.getByRole('button', { name: 'Create passkey' }).click();
        await expectShell(p2);
        await expect(p2).toHaveURL(new RegExp(`^${base}/admin/`));
        expect(await a2.count(), 'B holds its own credential').toBe(1);
      });

      await test.step('both are owners', async () => {
        await panel(p2, base, 'account');
        await expect(owners(p2)).toHaveCount(2);
        await panel(page, base, 'account');
        await expect(owners(page)).toHaveCount(2);
      });

      await test.step('A starts the removal notice', async () => {
        await page.getByRole('button', { name: 'Remove Nocturne Co as owner' }).click();
        const notice = owners(page).getByRole('alert').filter({ hasText: 'Nocturne Co stops being an owner' });
        await act(page, () => page.getByRole('button', { name: 'Start the 24 hour notice' }).click(), notice);
      });

      await test.step('B sees the notice and cancels it', async () => {
        await p2.reload();
        const notice = owners(p2).getByRole('alert').filter({ hasText: 'started removing you as owner' });
        await expect(notice).toBeVisible();
        const gone = p2.locator('li-account-owners').getByRole('button', { name: 'Remove Nocturne Owner as owner' });
        await act(p2, () => owners(p2).getByRole('button', { name: 'Cancel removal' }).click(), gone);
        await expect(notice).toHaveCount(0);
        await page.reload();
        await expect(owners(page).getByRole('alert')).toHaveCount(0);
        expect(errors).toEqual([]);
      });
    } finally {
      await ctx2.close();
      await o.close();
    }
  });
}

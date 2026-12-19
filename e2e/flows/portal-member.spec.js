// REL2-E: the client portal walked by a member, not the owner (Nocturne only). The owner
// switches on content + roadmap, copies the member preset into a custom role "patron" and
// invites one person as patron. That person redeems the link on their own authenticator and
// opens /account: the portal lists exactly what their role holds ("Ideas and votes", gated by
// roadmap.vote) and the staff APIs answer 403. The owner revokes roadmap.vote from patron:
// the member's next /account is empty (read live, no new sign-in); granted again, it is back.
import { test, expect } from '@playwright/test';
import { authenticator, expectShell, owner } from '../rig/owner.js';

const api = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

/** The portal-home island on /account once it has drawn, and the labels it lists. */
async function portal(page, base, state) {
  await page.goto(`${base}/account`);
  const home = page.locator('[data-island="portal-home"]');
  await expect(home).toHaveAttribute('data-state', state);
  return home.locator('a.li-portal-card').allTextContents();
}

test('portal home: a member sees their entries only, revoked live', async ({ browser }) => {
  test.setTimeout(120_000);
  const o = await owner(browser, 'portalmember', { stepped: true });
  const { page, base, errors } = o;
  const ctx2 = await browser.newContext({ viewport: { width: 390, height: 844 } });
  try {
    for (const id of ['content', 'roadmap']) await api(page, 'put', `/admin/api/plugins/${id}`, { enabled: true });
    await api(page, 'post', '/admin/api/roles', { from: 'member', name: 'patron' });
    const { token } = await api(page, 'post', '/admin/api/invites', { role: 'patron', ttl_ms: 3_600_000 });

    const p2 = await ctx2.newPage();
    const errs2 = [];
    p2.on('pageerror', (e) => errs2.push(String(e)));
    await test.step('the member redeems the invite with their own passkey', async () => {
      const a2 = await authenticator(p2);
      await p2.goto(`${base}/admin/invite#${token}`);
      await expect(p2.getByRole('heading', { name: 'Accept your invite' })).toBeVisible();
      await p2.getByLabel('Your name').fill('Nocturne Patron');
      await p2.getByRole('button', { name: 'Create passkey' }).click();
      await expectShell(p2);
      expect(await a2.count(), 'the member holds their own credential').toBe(1);
    });

    await test.step('their /account lists what their role holds, staff APIs refuse them', async () => {
      const labels = await portal(p2, base, 'listed');
      expect(labels.map((l) => l.trim().split('\n')[0])).toEqual([expect.stringContaining('Ideas and votes')]);
      await expect(p2.locator('a.li-portal-card', { hasText: 'Ideas and votes' })).toHaveAttribute('href', '/p/roadmap');
      for (const url of ['/admin/api/roles', '/admin/api/users', '/admin/api/plugins']) {
        expect((await p2.request.get(`${base}${url}`)).status(), `${url} for a member`).toBe(403);
      }
    });

    await test.step('revoked live: the next /account is empty; granted again, it is back', async () => {
      await api(page, 'del', '/admin/api/roles/patron/perms/roadmap.vote');
      expect(await portal(p2, base, 'empty')).toEqual([]);
      const r = await p2.request.get(`${base}/admin/api/account/portal`);
      expect(r.status()).toBe(200);
      expect(JSON.stringify(await r.json())).not.toContain('roadmap');
      await api(page, 'put', '/admin/api/roles/patron/perms/roadmap.vote');
      expect(await portal(p2, base, 'listed')).toHaveLength(1);
    });
    expect(errs2).toEqual([]);
    expect(errors).toEqual([]);
  } finally {
    await ctx2.close();
    await o.close();
  }
});

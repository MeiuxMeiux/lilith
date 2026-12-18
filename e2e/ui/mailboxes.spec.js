// DS-19: the Mailboxes admin UI on a phone, on fixtures. The mail plugin's boxes routes
// (/p/mail/admin/boxes/*, contract in ui/admin/mail/src/boxes.js) are served by a stateful
// page.route fixture here, so nothing is sent anywhere; the rest is the real lilithd.
// Create an address, switch its mode, add a forward (Unverified), read a thread (HTML in a
// sandboxed frame, remote images off), reply from the address and see it held (test mode).
// li-* controls only, no stray overflow. Skips when lilithd has no mail plugin. The nav
// entry for the panel is added here too until the mail plugin declares one.
import { test, expect } from '@playwright/test';
import { readFileSync } from 'node:fs';
import { owner, panel } from '../rig/owner.js';

const fx = JSON.parse(readFileSync(new URL('../../ui/admin/mail/test/fixtures/boxes.json', import.meta.url), 'utf8'));
const HELD = { status: 'held', reason: 'not on the test allowlist' };

/** Fixture boxes server: 40 threads, writes kept in memory, every send held. */
function boxes() {
  const st = structuredClone(fx.addresses);
  const all = Array.from({ length: 40 }, (_, i) => ({ id: 101 + i, address_id: 1, subject: i ? `Thread ${i}` : fx.thread.subject, counterpart: `g${i}***@v***`, state: 'open', unread: i < 2 ? 1 : 0, count: 1, last_ms: 1764900000000 - i * 60000 }));
  const sent = [];
  const handle = (method, p, q, body) => {
    if (p === '/addresses' && method === 'GET') return st;
    if (p === '/addresses') return st.items.push({ id: st.items.length + 1, ...body, signature: '', catch_all: false, unread: 0, forwards: [] }), { id: st.items.length };
    const a = /^\/addresses\/(\d+)(\/forwards)?$/.exec(p);
    if (a) {
      const row = st.items.find((x) => x.id === Number(a[1]));
      if (!a[2]) return Object.assign(row, body), { id: row.id };
      row.forwards.push({ id: 60, target: body.target, verified: false });
      return { id: 60, verified: false };
    }
    if (p === '/threads') {
      const before = Number(q.get('before') ?? 0);
      const pool = all.filter((t) => !before || t.id > before);
      return { items: pool.slice(0, 25), next_before: pool.length > 25 ? pool[24].id : null };
    }
    const t = /^\/threads\/(\d+)(\/reply)?$/.exec(p);
    if (t && !t[2]) return { ...fx.thread, id: Number(t[1]), messages: [...fx.thread.messages, ...sent] };
    if (t || p === '/compose') {
      sent.push({ id: 950 + sent.length, direction: 'out', from: 'booking@nocturne.test', to: 'p***@v***', subject: 'Re', text: body.text, html: '', at_ms: 1764907200000, ...HELD, attachments: [] });
      return { id: 949 + sent.length, ...HELD };
    }
    return null;
  };
  return async (route) => {
    const r = route.request();
    const u = new URL(r.url());
    const out = handle(r.method(), u.pathname.replace('/p/mail/admin/boxes', ''), u.searchParams, r.postDataJSON?.() ?? null);
    await route.fulfill({ status: out ? 200 : 404, contentType: 'application/json', body: JSON.stringify(out ?? { error: 'not_found' }) });
  };
}

test('mailboxes: addresses, threads, reply held in test mode, on a phone', async ({ browser }) => {
  const o = await owner(browser, 'mailboxes', { stepped: true });
  const { page, base } = o;
  try {
    const plugins = await panel(page, base, 'plugins');
    const sw = plugins.getByRole('switch', { name: 'Enable Mail' });
    test.skip((await sw.count()) === 0, 'lilithd in this run has no mail plugin');
    if ((await sw.getAttribute('aria-checked')) !== 'true') {
      await sw.click();
      await plugins.getByRole('button', { name: 'Enable at $0.00 budget' }).click(); // paid plugin: $0 cap
    }
    await expect(plugins.getByText('Mail is on.')).toBeVisible();

    await page.route(`${base}/p/mail/admin/boxes/**`, boxes());
    // The mail plugin declares no [[nav]] panel yet: add li-admin-mail beside a real entry.
    await page.route(`${base}/admin/api/nav`, async (route) => {
      const res = await route.fetch();
      const doc = await res.json();
      const like = doc.panels.find((p) => p.enabled !== false) ?? {};
      if (!doc.panels.some((p) => p.id === 'mail')) doc.panels.push({ ...like, id: 'mail', label: 'Mail', tag: 'li-admin-mail', enabled: true, perm: undefined, badge: undefined });
      await route.fulfill({ response: res, json: doc });
    });
    await page.setViewportSize({ width: 390, height: 844 });
    const mail = await panel(page, base, 'mail');
    const bx = mail.locator('li-mail-boxes');
    await expect(bx.locator('[data-testmode]')).toContainText('held, not sent');

    await test.step('addresses: create, switch mode, add a forward (Unverified)', async () => {
      await bx.getByRole('radio', { name: 'Addresses' }).click();
      const ad = bx.locator('li-mail-addresses');
      await ad.getByLabel('Address (before @nocturne.test)').fill('press');
      await ad.getByRole('button', { name: 'Create address' }).click();
      await expect(ad.locator('[data-addr-status]')).toHaveText('Created press@nocturne.test.');
      const card = ad.locator('[data-address="3"]');
      await expect(card).toBeVisible();
      await card.getByRole('radio', { name: 'Both' }).click();
      await expect(ad.locator('[data-addr-status]')).toHaveText('press@nocturne.test is now both.');
      await card.getByLabel('Forward to').fill('friend@nocturne.test');
      await card.getByRole('button', { name: 'Add forward' }).click();
      await expect(card.locator('[data-forward="friend@nocturne.test"]')).toContainText('Unverified');
    });

    await test.step('threads: windowed list, sandboxed HTML, remote images off', async () => {
      await bx.getByRole('radio', { name: 'Threads' }).click();
      const rows = bx.locator('[data-thread]');
      await expect(rows.first()).toBeVisible();
      expect(await rows.count(), 'only rows near the viewport are drawn').toBeLessThan(25);
      await rows.first().click();
      const th = bx.locator('li-mail-thread');
      const frame = th.locator('iframe[data-frame]');
      await expect(frame).toHaveAttribute('sandbox', '');
      expect(await frame.getAttribute('srcdoc')).toContain("img-src data:;");
      await expect(page.frameLocator('li-mail-thread iframe[data-frame]').locator('b')).toHaveText('free');
      await expect(th.getByRole('button', { name: 'Show remote images' })).toBeVisible();
      await expect(th.locator('[data-message="901"] [data-state]')).toHaveText('Held');
    });

    await test.step('reply from the address: held, with the badge', async () => {
      const th = bx.locator('li-mail-thread');
      await expect(th.locator('[data-reply] label')).toContainText('booking@nocturne.test');
      await th.locator('textarea[data-field="reply"]').fill('Holding the 14th for you.');
      await th.getByRole('button', { name: 'Send reply' }).click();
      await expect(th.locator('[data-reply-status]')).toContainText('Held, not sent');
      const mine = th.locator('[data-message="950"]');
      await expect(mine).toContainText('Holding the 14th for you.');
      await expect(mine.locator('[data-state]')).toHaveText('Held');
    });

    await test.step('no native controls, no sideways overflow at 320 and 390', async () => {
      const natives = await page.evaluate(() => {
        const out = [];
        const walk = (root) => root.querySelectorAll('*').forEach((e) => {
          if (e.matches('select, input[type=checkbox], input[type=radio], input[type=date], input[type=time], input[type=color], input[type=range]')) out.push(e.outerHTML.slice(0, 80));
          if (e.shadowRoot) walk(e.shadowRoot);
        });
        walk(document);
        return out;
      });
      expect(natives).toEqual([]);
      for (const width of [320, 390]) {
        await page.setViewportSize({ width, height: 800 });
        const over = await page.evaluate(() => {
          const w = document.documentElement.clientWidth;
          const out = [];
          const walk = (root) => root.querySelectorAll('*').forEach((e) => {
            const r = e.getBoundingClientRect();
            if (r.right > w + 0.5 && r.width) out.push(`${e.tagName.toLowerCase()}.${e.className}[${e.dataset ? Object.keys(e.dataset).join() : ""}]:${Math.round(r.width)}`);
            if (e.shadowRoot) walk(e.shadowRoot);
          });
          walk(document);
          return out.slice(0, 8); // outermost offenders first
        });
        expect(over, `overflow at ${width}`).toEqual([]);
      }
    });
    expect(o.errors).toEqual([]);
  } finally {
    await o.close();
  }
});

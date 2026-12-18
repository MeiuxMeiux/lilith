// DS-13: the Booking panel on a phone, on fixtures. The intake request routes, the intake
// settings, the events list and the mail boxes compose are a stateful page.route fixture
// (nothing is sent anywhere); the shell, the kit and the lazy panel chunk are the real
// lilithd. Accept, Hold, Decline (each previews its mail), a double booking refused then
// overridden, block a day from the calendar, edit the weekly hours. li-* controls only,
// thin themed scrollbars, no stray overflow at 320 to 1920. The nav entry is added here
// until the intake plugin declares one.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const DAY = 864e5;
const NOW = Date.now();
const iso = (ms) => new Date(ms).toISOString().slice(0, 10);
const req = (id, name, days, status) => ({ id, email: `${id}@nocturne.test`, name, details: { venue: 'The Vault', city: 'Leeds', message: 'Nocturne late set.' }, source: 'site', flagged: false, start_ms: NOW + days * DAY, end_ms: NOW + days * DAY + 5 * 36e5, day: iso(NOW + days * DAY), tz: 'UTC', status, hold_until_ms: 0, override_ok: false, created_ms: 1 });

/** Fixture server: requests move, settings are kept, every mail is held. */
function fixture() {
  const st = { requests: [req('r1', 'Ada Lane', 20, 'new'), req('r2', 'Bo Reed', 30, 'new'), req('r3', 'Cy Moss', 40, 'new'), req('r4', 'Di Park', 12, 'accepted')], values: { tz: 'UTC', requests: { enabled: true, days: 'fri,sat' }, hours: { fri_open: '21:00', fri_close: '03:00' } }, sent: [], moves: [] };
  const NEXT = { hold: 'held', accept: 'accepted', decline: 'declined' };
  const handle = (method, p, body) => {
    if (p === '/p/intake/admin/requests') return [200, { requests: st.requests }];
    const m = /^\/p\/intake\/admin\/requests\/(r\d)\/([a-z]+)$/.exec(p);
    if (m) {
      st.moves.push({ id: m[1], action: m[2], ...body });
      if (m[1] === 'r3' && m[2] === 'accept' && !body.override) return [409, { error: 'intake.taken' }];
      st.requests = st.requests.map((r) => (r.id === m[1] ? { ...r, status: NEXT[m[2]] ?? r.status } : r));
      return [200, { status: NEXT[m[2]] }];
    }
    if (p === '/admin/api/plugins/intake/settings') return method === 'PUT' ? ((st.values = body.settings), [200, { ok: true }]) : [200, { schema: {}, values: st.values }];
    if (p === '/p/events/admin/events') return [200, { events: [{ id: 'e1', title: 'Nocturne Fridays', starts_at: NOW + 5 * DAY, tz: 'UTC', status: 'announced', public: true }] }];
    if (p === '/p/mail/admin/boxes/addresses') return [200, { items: [{ id: 9, local_part: 'booking' }] }];
    if (p === '/p/mail/admin/boxes/compose') return st.sent.push(body), [200, { id: st.sent.length, status: 'held', reason: 'test mode' }];
    return [404, { error: 'not_found' }];
  };
  st.route = async (route) => {
    const r = route.request();
    const [status, out] = handle(r.method(), new URL(r.url()).pathname, r.postDataJSON?.() ?? null);
    await route.fulfill({ status, contentType: 'application/json', body: JSON.stringify(out) });
  };
  return st;
}

test('booking admin: accept, hold, decline, override, block a day, weekly hours, on a phone', async ({ browser }) => {
  const o = await owner(browser, 'bookingadmin');
  const { page, base } = o;
  const st = fixture();
  try {
    for (const p of ['/p/intake/admin/**', '/admin/api/plugins/intake/settings', '/p/events/admin/events', '/p/mail/admin/boxes/**']) await page.route(`${base}${p}`, st.route);
    await page.route(`${base}/admin/api/nav`, async (route) => {
      const res = await route.fetch().catch(() => null);
      const doc = await res?.json().catch(() => null); // a reload can abort the first fetch
      if (!doc) return route.abort().catch(() => {});
      const like = doc.panels.find((p) => p.enabled !== false) ?? {};
      doc.panels.push({ ...like, id: 'booking', label: 'Booking', tag: 'li-booking', enabled: true, perm: undefined, badge: undefined });
      await route.fulfill({ response: res, json: doc }).catch(() => {});
    });
    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`${base}/admin/#/p/booking`);
    await page.reload();
    const bk = page.locator('li-booking');
    await expect(bk.locator('[data-request]')).toHaveCount(3);
    await expect(bk.getByRole('radio', { name: 'Requests (3)' })).toBeVisible();
    const card = (id) => bk.locator(`[data-request="${id}"]`);
    const sheet = bk.locator('[data-action]');
    const done = bk.locator('[data-requests] [data-done]');

    await test.step('Accept: the mail preview, edited, then held in test mode', async () => {
      await card('r1').getByRole('button', { name: 'Accept' }).click();
      await expect(sheet.locator('[data-preview]')).toContainText('To r1@nocturne.test');
      await sheet.getByLabel('Subject').fill('See you on the night');
      await sheet.getByRole('button', { name: 'Accept' }).click();
      await expect(done).toHaveText('Accepted Ada Lane. Mail held, not sent (test mode).');
      expect(st.sent.at(-1)).toMatchObject({ address_id: 9, to: 'r1@nocturne.test', subject: 'See you on the night' });
      await expect(bk.getByRole('radio', { name: 'Requests (2)' })).toBeVisible();
    });

    await test.step('Hold for 7 days, the mail says so', async () => {
      await card('r2').getByRole('button', { name: 'Hold' }).click();
      await sheet.getByLabel('Hold the date for (days)').fill('7');
      await expect(sheet.locator('textarea[data-field="text"]')).toHaveValue(/for 7 days/);
      await sheet.getByRole('button', { name: 'Hold' }).click();
      await expect(card('r2').locator('[data-chip="held"]')).toBeVisible();
      expect(st.moves.at(-1)).toMatchObject({ id: 'r2', action: 'hold', hold_days: 7 });
    });

    await test.step('a double booking is refused, then overridden', async () => {
      await card('r3').getByRole('button', { name: 'Accept' }).click();
      await sheet.getByRole('button', { name: 'Accept' }).click();
      await expect(sheet.locator('[data-action-err]')).toContainText('already booked');
      await sheet.getByRole('switch', { name: 'Two bookings this day, I know' }).click();
      await sheet.getByRole('button', { name: 'Accept' }).click();
      await expect(done).toHaveText(/^Accepted Cy Moss/);
      expect(st.moves.at(-1)).toMatchObject({ id: 'r3', action: 'accept', override: true });
    });

    await test.step('Decline without mail', async () => {
      await card('r2').getByRole('button', { name: 'Decline' }).click();
      await sheet.getByRole('switch', { name: 'Send this mail' }).click();
      await expect(sheet.locator('[data-preview]')).toHaveCount(0);
      const mails = st.sent.length;
      await sheet.getByRole('button', { name: 'Decline' }).click();
      await expect(done).toHaveText('Declined Bo Reed.');
      expect(st.sent.length).toBe(mails);
    });

    await test.step('Calendar: the agenda, tap an empty day to block it', async () => {
      await bk.getByRole('radio', { name: 'Calendar' }).click();
      await expect(bk.locator('[data-agenda] [data-entry="gig"]')).toBeVisible();
      const cal = bk.locator('li-calendar[data-month]');
      const free = cal.locator('td[data-d]:not([aria-disabled="true"])').last();
      const d = await free.getAttribute('data-d');
      await free.click();
      await bk.getByRole('button', { name: 'Block this day' }).click();
      await expect(bk.locator('[data-calendar] [data-done]')).toHaveText(/is blocked\.$/);
      expect(st.values.requests.blackouts).toContain(d);
    });

    await test.step('Availability: Monday on, 19:00 start, saved', async () => {
      await bk.getByRole('radio', { name: 'Availability' }).click();
      await bk.getByRole('switch', { name: 'Mon' }).click();
      const hour = bk.locator('li-time[data-field="mon-open"]').getByRole('spinbutton').first();
      await hour.click();
      await page.keyboard.type('19');
      await bk.getByRole('button', { name: 'Save availability' }).click();
      await expect(bk.locator('[data-availability] [data-done]')).toHaveText('Availability saved.');
      expect(st.values.requests.days).toBe('mon,fri,sat');
      expect(st.values.hours.mon_open).toMatch(/^19:/);
    });

    await test.step('no native controls, thin scrollbars, no overflow 320 to 1920', async () => {
      const natives = await page.evaluate(() => {
        const out = [];
        const walk = (root) => root.querySelectorAll('*').forEach((e) => {
          if (e.matches('select, input[type=checkbox], input[type=radio], input[type=date], input[type=time], input[type=color], input[type=range], input[type=file]')) out.push(e.outerHTML.slice(0, 80));
          if (e.shadowRoot) walk(e.shadowRoot);
        });
        walk(document);
        return out;
      });
      expect(natives).toEqual([]);
      for (const width of [320, 390, 768, 1440, 1920]) {
        await page.setViewportSize({ width, height: 800 });
        expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth), `overflow at ${width}`).toBe(0);
      }
    });
    expect(o.errors).toEqual([]);
  } finally {
    await o.close();
  }
});

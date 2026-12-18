// DS-14: the booking_form block in a real browser (Nocturne only). On a 390 px phone: five
// steps with choice chips and the day grid, a busy day cannot be picked and says why, a
// refusal from the server (the day got taken meanwhile) lands inline on the date step, then
// the "request sent, not yet confirmed" page. Overflow, native controls and scrollbars are
// measured at 320..1920. With JS off the same markup is plain :target pages posting
// form-encoded and answered with a 303 to #book-sent. Nothing leaves the box.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);
const day = (n) => new Date(Date.now() + n * 864e5).toISOString().slice(0, 10);

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: 'Book' });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

/** Take `date` through the public JSON route, as a stranger would (bot fields first). */
const take = (page, date, email) => page.evaluate(async ([date, email]) => {
  const { fields } = await (await fetch('/p/intake/form/request')).json();
  await new Promise((r) => setTimeout(r, 1700));
  const body = { ...fields, website: '', name: 'Early Bird', email, date, start: '20:00', end: '23:00' };
  const r = await fetch('/p/intake/request', { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
  return r.status;
}, [date, email]);

/** The owner accepts the newest request from `email` (only accepted or held days are busy). */
const accept = async (page, email) => shellApi(page, 'post', `/p/intake/admin/requests/${
  (await shellApi(page, 'get', '/p/intake/admin/requests')).requests.find((x) => x.email === email).id}/accept`, {});

test('booking form: phone steps, busy day, inline refusal, sent page, no-JS post', async ({ browser }) => {
  test.setTimeout(180_000);
  const o = await owner(browser, 'booking', { stepped: true });
  const { page, base } = o;
  const phone = await browser.newContext({ viewport: { width: 390, height: 844 }, hasTouch: true });
  const bare = await browser.newContext({ viewport: { width: 390, height: 844 }, javaScriptEnabled: false });
  const busy = day(5), race = day(6), good = day(7), plain = day(9);
  try {
    await shellApi(page, 'put', '/admin/api/plugins/content', { enabled: true });
    await shellApi(page, 'put', '/admin/api/plugins/intake', { enabled: true });
    await shellApi(page, 'put', '/admin/api/plugins/intake/settings', { settings: { tz: 'UTC', requests: { enabled: true, per_day: 1 } } });
    await publish(page, 'book', [{ kind: 'booking_form', title: 'Book a date' }]);

    const ph = await phone.newPage();
    const errs = [];
    ph.on('pageerror', (e) => errs.push(e.message));
    ph.on('response', (r) => r.status() >= 400 && errs.push(`${r.status()} ${r.url()}`));
    ph.on('console', (m) => m.type() === 'error' && errs.push(m.text()));
    const side = await phone.newPage(); // a second stranger tab (the owner page would need CSRF)
    await side.goto(`${base}/book`);
    await ph.goto(`${base}/book`);
    expect(await take(side, busy, 'first@nocturne.test')).toBe(202);
    await accept(page, 'first@nocturne.test');
    await ph.reload();
    const form = ph.locator('form.li-book[data-hydrated]');
    await expect(form, errs.join('\n')).toBeAttached();
    const next = () => form.locator('.li-book-step:visible .li-book-next').click();

    await test.step('step 1: a required choice says why, then a chip', async () => {
      await expect(ph.locator('#book-step-2')).toBeHidden();
      await next();
      await expect(ph.locator('#book-kind-why')).toHaveText('Needed.');
      await ph.getByRole('radio', { name: 'Club night' }).click();
      await expect(ph.getByRole('radio', { name: 'Club night' })).toHaveAttribute('aria-checked', 'true');
      await next();
    });

    await test.step('step 2: a busy day cannot be picked and says why', async () => {
      const b = form.locator(`.li-book-day[data-date="${busy}"]`);
      await expect(b).toHaveAttribute('aria-disabled', 'true');
      await expect(b).toHaveAttribute('aria-label', /Already booked that day/);
      await b.press('Enter'); // aria-disabled: Playwright will not click it
      await expect(ph.locator('#book-date-why')).toHaveText('Already booked that day.');
      await expect(form.locator('input[name=date]')).toHaveValue('');
      await form.locator(`.li-book-day[data-date="${race}"]`).click();
      await expect(form.locator('input[name=date]')).toHaveValue(race);
      await expect(ph.locator('[data-tz]')).toContainText('UTC');
      await ph.getByLabel('Start time').fill('21:00');
      await ph.getByLabel('End time').fill('02:00');
      await next(); await next(); // step 3 is all optional
      await ph.getByLabel('Your name').fill('Nocturne Guest');
      await ph.getByLabel('Email').fill('guest@nocturne.test');
      await next();
      await expect(form.locator('.li-book-review')).toContainText('Club night');
      await expect(form.locator('.li-book-review')).toContainText(race);
    });

    await test.step('server refusal shows inline on the date step', async () => {
      expect(await take(side, race, 'second@nocturne.test')).toBe(202);
      await accept(page, 'second@nocturne.test');
      await form.getByRole('button', { name: 'Send request' }).click();
      await expect(ph.locator('#book-step-2')).toBeVisible();
      await expect(ph.locator('#book-date-why')).toHaveText('Already booked that day.');
      await expect(form.locator(`.li-book-day[data-date="${race}"]`)).toHaveAttribute('aria-disabled', 'true');
    });

    for (const w of [320, 390, 768, 1440, 1920]) {
      await ph.setViewportSize({ width: w, height: 900 });
      const m = await ph.evaluate(measure, { panel: null });
      expect(Math.max(m.page.html, m.page.body), `overflow at ${w}: ${JSON.stringify(m.page.culprits)}`).toBeLessThanOrEqual(0);
      expect(m.native, `native controls at ${w}`).toEqual([]);
      expect(m.colors, `default scrollbars at ${w}`).toEqual([]);
    }
    await ph.setViewportSize({ width: 390, height: 844 });
    await test.step('another day, then the sent page', async () => {
      await form.locator(`.li-book-day[data-date="${good}"]`).click();
      for (let i = 0; i < 3; i++) await next();
      await ph.waitForTimeout(1600); // the bot token is refreshed after each post
      await form.getByRole('button', { name: 'Send request' }).click();
      await expect(ph.getByRole('heading', { name: 'Request sent, not yet confirmed' })).toBeVisible();
      await expect(form.locator('.li-book-step:visible')).toHaveCount(0);
      const { requests } = await shellApi(page, 'get', '/p/intake/admin/requests');
      expect(JSON.stringify(requests)).toContain('guest@nocturne.test');
    });

    await test.step('no JS: plain pages, form post, 303 to the sent page', async () => {
      const np = await bare.newPage();
      await np.goto(`${base}/book`);
      await expect(np.locator('#book-step-1')).toBeVisible();
      await expect(np.locator('#book-step-2')).toBeHidden();
      await np.getByLabel('What is the event?').fill('Wedding');
      await np.locator('#book-step-1 .li-book-next').click();
      await expect(np.locator('#book-step-2')).toBeVisible();
      await np.getByLabel('Date').fill(plain);
      await np.getByLabel('Start time').fill('18:00');
      await np.getByLabel('End time').fill('23:00');
      await np.locator('#book-step-2 .li-book-next').click();
      await np.locator('#book-step-3 .li-book-next').click();
      await np.getByLabel('Your name').fill('Plain Guest');
      await np.getByLabel('Email').fill('plain@nocturne.test');
      await np.locator('#book-step-4 .li-book-next').click();
      await np.waitForTimeout(1600).then(() => np.getByRole('button', { name: 'Send request' }).click()); // token ages 1.5 s
      await expect(np).toHaveURL(/\/book#book-sent$/);
      await expect(np.getByRole('heading', { name: 'Request sent, not yet confirmed' })).toBeVisible();
      expect((await np.evaluate(measure, { panel: null })).native).toEqual([]);
      const rs = (await shellApi(page, 'get', '/p/intake/admin/requests')).requests; // not spam:
      expect(rs.find((x) => x.email === 'plain@nocturne.test')?.status).toBe('new');
    });
    expect(o.errors).toEqual([]);
    expect(errs.filter((e) => !/409/.test(e))).toEqual([]);
  } finally {
    await phone.close();
    await bare.close();
    await o.close();
  }
});

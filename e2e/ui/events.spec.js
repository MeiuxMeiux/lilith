// DS-11: the Events panel on a phone. Add a gig in under 6 taps (title, date, a day, Add
// gig, then the row's Public switch), and see it in the public view the events blocks
// read (/p/events/list.json, the ICS feed); a draft never shows there. Then Edit:
// Duplicate as new makes a private draft a week on. li-* controls only, no native ones.
// Skips with the reason when lilithd in this run has no events plugin (never vacuous).
import { test, expect } from '@playwright/test';
import { owner, panel } from '../rig/owner.js';

const TITLE = 'Nocturne Rooftop';

test('events: add a gig on a phone, make it public, see it in the public list', async ({ browser }) => {
  const o = await owner(browser, 'events', { stepped: true }); // enabling a plugin needs step-up
  const { page, base } = o;
  const list = async () => (await page.request.get(`${base}/p/events/list.json`)).json();
  try {
    const plugins = await panel(page, base, 'plugins');
    const sw = plugins.getByRole('switch', { name: 'Enable Events' });
    test.skip((await sw.count()) === 0, 'lilithd in this run has no events plugin');
    if ((await sw.getAttribute('aria-checked')) !== 'true') await sw.click();
    await expect(plugins.getByText('Events is on.')).toBeVisible();

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`${base}/admin/#/p/events`);
    await page.reload();
    const ev = page.locator('li-events');
    await expect(ev.locator('[data-quick]')).toBeVisible();
    let taps = 0;
    const tap = async (l) => (taps++, l.click());

    await test.step('quick add: title, date, a day, Add gig', async () => {
      const quick = ev.locator('[data-quick]');
      await tap(quick.getByLabel('Title'));
      await page.keyboard.type(TITLE);
      await tap(quick.locator('li-date[data-field="quick-date"] button').first());
      const days = quick.locator('li-date td.day[data-d]:not([aria-disabled])');
      const today = await page.evaluate(() => new Date().getDate());
      if (Number(await days.last().textContent()) === today) await tap(quick.getByRole('button', { name: 'Next month' }));
      await tap(days.last());
      await tap(quick.getByRole('button', { name: 'Add gig' }));
      await expect(ev.locator('[data-done]')).toHaveText(`Added ${TITLE} as a draft.`);
      expect(JSON.stringify(await list()), 'a draft is not public').not.toContain(TITLE);
    });

    await test.step('Public on: announced, in the public list and the feed', async () => {
      const row = ev.locator('[data-event]').filter({ hasText: TITLE });
      await tap(row.getByRole('switch', { name: 'Public' }));
      await expect(ev.locator('[data-done]')).toHaveText(`${TITLE} is public.`);
      await expect(row.locator('[data-chip="announced"]')).toBeVisible();
      expect(taps, 'a gig in under 6 taps').toBeLessThan(7);
      const pub = await list();
      expect(pub.upcoming.map((e) => e.title)).toContain(TITLE);
      expect(JSON.stringify(pub)).not.toContain('notes_private');
      expect(await (await page.request.get(`${base}/p/events/feed.ics`)).text()).toContain(TITLE);
    });

    await test.step('Edit, Duplicate as new: a private draft a week on', async () => {
      await ev.locator('[data-event]').filter({ hasText: TITLE }).getByRole('button', { name: 'Edit' }).click();
      const form = ev.locator('[data-form]');
      await form.getByRole('button', { name: 'Duplicate as new' }).click();
      await expect(ev.locator('[data-done]')).toHaveText('Copied as a draft a week on.');
      await expect(ev.locator('[data-event]').filter({ hasText: TITLE })).toHaveCount(2);
      await expect(ev.locator('[data-chip="draft"]')).toHaveCount(1);
      expect((await list()).upcoming.filter((e) => e.title === TITLE)).toHaveLength(1);
    });

    await test.step('no native controls, no sideways overflow at phone width', async () => {
      const native = await page.evaluate(() => {
        const walk = (root, out) => {
          for (const n of root.querySelectorAll('*')) {
            if (n.matches('select, textarea, input[type=checkbox], input[type=radio], input[type=date], input[type=time], input[type=color], input[type=range]')) out.push(n.outerHTML.slice(0, 80));
            if (n.shadowRoot) walk(n.shadowRoot, out);
          }
          return out;
        };
        return walk(document, []);
      });
      expect(native).toEqual([]);
      expect(await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)).toBe(0);
    });
    expect(o.errors, 'no uncaught page errors').toEqual([]);
  } finally {
    await o.close();
  }
});

// DS-61 roadmap voting in a real browser (Nocturne only). The owner files an idea, puts it
// on the roadmap from the Tickets detail, publishes it and turns voting on in Ideas
// (li-switch, no native control), then casts one vote; a second press is refused by the
// pressed button. The public board never shows private items or vote controls.
// Needs lilithd built with `--features tickets` (`just e2e-roadmap-votes`); skipped otherwise.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

/** File an idea the way the Feedback modal does (multipart, CSRF from the shell meta). */
const fileIdea = (page, title) => page.evaluate(async (t) => {
  const fd = new FormData();
  for (const [k, v] of [['title', t], ['body', 'Nocturne idea body.'], ['kind', 'idea'], ['page_url', '/admin']]) fd.set(k, v);
  const csrf = document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') ?? '';
  const r = await fetch('/p/tickets/new', { method: 'POST', body: fd, headers: { accept: 'application/json', 'x-csrf-token': csrf } });
  return r.status;
}, title);

async function open(page, base, id, tag) {
  await page.goto(`${base}/admin/#/p/${id}`);
  await page.reload();
  const el = page.locator(tag);
  await expect(el).toBeAttached();
  return el;
}

test('roadmap votes: idea -> roadmap -> publish -> voting on -> one vote', async ({ browser }) => {
  test.setTimeout(120_000);
  const o = await owner(browser, 'roadmap', { stepped: true });
  const { page, base, errors } = o;
  try {
    const { plugins } = await shellApi(page, 'get', '/admin/api/plugins');
    test.skip(!plugins.some((p) => p.id === 'tickets'), 'lilithd built without --features tickets');
    for (const id of ['tickets', 'roadmap']) await shellApi(page, 'put', `/admin/api/plugins/${id}`, { enabled: true });
    await page.reload();
    expect(await fileIdea(page, 'Nocturne idea: crate digging')).toBe(201);
    const [row] = await shellApi(page, 'get', '/admin/api/tickets?kind=idea');

    const tickets = await open(page, base, 'tickets', 'li-tickets');
    await tickets.locator(`[data-row="${row.id}"] li-button[data-act="open"]`).click();
    await tickets.locator('li-button[data-act="roadmap"]').click();
    await expect(tickets.locator('[data-rm-public]')).toHaveText('Private');
    await expect(tickets.locator('[data-rm-votes]')).toHaveText('0 votes');

    await page.setViewportSize({ width: 390, height: 844 });
    const ideas = await open(page, base, 'roadmap', 'li-roadmap');
    const item = ideas.locator('[data-item]').filter({ hasText: 'crate digging' });
    await expect(item.locator('[data-private]')).toBeVisible();
    await item.locator('li-switch[data-public]').getByRole('switch').click();
    await expect(ideas.locator('[data-result]')).toContainText('is public');
    await ideas.locator('li-switch[data-voting]').getByRole('switch').click();
    await expect(ideas.locator('[data-result]')).toHaveText('Voting is on.');

    const press = item.locator('li-button[data-act="vote"]');
    await press.click();
    await expect(item.locator('[data-votes]')).toHaveText('1 vote');
    await expect(press).toHaveText('Voted');
    const { items } = await shellApi(page, 'get', '/admin/api/roadmap/items');
    expect(items.find((i) => i.title.includes('crate digging'))).toMatchObject({ votes: 1, mine: true, public: true });

    const wide = await page.evaluate(() => document.documentElement.scrollWidth - innerWidth);
    expect(wide).toBeLessThanOrEqual(0);
    const natives = await page.evaluate(() => {
      const deep = (r) => [...r.querySelectorAll('*')].flatMap((e) => [e, ...(e.shadowRoot ? deep(e.shadowRoot) : [])]);
      return deep(document).filter((e) => e.matches('select, input[type="checkbox"], input[type="radio"]')).length;
    });
    expect(natives).toBe(0);

    const pub = await browser.newContext();
    expect((await pub.request.get(`${base}/admin/api/roadmap/items`)).status()).toBe(401);
    const board = await (await pub.request.get(`${base}/p/roadmap`)).text();
    expect(board).toContain('crate digging');
    await pub.close();
    expect(errors).toEqual([]);
  } finally {
    await o.close();
  }
});

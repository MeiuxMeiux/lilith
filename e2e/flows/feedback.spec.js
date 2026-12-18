// DS-49 feedback kit in a real browser (Nocturne only): the admin Feedback button files a
// bug with an opt-in screenshot and an idea; staff puts the idea on the roadmap (one
// private request, live votes on the ticket detail); on a curtained page the staff
// session gets "Pin a comment", picks a spot, sends, and the ticket carries the anchor.
// Needs lilithd built with `--features tickets` (`just e2e-feedback`); skipped otherwise.
// Screen capture is a canvas stream stub (no real screen is ever read). Nothing leaves the box.
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function publish(page, slug, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title: slug });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

/** A fake display stream: one painted canvas frame (stands in for the share picker). */
const stubCapture = (page) => page.evaluate(() => {
  navigator.mediaDevices.getDisplayMedia = async () => {
    const c = Object.assign(document.createElement('canvas'), { width: 64, height: 40 });
    const g = c.getContext('2d');
    g.fillStyle = '#c9a227';
    g.fillRect(0, 0, 64, 40);
    const s = c.captureStream(5);
    setTimeout(() => g.fillRect(0, 0, 8, 8), 50);
    return s;
  };
});

async function file(page, kind, title, shot) {
  const fb = page.locator('li-admin-feedback');
  await fb.getByRole('button', { name: 'Feedback' }).click();
  const modal = fb.locator('li-modal');
  await modal.getByRole('radio', { name: kind }).click();
  await modal.getByLabel('Title').fill(title);
  await modal.locator('textarea').fill(`Nocturne ${kind}: the queue forgets its order.`);
  if (shot) {
    await modal.getByRole('button', { name: 'Add a screenshot' }).click();
    await expect(modal.getByRole('button', { name: 'Remove screenshot' })).toBeVisible();
  }
  await modal.getByRole('button', { name: 'Send' }).click();
  await expect(modal.getByRole('status')).toContainText('Thanks!', { timeout: 15_000 });
  await modal.locator('button.close').click();
  await expect(modal.getByRole('dialog')).toBeHidden();
  const rows = await shellApi(page, 'get', `/admin/api/tickets?kind=${kind.toLowerCase()}`);
  return rows.find((r) => r.title === title);
}

test('feedback: bug with shot, idea to roadmap, pin on a curtained page', async ({ browser }) => {
  test.setTimeout(180_000);
  const o = await owner(browser, 'feedback', { stepped: true });
  const { page, base } = o;
  try {
    const { plugins } = await shellApi(page, 'get', '/admin/api/plugins');
    test.skip(!plugins.some((p) => p.id === 'tickets'), 'lilithd built without --features tickets');
    for (const id of ['tickets', 'roadmap', 'curtain', 'content']) {
      await shellApi(page, 'put', `/admin/api/plugins/${id}`, { enabled: true });
    }
    await page.reload();
    await stubCapture(page);

    const bug = await file(page, 'Bug', 'Nocturne bug with a shot', true);
    expect(bug.shots).toBe(1);
    const idea = await file(page, 'Idea', 'Nocturne idea: dusk mode', false);
    expect(idea.shots).toBe(0);

    const linked = await shellApi(page, 'post', `/admin/api/tickets/${idea.id}/roadmap`, {});
    expect([linked.created, linked.public, linked.votes]).toEqual([true, false, 0]);
    const again = await shellApi(page, 'post', `/admin/api/tickets/${idea.id}/roadmap`, {});
    expect([again.item, again.created]).toEqual([linked.item, false]);
    const d = await shellApi(page, 'get', `/admin/api/tickets/${idea.id}`);
    expect(d.roadmap.item).toBe(linked.item);

    const blocks = [{ kind: 'heading', level: 2, text: 'Nocturne' }, { kind: 'heading', level: 3, text: 'Late sets only' }];
    await publish(page, 'coming-soon', blocks);
    await publish(page, 'about', blocks);
    await shellApi(page, 'post', '/p/curtain/admin/switch', { on: true });
    const pub = await browser.newContext();
    const plain = await (await pub.request.get(`${base}/about`)).text();
    expect(plain).not.toContain('data-island="pin"');
    await pub.close();

    await page.setViewportSize({ width: 390, height: 844 });
    await page.goto(`${base}/about`);
    const opener = page.getByRole('button', { name: 'Pin a comment' });
    await expect(opener).toBeVisible();
    await opener.click();
    await page.getByRole('dialog', { name: 'Pick a spot' }).click({ position: { x: 120, y: 160 } });
    const sheet = page.locator('.li-pin-sheet');
    await expect(sheet).toBeVisible();
    await sheet.getByLabel('Title').fill('Nocturne pinned spot');
    await sheet.getByLabel('What happened?').fill('This heading is too close to the edge.');
    await sheet.getByRole('button', { name: 'Send report' }).click();
    await expect(sheet.getByRole('status')).toContainText(/#\d+/, { timeout: 30_000 });

    await page.goto(`${base}/admin`);
    const rows = await shellApi(page, 'get', '/admin/api/tickets');
    const pinned = rows.find((r) => r.title === 'Nocturne pinned spot');
    const pd = await shellApi(page, 'get', `/admin/api/tickets/${pinned.id}`);
    expect(pd.anchor.viewport).toBe('390x844');
    expect(pd.anchor.x_pct).toBeGreaterThan(0);
    expect(pd.roadmap).toBeNull();
  } finally {
    await o.close();
  }
});

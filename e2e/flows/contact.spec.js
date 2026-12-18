// DS-78: the contact form block wears the theme in every skin (base + the six artist-*):
// each text field differs from a reverted (UA default) clone, the focus ring is the
// accent-text outline, the send button is accent-filled, label text clears AA on the page.
// No native controls, no overflow. Nothing outbound (the form is never submitted).
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';

const SKINS = ['', ...['lantern', 'pulse', 'salon', 'signal', 'cassette', 'gallery'].map((s) => `artist-${s}`)];

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

// Per field: same-as-UA flag; button fill; label contrast (WCAG ratio vs the nearest opaque bg).
const look = () => {
  const KEYS = ['background-color', 'border-top-color', 'border-top-style', 'border-top-width', 'border-top-left-radius', 'padding-left'];
  const probe = (v) => { const i = document.createElement('i'); i.style.color = v; document.body.append(i); const c = getComputedStyle(i).color; i.remove(); return c; };
  const rgb = (c) => c.match(/[\d.]+/g).map(Number);
  const lum = (c) => rgb(c).slice(0, 3).map((v) => { v /= 255; return v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4; })
    .reduce((s, v, i) => s + v * [0.2126, 0.7152, 0.0722][i], 0);
  const bg = (el) => { for (; el; el = el.parentElement) { const c = getComputedStyle(el).backgroundColor; if (rgb(c)[3] !== 0) return c; } return getComputedStyle(document.documentElement).backgroundColor; };
  const ratio = (a, b) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x + 0.05) / (y + 0.05); };
  const fields = [...document.querySelectorAll('.li-contact .li-field input, .li-contact .li-field textarea')].map((f) => {
    const ua = document.createElement(f.tagName);
    if (f.tagName === 'INPUT') ua.type = f.type;
    ua.style.setProperty('all', 'revert', 'important');
    f.parentElement.append(ua);
    const a = getComputedStyle(f), b = getComputedStyle(ua);
    const same = KEYS.every((k) => a.getPropertyValue(k) === b.getPropertyValue(k));
    ua.remove();
    return { name: f.name, same, text: ratio(a.color, a.backgroundColor) >= 4.5 };
  });
  const send = document.querySelector('.li-contact-send');
  const label = document.querySelector('.li-contact .li-field span');
  return {
    fields,
    sendFill: getComputedStyle(send).backgroundColor === probe('var(--li-accent)'),
    sendAA: ratio(getComputedStyle(send).color, getComputedStyle(send).backgroundColor) >= 4.5,
    labelAA: ratio(getComputedStyle(label).color, bg(label)) >= 4.5,
    ring: probe('var(--li-accent-text)'),
  };
};

test('contact form: themed fields, focus ring and send button in every skin', async ({ browser }) => {
  const o = await owner(browser, 'contact', { stepped: true, skins: SKINS.filter(Boolean) });
  const { page, base, ctx } = o;
  const third = [];
  await ctx.route((u) => !u.href.startsWith(base), (r) => { third.push(r.request().url()); r.abort(); });
  try {
    await shellApi(page, 'put', '/admin/api/plugins/content', { enabled: true });
    const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug: 'contact', title: 'Contact' });
    const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
    await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks: [{ kind: 'contact_form', title: 'Write to us' }] });
    await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
    for (const id of SKINS) {
      await test.step(id || 'base', async () => {
        await page.setViewportSize({ width: 1440, height: 900 });
        await page.goto(`${base}/contact${id ? `?skin=${id}` : ''}`);
        await expect(page.locator('.li-contact .li-field')).toHaveCount(4);
        const l = await page.evaluate(look);
        expect(l.fields.filter((f) => f.same).map((f) => f.name), `${id} UA-default fields`).toEqual([]);
        expect(l.fields.filter((f) => !f.text).map((f) => f.name), `${id} field text AA`).toEqual([]);
        expect([l.sendFill, l.sendAA, l.labelAA], `${id} send fill, send AA, label AA`).toEqual([true, true, true]);
        await page.locator('.li-contact input[name="email"]').focus();
        await page.keyboard.press('Tab'); // keyboard focus = :focus-visible on the next field
        const ring = await page.evaluate(() => { const s = getComputedStyle(document.activeElement); return [s.outlineStyle, s.outlineColor]; });
        expect(ring, `${id} focus ring`).toEqual(['solid', l.ring]);
        for (const w of [320, 390, 1440]) {
          await page.setViewportSize({ width: w, height: 900 });
          const m = await page.evaluate(measure, { panel: null });
          expect(Math.max(m.page.html, m.page.body), `${id} overflow at ${w}`).toBeLessThanOrEqual(0);
          expect(m.native, `${id} native controls at ${w}`).toEqual([]);
        }
      });
    }
    expect(third, 'nothing outbound').toEqual([]);
    expect(o.errors).toEqual([]);
  } finally {
    await o.close();
  }
});

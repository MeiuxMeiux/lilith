// DS-57: the six artist kit flavors (skins/artist-*) in a real browser. They boot as product
// packs (site/skins, the way a kit site carries its pick) over one Nocturne kit-shaped site:
// (DS-57b) hero + accent CTA, dates, mix cards, tile strip, press quote, about, booking;
// nav = four real pages (the kit page hidden: the brand links home). (DS-57c) all six reworked;
// the page (root) scrollbar wears each flavor's own thumb/track, never the generic grey. Each flavor at 320..1920, in its default variant: the pack is worn (data-skin, data-theme), its
// own fonts and tokens apply, overflow 0, no native controls, themed scrollbars, basic a11y
// (lang, one h1, named links, alt on images). Shots land in <run>/kit-skins/ for the desk's
// contact sheet. Nothing outbound.
import fs from 'node:fs';
import path from 'node:path';
import { test, expect } from '@playwright/test';
import { owner } from '../rig/owner.js';
import { measure } from '../rig/measure.js';
import { REPO } from '../rig/boot.js';

const SKINS = ['lantern', 'pulse', 'salon', 'signal', 'cassette', 'gallery'].map((s) => `artist-${s}`);
const WIDTHS = [320, 390, 768, 1440, 1920];

const gig = (d, t, p) => `${d}\n${t} \u00b7 ${p}`; // a flavor may set pre-line: the date on its own line
const mix = (title, length, genres) => ({ title, length, genres, url: '/mixes' });
const para = (text) => ({ kind: 'rich_text', spans: [{ text }] });
const tile = (text) => [para(text)];
// A whole kit home: hero + CTA, dates, mix cards, a tile strip, press, about, booking.
const FIXTURE = [
  { kind: 'hero', title: 'Nocturne', text: 'Late sets, long blends, warm low end.', cta: { label: 'Send a booking request', href: '/book' } },
  { kind: 'heading', level: 2, text: 'Upcoming dates' },
  { kind: 'list', ordered: false, items: [gig('Fri 12 Dec', 'Low Tide', 'Harbour Room'), gig('Sat 20 Dec', 'Afterglow', 'The Lamp House'), gig('Wed 31 Dec', 'Last Light', 'Rooftop at Pier 9')] },
  { kind: 'mix_list', title: 'Mixes', mixes: [mix('Dusk Tapes 01', '58:12', ['deep house']), mix('Soul Edits, Vol. 2', '1:04:40', ['soul', 'disco']), mix('Harbour Room, live', '2:11:05', ['house'])] },
  { kind: 'heading', level: 2, text: 'From the floor' },
  { kind: 'columns', columns: [tile('Harbour Room, 4 a.m.'), tile('Rooftop, golden hour'), tile('The Lamp House'), tile('Pier 9, New Year')] },
  { kind: 'quote', text: 'Nocturne reads a room like a book and closes it gently.', cite: 'Night Notes' },
  { kind: 'heading', level: 2, text: 'About' },
  para('Nocturne plays deep house and soul edits from dusk to close: club nights, rooftop sessions, private events.'),
  { kind: 'links', title: 'Book Nocturne', items: [{ label: 'Send a booking request', href: '/book', note: 'Clubs, parties, private events' }] },
];

const shellApi = (page, method, url, body) =>
  page.evaluate(([m, u, b]) => document.querySelector('li-admin-shell').api[m](u, b), [method, url, body]);

async function publish(page, slug, title, blocks) {
  const node = await shellApi(page, 'post', '/admin/api/pages', { parent: '', slug, title });
  const { rev } = await shellApi(page, 'get', `/admin/api/pages/${node.id}`);
  await shellApi(page, 'put', `/admin/api/pages/${node.id}/blocks`, { base_rev: rev, blocks });
  await shellApi(page, 'post', `/admin/api/pages/${node.id}/status`, { to: 'published' });
}

const a11y = () => {
  const named = (el) => (el.getAttribute('aria-label') || el.textContent || '').trim().length > 0;
  return {
    lang: document.documentElement.lang,
    h1: document.querySelectorAll('h1').length,
    unnamed: [...document.querySelectorAll('a[href], button')].filter((el) => !named(el)).map((el) => el.outerHTML.slice(0, 80)),
    noAlt: [...document.querySelectorAll('img:not([alt])')].map((el) => el.src),
  };
};

test('kit skins: six artist flavors wear cleanly at every width', async ({ browser }) => {
  const o = await owner(browser, 'kitskins', { stepped: true, skins: SKINS });
  const { page, base, ctx } = o;
  const third = [];
  await ctx.route((u) => !u.href.startsWith(base), (r) => { third.push(r.request().url()); r.abort(); });
  const shots = path.join(process.env.E2E_DIR, 'kit-skins');
  fs.mkdirSync(shots, { recursive: true });
  try {
    await shellApi(page, 'put', '/admin/api/plugins/content', { enabled: true });
    await shellApi(page, 'put', '/admin/api/plugins/content/settings', { settings: { nav: { hidden: 'kit' } } });
    for (const [slug, title] of [['mixes', 'Mixes'], ['dates', 'Dates'], ['press', 'Press'], ['book', 'Book']]) {
      await publish(page, slug, title, [para(`${title} for Nocturne.`)]);
    }
    await publish(page, 'kit', 'Home', FIXTURE);
    const fonts = {};
    for (const id of SKINS) {
      const toml = fs.readFileSync(path.join(REPO, 'skins', id, 'skin.toml'), 'utf8');
      fonts[id] = { display: /^display = "(.+)"/m.exec(toml)[1], mode: /^default_variant = "(.+)"/m.exec(toml)[1] };
    }
    await page.emulateMedia({ reducedMotion: 'reduce' }); // settled headlines for the shots
    for (const id of SKINS) {
      await test.step(id, async () => {
        await page.setViewportSize({ width: 1440, height: 900 });
        await page.goto(`${base}/kit?skin=${id}&mode=${fonts[id].mode}`);
        await expect(page.locator('html')).toHaveAttribute('data-skin', id);
        await expect(page.locator('html')).toHaveAttribute('data-theme', fonts[id].mode);
        const display = await page.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--li-font-display'));
        expect(display, `${id} display font`).toContain(fonts[id].display);
        const ax = await page.evaluate(a11y);
        expect([ax.lang.length > 0, ax.h1, ax.unnamed, ax.noAlt], `${id} a11y`).toEqual([true, 1, [], []]);
        const root = await page.evaluate(() => {
          const probe = (v) => { const i = document.createElement('i'); i.style.color = v; document.body.append(i); const c = getComputedStyle(i).color; i.remove(); return c; };
          const cs = getComputedStyle(document.documentElement);
          return { bar: cs.scrollbarColor, want: `${probe('var(--li-scrollbar-thumb)')} ${probe('var(--li-scrollbar-track)')}`, grey: probe('var(--li-muted)') };
        });
        expect(root.bar, `${id} root scrollbar themed`).toBe(root.want);
        expect(root.bar.startsWith(root.grey), `${id} root thumb is the flavor's, not grey`).toBe(false);
        { // primary CTA: accent-filled (AA via the on-accent/accent pair)
          const fill = await page.locator('.li-hero .li-cta').evaluate((el) => {
            const probe = document.createElement('i'); probe.style.color = 'var(--li-accent)'; document.body.append(probe);
            const want = getComputedStyle(probe).color; probe.remove();
            return [el.textContent, getComputedStyle(el).backgroundColor === want];
          });
          expect(fill, `${id} primary CTA`).toEqual(['Send a booking request', true]);
        }
        for (const w of WIDTHS) {
          await page.setViewportSize({ width: w, height: 900 });
          const m = await page.evaluate(measure, { panel: null });
          expect(Math.max(m.page.html, m.page.body), `${id} overflow at ${w}: ${JSON.stringify(m.page.culprits)}`).toBeLessThanOrEqual(0);
          expect(m.native, `${id} native controls at ${w}`).toEqual([]);
          expect(m.colors, `${id} default scrollbars at ${w}`).toEqual([]);
          if (w === 390 || w === 1440) await page.screenshot({ path: path.join(shots, `${id}-${w}.png`), fullPage: true });
        }
      });
    }
    await test.step('contact sheet', async () => { // six columns: 1440 over 390, full page, for the desk
      const img = (f) => `data:image/png;base64,${fs.readFileSync(path.join(shots, f)).toString('base64')}`;
      const col = (id) => `<figure><figcaption>${id}</figcaption><img src="${img(`${id}-1440.png`)}"><img class="m" src="${img(`${id}-390.png`)}"></figure>`;
      const sheet = await browser.newPage({ viewport: { width: 2400, height: 1200 } });
      await sheet.setContent(`<style>body{margin:0;padding:16px;background:#222;color:#eee;font:16px sans-serif;display:grid;grid-template-columns:repeat(6,1fr);gap:16px;align-items:start}
figure{margin:0;display:grid;gap:8px;justify-items:center}img{width:100%}img.m{width:40%}</style>${SKINS.map(col).join('')}`);
      await sheet.screenshot({ path: path.join(shots, 'contact-sheet.png'), fullPage: true });
      await sheet.close();
    });
    expect(third, 'nothing outbound').toEqual([]);
    expect(o.errors).toEqual([]);
  } finally {
    await o.close();
  }
});

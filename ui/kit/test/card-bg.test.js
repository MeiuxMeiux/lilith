import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import '../components/CardBg.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

afterEach(cleanup);
const V = JSON.stringify([{ key: 'media/sha256/cc/w960', width: 960 }, { key: 'media/sha256/aa/w480', width: 480 },
  { url: '/m/w1600 x.jpg', width: 1600 }, { url: '/m/bad', width: 0 }]);
const card = (a = '') => mount(`<li-card-bg base="/m/" variants='${V}' placeholder="/m/ph.png" colour="#334455" x="0.2" y="0.9" ${a}><h3>Nocturne</h3></li-card-bg>`);
const css = readFileSync('components/card-bg.css', 'utf8');

describe('li-card-bg', () => {
  it('srcset from valid variants, smallest first; keys joined to base; unsafe urls dropped', async () => {
    const c = await card();
    const img = $(c, '.img');
    expect(img.getAttribute('srcset')).toBe('/m/media/sha256/aa/w480 480w, /m/media/sha256/cc/w960 960w');
    expect(img.getAttribute('src')).toBe('/m/media/sha256/cc/w960');
    expect(img.getAttribute('sizes')).toBe('100vw');
    expect(img.getAttribute('alt')).toBe('');
    expect($(c, '.media').getAttribute('aria-hidden')).toBe('true');
  });

  it('dominant colour then placeholder paint first; the image shows only once loaded', async () => {
    const c = await card();
    const media = $(c, '.media');
    expect(media.style.getPropertyValue('--li-card-dominant')).toBe('#334455');
    expect($(c, '.ph').getAttribute('src')).toBe('/m/ph.png');
    const img = $(c, '.img');
    expect(img.classList.contains('loaded')).toBe(false);
    img.dispatchEvent(new Event('load'));
    await settle();
    expect(img.classList.contains('loaded')).toBe(true);
    expect(media.compareDocumentPosition(img) & Node.DOCUMENT_POSITION_CONTAINED_BY).toBeTruthy();
    expect([...media.children].map((e) => e.className.split(' ')[0])).toEqual(['ph', 'img', 'sheen', 'scrim']);
  });

  it('a non-hex colour is refused (no CSS injection); focal point drives object-position', async () => {
    const c = await card();
    expect($(c, '.media').style.getPropertyValue('--li-card-pos')).toBe('20% 90%');
    c.setAttribute('colour', 'red;background:url(x)');
    c.setAttribute('x', '7');
    await settle();
    expect($(c, '.media').style.getPropertyValue('--li-card-dominant')).toBe('');
    expect($(c, '.media').style.getPropertyValue('--li-card-pos')).toBe('100% 90%');
    expect(css).toMatch(/object-position: var\(--li-card-pos/);
  });

  it('slotted text sits above a --li-scrim overlay faded in with a mask', async () => {
    const c = await card();
    expect($(c, '.body slot')).not.toBeNull();
    expect(c.querySelector('h3').textContent).toBe('Nocturne');
    expect(css).toMatch(/\.scrim \{[^}]*background: var\(--li-scrim\);[^}]*mask-image: linear-gradient/);
    expect(css).toMatch(/color: var\(--li-text\)/);
  });

  it('prefers-reduced-motion: no fade, no sheen', () => {
    const rm = css.slice(css.indexOf('@media (prefers-reduced-motion: reduce)'));
    expect(rm).toMatch(/\.img \{ transition: none; \}/);
    expect(rm).toMatch(/\.sheen \{ display: none;/);
  });

  it('alt text makes the image meaningful; garbage variants render nothing broken', async () => {
    const c = await mount(`<li-card-bg variants="not json" alt="A lamp-lit desk"></li-card-bg>`);
    expect($(c, '.img')).toBeNull();
    expect($(c, '.media').hasAttribute('aria-hidden')).toBe(false);
    const d = await mount(`<li-card-bg src="/m/one.jpg" alt="A lamp-lit desk"></li-card-bg>`);
    expect($(d, '.img').getAttribute('alt')).toBe('A lamp-lit desk');
    expect($(d, '.img').hasAttribute('srcset')).toBe(false);
  });
});

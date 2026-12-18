// DS-49 admin Feedback button: lazy chunk (li-admin-feedback via panels.js); bug/idea/question
// file one ticket through POST /p/tickets/new with the CSRF header; screenshot opt-in.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import '../../../kit/src/index.js';
import { load, pkgOf } from '../src/panels.js';
import { settle } from '../../../kit/test/helpers.js';

let posts;
beforeEach(() => {
  document.head.innerHTML = '<meta name="csrf-token" content="c5rf">';
  posts = [];
  globalThis.fetch = vi.fn(async (url, init) => { posts.push([url, init]); return { status: 201, ok: true, json: async () => ({ number: 9 }) }; });
});

describe('li-admin-feedback', () => {
  it('is its own lazy chunk', async () => {
    expect(pkgOf('li-admin-feedback')).toBe('feedback');
    expect(await load('li-admin-feedback')).toBe(true);
    expect(customElements.get('li-admin-feedback')).toBeTruthy();
  });
  it('files an idea with the CSRF header and says so', async () => {
    await load('li-admin-feedback');
    const el = document.body.appendChild(document.createElement('li-admin-feedback'));
    await settle();
    const r = el.shadowRoot;
    r.querySelector('li-button').click();
    const g = r.querySelector('li-radio-group');
    g.value = 'idea';
    g.dispatchEvent(new Event('change', { bubbles: true }));
    const t = r.querySelector('li-input');
    t.value = 'Dark calendar';
    t.dispatchEvent(new Event('input', { bubbles: true }));
    const ta = r.querySelector('textarea');
    ta.value = 'Please';
    ta.dispatchEvent(new Event('input', { bubbles: true }));
    await settle();
    r.querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
    for (let i = 0; i < 6; i++) await settle();
    const [url, init] = posts[0];
    expect(url).toBe('/p/tickets/new');
    expect(init.headers['x-csrf-token']).toBe('c5rf');
    expect(init.body.get('kind')).toBe('idea');
    expect(init.body.get('shot')).toBeNull();
    expect(r.querySelector('p[role=status]').textContent).toContain('#9');
  });
  it('without getDisplayMedia (phones) offers a picture pick with the upload limits', async () => {
    Object.defineProperty(navigator, 'mediaDevices', { value: {}, configurable: true });
    await load('li-admin-feedback');
    const el = document.body.appendChild(document.createElement('li-admin-feedback'));
    await settle();
    const r = el.shadowRoot;
    r.querySelector('li-button').click();
    await settle();
    const d = r.querySelector('li-file-drop');
    expect(d).toBeTruthy();
    expect(d.accept).toBe('image/png,image/jpeg,image/webp');
    expect(Number(d.maxSize ?? d.getAttribute('max-size'))).toBe(4 * 1024 * 1024);
    expect([...r.querySelectorAll('li-button')].some((b) => /screenshot/i.test(b.textContent))).toBe(false);
    const big = new File(['x'], 'big.png', { type: 'image/png' });
    Object.defineProperty(big, 'size', { value: 5 * 1024 * 1024 });
    d.dispatchEvent(new CustomEvent('files', { detail: { files: [big], rejected: [] } }));
    await settle();
    expect(r.querySelector('p[role=status]').textContent).not.toBe('');
    const pic = new File(['png'], 'pic.png', { type: 'image/png' });
    d.dispatchEvent(new CustomEvent('files', { detail: { files: [pic], rejected: [] } }));
    for (const [sel, v] of [['li-input', 'Broken'], ['textarea', 'See picture']]) {
      const f = r.querySelector(sel);
      f.value = v;
      f.dispatchEvent(new Event('input', { bubbles: true }));
    }
    await settle();
    expect([...r.querySelectorAll('li-button')].some((b) => b.textContent === 'Remove picture')).toBe(true);
    r.querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
    for (let i = 0; i < 6; i++) await settle();
    const shot = posts[0][1].body.get('shot');
    expect(shot.name).toBe('pic.png');
    delete navigator.mediaDevices;
  });
});

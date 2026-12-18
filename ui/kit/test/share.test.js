import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../components/Share.svelte';
import { qrPath, rows, svgParts } from '../src/share.js';
import { $, cleanup, key, mount, settle } from './helpers.js';

const URL_ = 'https://nocturne.example/p/launch';
let [writes, shares] = [[], []];
const stub = (k, v) => Object.defineProperty(navigator, k, { value: v, configurable: true, writable: true });
const okClip = { writeText: (t) => (writes.push(t), Promise.resolve()) };
const noClip = { writeText: () => Promise.reject(new DOMException('no', 'NotAllowedError')) };

beforeEach(() => {
  [writes, shares] = [[], []];
  stub('clipboard', okClip);
  stub('share', undefined);
});
afterEach(() => (cleanup(), vi.restoreAllMocks(), vi.unstubAllGlobals()));

const page = (a = '') => mount(`<div><article id="post"><p>Night falls softly over the city.</p></article>
  <p id="outside">Elsewhere text.</p><li-share url="${URL_}" title="Nocturne launch" container="post" ${a}></li-share></div>`);
const share = (w) => w.querySelector('li-share');
const btn = (s, act) => $(s, `li-button[data-act=${act}]`);
async function press(s, act) {
  btn(s, act).shadowRoot.querySelector('button').click();
  for (let i = 0; i < 4; i++) await settle();
}
function select(node, from, to) {
  const r = document.createRange();
  r.setStart(node.firstChild, from);
  r.setEnd(node.firstChild, to);
  const sel = getSelection();
  sel.removeAllRanges();
  sel.addRange(r);
  document.dispatchEvent(new Event('selectionchange'));
}
const spy = (s, t) => { const f = vi.fn(); s.addEventListener(t, f); return f; };
const toasts = (s) => [...$(s, 'li-toast').shadowRoot.querySelectorAll('.toast .text')].map((t) => t.textContent);

describe('li-share', () => {
  it('copy link: clipboard gets the url, li-toast confirms, copy event', async () => {
    const s = share(await page());
    const f = spy(s, 'copy');
    expect($(s, '[role=group]').getAttribute('aria-label')).toBe('Share');
    expect(btn(s, 'share')).toBeNull(); // share sheet absent: no button, no share link of any kind
    expect(s.shadowRoot.querySelector('a, iframe, script, img')).toBeNull();
    await press(s, 'link');
    expect(writes).toEqual([URL_]);
    expect(toasts(s)).toEqual(['Link copied']);
    expect(f.mock.calls[0][0].detail).toEqual({ kind: 'link', text: URL_ });
  });

  it('copy as quote: last selection inside the container, title when cleared or outside', async () => {
    const w = await page();
    const s = share(w);
    select(w.querySelector('#post p'), 0, 11);
    await press(s, 'quote');
    expect(writes.at(-1)).toBe(`“Night falls”\n${URL_}`);
    expect(toasts(s)).toContain('Quote copied');
    getSelection().removeAllRanges();
    document.dispatchEvent(new Event('selectionchange'));
    await press(s, 'quote');
    expect(writes.at(-1)).toBe(`“Nocturne launch”\n${URL_}`);
    select(w.querySelector('#outside'), 0, 9);
    await press(s, 'quote');
    expect(writes.at(-1)).toBe(`“Nocturne launch”\n${URL_}`);
  });

  it('clipboard denied: typed copyerror, text selected in a read-only field, Esc closes', async () => {
    stub('clipboard', noClip);
    const s = share(await page());
    const f = spy(s, 'copyerror');
    await press(s, 'link');
    expect(f.mock.calls[0][0].detail).toEqual({ kind: 'link', reason: 'denied' });
    const box = $(s, '.manual');
    expect(box.dataset.reason).toBe('denied');
    expect($(s, '[role=alert]').textContent).toContain('Copying was blocked.');
    const ta = $(s, 'textarea');
    expect(ta.readOnly).toBe(true);
    expect(ta.value).toBe(URL_);
    expect(ta.getAttribute('aria-label')).toBe('Text to copy');
    expect(s.shadowRoot.activeElement).toBe(ta);
    await key(ta, 'Escape');
    expect($(s, '.manual')).toBeNull();
  });

  it('no clipboard API: reason unavailable, Done closes', async () => {
    stub('clipboard', undefined);
    const s = share(await page());
    const f = spy(s, 'copyerror');
    await press(s, 'quote');
    expect(f.mock.calls[0][0].detail.reason).toBe('unavailable');
    expect($(s, 'textarea').value).toBe(`“Nocturne launch”\n${URL_}`);
    await press(s, 'done');
    expect($(s, '.manual')).toBeNull();
  });

  it('share sheet present: navigator.share gets title + url; abort is silent', async () => {
    stub('share', (d) => (shares.push(d), Promise.resolve()));
    const s = share(await page());
    await press(s, 'share');
    expect(shares).toEqual([{ title: 'Nocturne launch', url: URL_ }]);
    stub('share', () => Promise.reject(new DOMException('x', 'AbortError')));
    await press(s, 'share');
    expect(toasts(s)).toEqual([]);
    stub('share', () => Promise.reject(new Error('boom')));
    await press(s, 'share');
    expect(toasts(s)).toEqual(['Sharing failed.']);
  });

  it('QR: hidden without data; matrix renders token-classed inline SVG with quiet zone', async () => {
    expect($(share(await page()), 'svg')).toBeNull();
    cleanup();
    const m = [[true, false, true], [false, true, false], [true, true, true]];
    const s = share(await page(`matrix='${JSON.stringify(m)}'`));
    const svg = $(s, 'svg.qr');
    expect(svg.getAttribute('viewBox')).toBe('0 0 11 11');
    expect(svg.getAttribute('role')).toBe('img');
    expect(svg.getAttribute('aria-label')).toBe('QR code for this link');
    expect($(s, 'path.qr-fg').getAttribute('d')).toBe('M4 4h1v1h-1zM6 4h1v1h-1zM5 5h1v1h-1zM4 6h3v1h-3z');
    expect(s.shadowRoot.innerHTML).not.toMatch(/fill=|style=|#[0-9a-f]{3,6}\b/i);
    s.matrix = null;
    await settle();
    expect($(s, 'svg')).toBeNull();
  });

  it('QR from a server SVG string: only viewBox and path d are kept', async () => {
    const svg = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29" role="img"><path fill="currentColor" d="M4 4h7v1h-7z"/></svg>';
    expect(svgParts(svg)).toEqual({ vb: [0, 0, 29, 29], d: 'M4 4h7v1h-7z' });
    expect(svgParts('<svg viewBox="0 0 9 9"><path d="M0 0 L9 9 url(x)"/></svg>')).toBeNull();
    expect(rows([[true], [false, true]])).toBeNull();
    expect(qrPath([[1, 1], [0, 1]])).toBe('M4 4h2v1h-2zM5 5h1v1h-1z');
  });

  it('makes no network calls', async () => {
    const [fetch, beacon, xhr] = [vi.fn(), vi.fn(), vi.fn()];
    vi.stubGlobal('fetch', fetch);
    vi.stubGlobal('XMLHttpRequest', xhr);
    stub('sendBeacon', beacon);
    stub('share', () => Promise.resolve());
    const w = await page(`matrix='[[true]]'`);
    const s = share(w);
    select(w.querySelector('#post p'), 0, 5);
    for (const act of ['link', 'quote', 'share']) await press(s, act);
    stub('clipboard', noClip);
    await press(s, 'link');
    expect(fetch).not.toHaveBeenCalled();
    expect(beacon).not.toHaveBeenCalled();
    expect(xhr).not.toHaveBeenCalled();
  });
});

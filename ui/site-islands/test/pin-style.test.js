// Pin sheet + opener styling (happy-dom): the sheet's form has no visible native file input
// (a role=button drop zone like the kit's li-file-drop instead), every control is themed
// from skin tokens at >= 44 px, scrollbars are thin, and Close hides the whole sheet.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import pin from '../pin.js';
import sheet from '../pin-sheet.js';
import { capture } from '../report-capture.js';

const flush = () => new Promise((r) => setTimeout(r, 0));
const css = () => document.adoptedStyleSheets.map((s) => [...s.cssRules].map((r) => r.cssText).join('\n')).join('\n');
const png = (n) => new File([new Uint8Array(8)], `s${n}.png`, { type: 'image/png' });

async function open() {
  const el = document.querySelector('[data-island=pin]');
  const done = sheet(el, document.createElement('button'), capture(), window);
  await flush();
  document.elementFromPoint = () => document.querySelector('p');
  document.querySelector('.li-pin-layer').dispatchEvent(new MouseEvent('click', { clientX: 5, clientY: 5, bubbles: true }));
  await done;
  await el.querySelector('.li-pin-sheet').lilithReady;
  return el;
}

beforeEach(() => {
  document.adoptedStyleSheets = [];
  delete document.liPinCss;
  document.body.innerHTML = '<main id="m"><p>a</p></main><div data-island="pin"></div>';
  globalThis.fetch = vi.fn(async () => ({ status: 200, ok: true, json: async () => ({ fields: { _t: 't' } }) }));
});

describe('pin sheet styling', () => {
  it('swaps the native file input for a keyboard drop zone', async () => {
    const el = await open();
    const input = el.querySelector('input[type=file]');
    expect(input.closest('[hidden]')).not.toBeNull();
    const zone = el.querySelector('.li-pin-drop');
    expect(zone.getAttribute('role')).toBe('button');
    expect(zone.tabIndex).toBe(0);
    const click = vi.spyOn(input, 'click').mockImplementation(() => {});
    zone.dispatchEvent(new KeyboardEvent('keydown', { key: 'Enter', bubbles: true }));
    expect(click).toHaveBeenCalledOnce();
    const ev = new Event('drop', { bubbles: true, cancelable: true });
    ev.dataTransfer = { files: [png(1), png(2)] };
    zone.dispatchEvent(ev);
    expect(ev.defaultPrevented).toBe(true);
    expect(el.querySelectorAll('.li-report-shots li')).toHaveLength(2);
  });

  it('themes every control from tokens, 44 px targets, thin scrollbars', async () => {
    await open();
    const s = css();
    for (const sel of ['.li-pin-sheet button', '.li-pin-drop', '.li-pin-close', '.li-pin-sheet input', '.li-pin-sheet textarea']) {
      expect(s).toContain(sel);
    }
    expect(s).toMatch(/min-block-size:\s*2\.75rem/);
    expect(s).toMatch(/scrollbar-width:\s*thin/);
    expect(s).not.toMatch(/#[0-9a-f]{3,6}\b/i);
  });

  it('Close hides the whole sheet and its marker', async () => {
    const el = await open();
    el.querySelector('.li-pin-close').click();
    expect(el.querySelector('.li-pin-sheet').hidden).toBe(true);
    expect(el.querySelector('.li-pin-mark')).toBeNull();
    expect(el.querySelector('.li-report-panel').hidden).toBe(false);
  });
});

describe('pin opener styling', () => {
  it('is a themed 44 px target', () => {
    pin(document.querySelector('[data-island=pin]'), () => new Promise(() => {}));
    expect(css()).toMatch(/\.li-pin-open\s*\{[^}]*min-block-size:\s*2\.75rem/);
  });
});

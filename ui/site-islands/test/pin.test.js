// pin island (happy-dom): nothing loads until the opener is used; a click on the layer
// becomes an anchor (selector + percent + viewport + skin) sent as hidden fields with the
// report; captured lines are listed for review and only the kept ones are sent; markers
// re-place by selector, then by percent.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import pin, { anchorOf, selectorOf, spot } from '../pin.js';
import sheet from '../pin-sheet.js';
import { capture } from '../report-capture.js';

const flush = () => new Promise((r) => setTimeout(r, 0));
let posts;

beforeEach(() => {
  document.documentElement.dataset.skin = 'nocturne';
  document.body.innerHTML = '<main id="m"><section class="mixes card"><p>a</p><p>b</p></section></main><div data-island="pin"></div>';
  posts = [];
  globalThis.fetch = vi.fn(async (url, init) => {
    if (init?.method === 'POST') posts.push(init.body);
    return { status: init?.method === 'POST' ? 201 : 200, ok: true, json: async () => (init?.method === 'POST' ? { number: 7 } : { fields: { _t: 't' } }) };
  });
});

describe('spot math', () => {
  it('builds a short CSS path that finds the element again', () => {
    const p = document.querySelectorAll('p')[1];
    const s = selectorOf(p);
    expect(s).toBe('#m > section.mixes.card > p:nth-of-type(2)');
    expect(document.querySelector(s)).toBe(p);
  });
  it('re-places by selector first, then by percent', () => {
    const a = anchorOf(document.querySelector('p'), 0, 0);
    expect(a).toMatchObject({ skin: 'nocturne', viewport: `${innerWidth}x${innerHeight}` });
    expect(spot(a).by).toBe('selector');
    expect(spot({ ...a, selector: '#gone' }).by).toBe('percent');
    expect(spot({ ...a, selector: 'p{' }).by).toBe('percent');
  });
});

describe('pin island', () => {
  it('loads the sheet only on first use and installs capture', () => {
    const el = document.querySelector('[data-island=pin]');
    const load = vi.fn(() => new Promise(() => {}));
    const b = pin(el, load);
    expect(load).not.toHaveBeenCalled();
    b.click();
    b.click();
    expect(load).toHaveBeenCalledOnce();
    expect(pin(el, load)).toBeNull();
  });

  it('pick -> marker + hidden fields; reviewed lines go with the report', async () => {
    const el = document.querySelector('[data-island=pin]');
    const opener = document.createElement('button');
    const cap = capture();
    cap.console(['keep this error']);
    cap.console(['token=abc drop me']);
    const done = sheet(el, opener, cap, window);
    await flush();
    const layer = document.querySelector('.li-pin-layer');
    expect(opener.getAttribute('aria-pressed')).toBe('true');
    document.elementFromPoint = () => document.querySelector('p');
    layer.dispatchEvent(new MouseEvent('click', { clientX: 5, clientY: 5, bubbles: true }));
    const a = await done;
    expect(document.querySelector('.li-pin-layer')).toBeNull();
    expect(el.querySelector('.li-pin-mark')).not.toBeNull();
    const form = el.querySelector('form');
    expect(form.querySelector('input[name=selector]').value).toBe(a.selector);
    const items = el.querySelectorAll('.li-pin-review li');
    expect(items).toHaveLength(2);
    items[1].querySelector('button').click();
    await el.querySelector('.li-pin-sheet').lilithReady;
    form.elements.title.value = 'Wrong colour';
    form.elements.body.value = 'Here';
    form.querySelector('button[type=submit]').click();
    await flush(); await flush();
    const fd = posts[0];
    expect(fd.get('x_pct')).toBe(String(a.x_pct));
    expect(fd.get('skin')).toBe('nocturne');
    expect(fd.get('body')).toContain('keep this error');
    expect(fd.get('body')).not.toContain('drop me');
  });

  it('Escape cancels without a marker or a form', async () => {
    const el = document.querySelector('[data-island=pin]');
    const done = sheet(el, document.createElement('button'), capture(), window);
    document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape' }));
    expect(await done).toBeNull();
    expect(el.querySelector('form, .li-pin-mark')).toBeNull();
  });
});

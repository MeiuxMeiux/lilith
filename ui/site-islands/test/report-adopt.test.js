// report island on a server-rendered form (render::report, W7-05e): enhanced in place, no
// nested <form>; open refreshes the hidden bot fields (overwrite, add missing); send is one
// POST of FormData(form) + fresh fields + shots, csrf as header AND field; capture is click-only.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import report from '../report.js';
import open, { NEW } from '../report-form.js';

// Same shape as crates/lilith-skin/src/render/report.rs render_report_form.
const SERVER = `<form method="post" enctype="multipart/form-data" action="/p/tickets/new" class="li-report" data-island="report">
<input type="hidden" name="_t" value="old-t"><input type="hidden" name="_n" value="old-n">
<input type="hidden" name="csrf" value="c-old"><input type="hidden" name="page_url" value="/docs/a">
<label class="li-report-trap" aria-hidden="true">Website <input name="website" value="" tabindex="-1" autocomplete="off"></label>
<label class="li-report-field"><span>Title</span><input name="title" required maxlength="120"></label>
<label class="li-report-field"><span>What happened?</span><textarea name="body" required maxlength="8000" rows="5"></textarea></label>
<label class="li-report-field"><span>Screenshots (up to 3)</span><input type="file" name="shot" accept="image/png,image/jpeg,image/webp" multiple></label>
<fieldset class="li-report-kinds"><legend>Send as</legend><div class="li-report-row">
<button type="submit" class="li-report-send" name="kind" value="bug">Bug</button>
<button type="submit" class="li-report-send" name="kind" value="question">Question</button>
<button type="submit" class="li-report-send" name="kind" value="idea">Idea</button></div></fieldset></form>`;
const FRESH = { _t: 'new-t', _n: 'new-n', _pc: 'pc1', website: '' };
let calls, replies, gdm;
const reply = (status, body) => ({ status, ok: status < 300, json: async () => body });
const flush = async (n = 6) => { for (let i = 0; i < n; i++) await new Promise((r) => setTimeout(r, 0)); };

beforeEach(() => {
  document.body.innerHTML = `<main>${SERVER}</main>`;
  calls = [];
  replies = [];
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push([url, init]);
    return replies.shift() || reply(200, { fields: FRESH, csrf: 'c-new' });
  });
  globalThis.URL.createObjectURL = () => 'blob:x';
  globalThis.URL.revokeObjectURL = () => {};
  const track = { stop() {} };
  gdm = vi.fn(async () => ({ getVideoTracks: () => [track], getTracks: () => [track] }));
  Object.defineProperty(navigator, 'mediaDevices', { value: { getDisplayMedia: gdm }, configurable: true });
  globalThis.ImageCapture = class { async grabFrame() { return { width: 8, height: 4 }; } };
  HTMLCanvasElement.prototype.getContext = () => ({ drawImage() {} });
  HTMLCanvasElement.prototype.toBlob = (cb) => cb(new Blob(['png'], { type: 'image/png' }));
});

const opened = async () => {
  const el = document.querySelector('[data-island=report]');
  report(el, async () => ({ default: open }));
  el.querySelector('button[data-open]').click();
  await flush();
  return el;
};
const val = (el, n) => [...el.elements].filter((e) => e.name === n).map((e) => e.value);

describe('report island on a server form', () => {
  it('enhances in place: no nested form, fresh bot fields overwrite and add, capture click-only', async () => {
    const el = await opened();
    expect(document.querySelectorAll('form').length).toBe(1);
    expect(el.querySelector('form')).toBe(null);
    expect(calls).toEqual([[NEW, { credentials: 'same-origin', headers: { accept: 'application/json' } }]]);
    expect([val(el, '_t'), val(el, '_n'), val(el, '_pc'), val(el, 'csrf')]).toEqual([['new-t'], ['new-n'], ['pc1'], ['c-new']]);
    expect(val(el, 'website')).toEqual(['']);
    expect(el.querySelector('button[data-open]').hidden).toBe(true);
    expect(el.querySelector('[role=status]')).not.toBe(null);
    expect(gdm).not.toHaveBeenCalled();
  });

  it('sends one POST of FormData(form) with the pressed kind, fresh fields, shots and csrf twice', async () => {
    const el = await opened();
    el.elements.title.value = ' Menu overlaps ';
    el.elements.body.value = 'On narrow screens.';
    const input = el.querySelector('input[type=file]');
    Object.defineProperty(input, 'files', { value: [new File(['x'], 'a.png', { type: 'image/png' })], configurable: true });
    input.dispatchEvent(new Event('change'));
    [...el.querySelectorAll('button')].find((b) => b.textContent === 'Capture this page').click();
    await flush(2);
    expect(gdm).toHaveBeenCalledTimes(1);
    expect(el.querySelectorAll('.li-report-shots img').length).toBe(2);
    replies.push(reply(201, { number: 7 }));
    el.requestSubmit(el.querySelector('button[value=idea]'));
    await flush();
    expect(calls.map(([u, i]) => [u, i.method || 'GET'])).toEqual([[NEW, 'GET'], [NEW, 'POST'], [NEW, 'GET']]);
    const { body: fd, headers } = calls[1][1];
    expect(fd).toBeInstanceOf(FormData);
    expect(headers).toEqual({ accept: 'application/json', 'x-csrf-token': 'c-new' });
    expect([fd.get('title'), fd.get('body'), fd.get('kind'), fd.get('page_url')])
      .toEqual(['Menu overlaps', 'On narrow screens.', 'idea', '/docs/a']);
    expect([fd.get('_t'), fd.get('_n'), fd.get('_pc'), fd.get('csrf'), fd.get('website')])
      .toEqual(['new-t', 'new-n', 'pc1', 'c-new', '']);
    expect(fd.getAll('kind')).toEqual(['idea']);
    expect(fd.getAll('shot').map((f) => f.name)).toEqual(['a.png', 'capture.png']);
    expect(el.querySelector('[role=status]').textContent).toBe('Thanks! Your report is #7.');
    expect(el.elements.title.value).toBe('');
    expect(document.querySelectorAll('form').length).toBe(1);
  });

  it('a failed refresh keeps the server fields and csrf for the POST', async () => {
    replies.push(reply(503, {}));
    const el = await opened();
    el.elements.title.value = 'x';
    el.elements.body.value = 'y';
    el.requestSubmit(el.querySelector('button[value=bug]'));
    await flush();
    const { body: fd, headers } = calls[1][1];
    expect([fd.get('_t'), fd.get('csrf'), fd.get('kind')]).toEqual(['old-t', 'c-old', 'bug']);
    expect(headers['x-csrf-token']).toBe('c-old');
  });
});

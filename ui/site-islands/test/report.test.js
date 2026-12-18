// report island (happy-dom): the entry loads the form module only on first open; open does
// exactly one GET for the bot fields; send is one multipart POST (repeated `shot` parts +
// bot fields); capture runs only after its click; error codes read as words.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import report from '../report.js';
import open, { NEW } from '../report-form.js';
import { say, WORDS } from '../report-words.js';
import { hint, MAX } from '../report-shots.js';

const FIELDS = { _t: 't0k', _n: 'n0nce', website: '' };
let calls, replies, gdm, stopped;
const reply = (status, body) => ({ status, ok: status < 300, json: async () => body ?? Promise.reject(new Error('no body')) });
const flush = () => new Promise((r) => setTimeout(r, 0));

beforeEach(() => {
  document.body.innerHTML = '<div data-island="report"></div>';
  calls = [];
  replies = [];
  stopped = 0;
  globalThis.fetch = vi.fn(async (url, init) => {
    calls.push([url, init]);
    return replies.shift() || reply(200, { fields: FIELDS });
  });
  globalThis.URL.createObjectURL = () => 'blob:x';
  globalThis.URL.revokeObjectURL = () => {};
  const track = { stop: () => stopped++ };
  gdm = vi.fn(async () => ({ getVideoTracks: () => [track], getTracks: () => [track] }));
  Object.defineProperty(navigator, 'mediaDevices', { value: { getDisplayMedia: gdm }, configurable: true });
  globalThis.ImageCapture = class { async grabFrame() { return { width: 8, height: 4 }; } };
  HTMLCanvasElement.prototype.getContext = () => ({ drawImage() {} });
  HTMLCanvasElement.prototype.toBlob = (cb) => cb(new Blob(['png'], { type: 'image/png' }));
});

const img = (name, type = 'image/png', size = 10) => new File(['x'.repeat(size)], name, { type });
const pickFiles = (el, list) => {
  const input = el.querySelector('input[type=file]');
  Object.defineProperty(input, 'files', { value: list, configurable: true });
  input.dispatchEvent(new Event('change'));
};
const opened = async () => {
  const el = document.querySelector('[data-island]');
  report(el, async () => ({ default: open }));
  el.querySelector('button[data-open]').click();
  for (let i = 0; i < 2; i++) await flush();
  return el;
};
const status = (el) => el.querySelector('[role=status]').textContent;
const submit = async (el) => {
  el.querySelector('form').dispatchEvent(new Event('submit', { cancelable: true }));
  for (let i = 0; i < 6; i++) await flush();
};

describe('report entry', () => {
  it('adds an opener and loads the form module only on first click', async () => {
    const el = document.querySelector('[data-island]');
    const load = vi.fn(async () => ({ default: vi.fn() }));
    const b = report(el, load);
    expect(b.textContent).toBe('Report a problem');
    expect(b.getAttribute('aria-expanded')).toBe('false');
    expect(load).not.toHaveBeenCalled();
    expect(calls).toEqual([]);
    b.click(); b.click();
    await flush();
    expect(load).toHaveBeenCalledTimes(1);
    expect(report(el, load)).toBe(null); // idempotent
  });
});

describe('report form', () => {
  it('open does exactly one GET for the bot fields', async () => {
    const el = await opened();
    expect(calls).toEqual([[NEW, { credentials: 'same-origin', headers: { accept: 'application/json' } }]]);
    expect(el.querySelector('button[data-open]').getAttribute('aria-expanded')).toBe('true');
    expect(gdm).not.toHaveBeenCalled();
  });

  it('sends one multipart POST with repeated shot parts and the bot fields', async () => {
    const el = await opened();
    el.querySelector('input[name=title]').value = 'Menu overlaps';
    el.querySelector('textarea[name=body]').value = 'On narrow screens.';
    el.querySelector('button[value=question]').click();
    pickFiles(el, [img('a.png'), img('b.webp', 'image/webp')]);
    expect(gdm).not.toHaveBeenCalled(); // capture never runs by itself
    const cap = [...el.querySelectorAll('button')].find((b) => b.textContent === 'Capture this page');
    cap.click();
    for (let i = 0; i < 2; i++) await flush();
    expect(gdm).toHaveBeenCalledTimes(1);
    expect(stopped).toBe(1);
    expect(el.querySelectorAll('.li-report-shots img').length).toBe(3);
    replies.push(reply(201, { number: 42 }));
    await submit(el);
    expect(calls.map(([u, i]) => [u, i.method || 'GET'])).toEqual([[NEW, 'GET'], [NEW, 'POST'], [NEW, 'GET']]);
    const [, init] = calls[1];
    expect(init.credentials).toBe('same-origin');
    const fd = init.body;
    expect(fd).toBeInstanceOf(FormData);
    expect([fd.get('title'), fd.get('body'), fd.get('kind')]).toEqual(['Menu overlaps', 'On narrow screens.', 'question']);
    expect(fd.get('page_url')).toBe(location.pathname);
    expect(fd.getAll('shot').map((f) => f.name)).toEqual(['a.png', 'b.webp', 'capture.png']);
    for (const [k, v] of Object.entries(FIELDS)) expect(fd.get(k)).toBe(v);
    expect(status(el)).toBe('Thanks! Your report is #42.');
    expect(el.querySelectorAll('.li-report-shots img').length).toBe(0);
  });

  it('sends the csrf header only when the fields reply carries one', async () => {
    replies.push(reply(200, { fields: FIELDS, csrf: 'c5' }));
    const el = await opened();
    await submit(el);
    expect(calls[1][1].headers).toEqual({ accept: 'application/json', 'x-csrf-token': 'c5' });
  });

  it('client hints refuse a 4th shot, wrong types and big files before any request', async () => {
    const el = await opened();
    pickFiles(el, [img('a.gif', 'image/gif')]);
    expect(status(el)).toBe(WORDS.bad_image);
    pickFiles(el, [img('a.png'), img('b.png'), img('c.png'), img('d.png')]);
    expect(status(el)).toBe(WORDS.too_many_shots);
    expect(el.querySelectorAll('.li-report-shots img').length).toBe(MAX);
    expect(hint(0, img('big.png', 'image/png', 4 * 1024 * 1024 + 1))).toBe('too_large');
    expect(calls.length).toBe(1);
  });

  it('server error codes show in words', async () => {
    const el = await opened();
    for (const [st, body, want] of [
      [422, { error: 'too_many_shots' }, WORDS.too_many_shots],
      [422, { error: 'too_long', field: 'title' }, WORDS.too_long],
      [413, undefined, WORDS.too_large],
      [429, { error: 'slow_down' }, WORDS.slow_down],
      [403, {}, WORDS.bot],
      [500, { error: 'store' }, 'Something went wrong (store); please try again.'],
    ]) {
      replies.push(reply(st, body));
      await submit(el);
      expect(status(el)).toBe(want);
    }
    expect(say(422, 'bad_kind')).toBe(WORDS.bad_kind);
    expect(say(0, 'offline')).toBe(WORDS.offline);
  });

  it('a refused capture leaves no shot and says so', async () => {
    gdm.mockRejectedValueOnce(new Error('NotAllowedError'));
    const el = await opened();
    [...el.querySelectorAll('button')].find((b) => b.textContent === 'Capture this page').click();
    await flush();
    expect(status(el)).toBe('No screenshot was taken.');
    expect(el.querySelectorAll('.li-report-shots img').length).toBe(0);
  });
});

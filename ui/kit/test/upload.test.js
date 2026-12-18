import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../components/Upload.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

// Mocked POST: a fake XMLHttpRequest records each request; tests drive progress/load.
let reqs = [];
class FakeXhr {
  constructor() {
    this.upload = {};
    this.headers = {};
    this.status = 0;
    this.responseText = '';
    reqs.push(this);
  }
  open(method, url) { Object.assign(this, { method, url }); }
  setRequestHeader(k, v) { this.headers[k] = v; }
  send(body) { this.body = body; }
  abort() { this.aborted = true; this.onabort?.(); }
  progress(loaded, total) { this.upload.onprogress({ lengthComputable: true, loaded, total }); }
  reply(status, body) { this.status = status; this.responseText = typeof body === 'string' ? body : JSON.stringify(body); this.onload(); }
}

beforeEach(() => {
  reqs = [];
  vi.stubGlobal('XMLHttpRequest', FakeXhr);
  let n = 0;
  vi.spyOn(URL, 'createObjectURL').mockImplementation(() => `blob:t/${++n}`);
  vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
});
afterEach(() => (cleanup(), vi.unstubAllGlobals(), vi.restoreAllMocks()));

const up = (a = '') => mount(`<li-upload action="/admin/api/media" csrf="tok" max-size="100" ${a}></li-upload>`);
const fd = (u) => $(u, 'li-file-drop');
const zone = (u) => fd(u).shadowRoot.querySelector('[role=button]');
const png = (name = 'a.png', size = 10, type = 'image/png') => new File(['x'.repeat(size)], name, { type });
const MEDIA = { key: 'media/sha256/ab/abcd', variants: [{ key: 'media/sha256/cd/cdef', width: 480 }], colour: '#334455', placeholder: 'iVBOR' };

async function dropOn(u, files, kind = 'drop') {
  const e = new Event(kind, { bubbles: true, cancelable: true });
  Object.defineProperty(e, kind === 'drop' ? 'dataTransfer' : 'clipboardData', { value: { files } });
  zone(u).dispatchEvent(e);
  await settle();
  await settle();
}
const spy = (u, type) => { const f = vi.fn(); u.addEventListener(type, f); return f; };

describe('li-upload', () => {
  it('custom zone: labelled role=button, hidden labelled native input, image accept by default', async () => {
    const u = await up();
    const z = zone(u);
    expect(z.tabIndex).toBe(0);
    expect(z.textContent.trim()).toBe('Drop an image, paste one, or press Enter to browse');
    const inp = fd(u).shadowRoot.querySelector('input[type=file]');
    expect(inp.hidden).toBe(true);
    expect(inp.getAttribute('aria-label')).toBe('Drop an image, paste one, or press Enter to browse');
    expect(inp.getAttribute('accept')).toBe('image/jpeg,image/png,image/gif,image/webp');
    const click = vi.spyOn(inp, 'click').mockImplementation(() => {});
    await key(z, 'Enter');
    expect(click).toHaveBeenCalledTimes(1);
  });

  it('drop: preview before the upload ends, progress bar, then emits the manifest key + focal', async () => {
    const u = await up();
    const done = spy(u, 'upload');
    await dropOn(u, [png()]);
    const fp = $(u, 'li-focal-point');
    expect(fp.shadowRoot.querySelector('img').getAttribute('src')).toBe('blob:t/1');
    const r = reqs[0];
    expect([r.method, r.url, r.headers['x-csrf-token']]).toEqual(['POST', '/admin/api/media', 'tok']);
    expect(r.body.get('file').name).toBe('a.png');
    const bar = $(u, '[role=progressbar]');
    expect(bar.getAttribute('aria-valuenow')).toBeNull(); // indeterminate until a progress event
    expect($(u, '[role=status]').textContent).toBe('Uploading a.png');
    r.progress(5, 10);
    await settle();
    expect(bar.getAttribute('aria-valuenow')).toBe('50');
    expect(bar.style.getPropertyValue('--li-pct')).toBe('50%');
    fp.dispatchEvent(new CustomEvent('focal', { detail: { x: 0.25, y: 0.75 }, bubbles: true, composed: true }));
    r.reply(200, MEDIA);
    await settle();
    expect(done.mock.calls[0][0].detail).toEqual({ key: MEDIA.key, focal: { x: 0.25, y: 0.75 }, media: MEDIA });
    expect($(u, '[role=progressbar]')).toBeNull();
    expect($(u, '[role=status]').textContent).toBe('Uploaded');
  });

  it('paste uploads the pasted image', async () => {
    const u = await up();
    await dropOn(u, [png('shot.png')], 'paste');
    expect(reqs).toHaveLength(1);
    expect(reqs[0].body.get('file').name).toBe('shot.png');
    expect($(u, 'li-focal-point')).not.toBeNull();
  });

  it('cancel aborts, drops the preview, revokes the object URL and announces', async () => {
    const u = await up();
    const cancelled = spy(u, 'uploadcancel');
    await dropOn(u, [png()]);
    $(u, 'li-button').shadowRoot.querySelector('button').click();
    await settle();
    expect(reqs[0].aborted).toBe(true);
    expect(cancelled).toHaveBeenCalledTimes(1);
    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:t/1');
    expect($(u, 'li-focal-point')).toBeNull();
    expect($(u, '[role=status]').textContent).toBe('Upload cancelled');
  });

  it('typed errors: too big and wrong type before any request', async () => {
    const u = await up();
    const err = spy(u, 'uploaderror');
    await dropOn(u, [png('big.png', 500)]);
    expect($(u, '[role=alert]').dataset.reason).toBe('size');
    expect($(u, '[role=alert]').textContent).toBe('That file is too large.');
    await dropOn(u, [png('x.svg', 10, 'image/svg+xml')]);
    expect($(u, '[role=alert]').dataset.reason).toBe('type');
    expect(err.mock.calls.map((c) => c[0].detail.reason)).toEqual(['size', 'type']);
    expect(reqs).toHaveLength(0);
    expect(URL.createObjectURL).not.toHaveBeenCalled();
  });

  it('typed errors from the server: 413 size, 415 type, other refusals and bad bodies = server', async () => {
    const u = await up();
    const err = spy(u, 'uploaderror');
    const done = spy(u, 'upload');
    for (const [code, body] of [[413, ''], [415, ''], [403, { error: 'csrf' }], [200, 'not json'], [200, { key: '' }]]) {
      await dropOn(u, [png()]);
      reqs.at(-1).reply(code, body);
      await settle();
    }
    expect(err.mock.calls.map((c) => [c[0].detail.reason, c[0].detail.status])).toEqual([
      ['size', 413], ['type', 415], ['server', 403], ['server', 200], ['server', 200]]);
    expect($(u, '[role=alert]').textContent).toBe('The server refused the upload.');
    expect(done).not.toHaveBeenCalled();
    await dropOn(u, [png()]);
    reqs.at(-1).onerror();
    await settle();
    expect(err.mock.calls.at(-1)[0].detail.reason).toBe('network');
  });

  it('a new file replaces an in-flight upload: old request aborted, old URL revoked', async () => {
    const u = await up();
    const done = spy(u, 'upload');
    await dropOn(u, [png('one.png')]);
    await dropOn(u, [png('two.png')]);
    expect(reqs[0].aborted).toBe(true);
    expect(URL.revokeObjectURL).toHaveBeenCalledWith('blob:t/1');
    reqs[1].reply(201, MEDIA);
    await settle();
    expect(done).toHaveBeenCalledTimes(1);
  });
});

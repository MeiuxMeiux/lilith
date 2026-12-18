// BETA-UP-03b: the upload panel against UP-03's server answers, through the shell's REAL
// admin client (CSRF + 401 StepUp -> prompt -> one retry), with a mocked fetch.
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { client } from '../../shell/src/api.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { quotaMessage } from '../src/upload.js';

afterEach(() => cleanup());
const wait = async () => {
  for (let i = 0; i < 4; i++) await settle();
};
const json = (v, status = 200, headers = {}) =>
  new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
const STEP = () => json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });
const QUOTA = () => json({ error: 'font_quota', used: 67_000_000, quota: 67_108_864 }, 507);
const OK = () => json({ family: 'Nocturne Sans', kind: 'woff2', file: '/fonts/nocturne-sans.ab.woff2', size: 64 });

/** answers: one Response factory per POST, in order. */
async function mount(answers, ask = async () => true) {
  const calls = [];
  const stepUp = vi.fn(ask);
  const fetch = async (url, init) => (calls.push({ url, init }), answers[calls.length - 1]());
  const el = document.createElement('li-font-upload');
  el.api = client({ fetch, csrf: () => 'tok', stepUp });
  document.body.append(el);
  await wait();
  const root = el.shadowRoot;
  const change = async (n, value) => (n.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } })), await wait());
  const font = new File([new Uint8Array([0x77, 0x4f, 0x46, 0x32, ...new Array(60).fill(0)])], 'face.woff2');
  root.querySelector('li-file-drop').dispatchEvent(new CustomEvent('files', { detail: { files: [font], rejected: [] } }));
  await wait();
  const [fam, note] = root.querySelectorAll('li-input');
  await change(fam, 'Nocturne Sans');
  await change(root.querySelector('li-select'), 'OFL-1.1');
  await change(note, 'SIL OFL 1.1, bundled.');
  const uploaded = vi.fn();
  el.addEventListener('uploaded', (e) => uploaded(e.detail));
  root.querySelector('li-button').click();
  await wait();
  return { el, root, calls, stepUp, uploaded, q: (s) => root.querySelector(s) };
}

describe('li-font-upload: step-up and quota (UP-03)', () => {
  it('401 step_up_required opens the step-up prompt and retries once; the retry succeeds', async () => {
    const { calls, stepUp, uploaded, q } = await mount([STEP, OK]);
    await vi.waitFor(() => expect(uploaded).toHaveBeenCalledOnce());
    expect(stepUp).toHaveBeenCalledOnce();
    expect(calls.length).toBe(2);
    expect(calls.map((c) => [c.url, c.init.method])).toEqual([['/admin/api/fonts', 'POST'], ['/admin/api/fonts', 'POST']]);
    expect(calls[1].init.headers.get('x-csrf-token')).toBe('tok');
    expect(calls[1].init.body.get('file').name).toBe('face.woff2');
    expect(uploaded.mock.calls[0][0].file).toBe('/fonts/nocturne-sans.ab.woff2');
    expect(q('[role=status]').textContent).toMatch(/Nocturne Sans uploaded/);
    expect(q('[role=alert]')).toBeNull();
  });

  it('a cancelled step-up uploads nothing more and says so', async () => {
    const { calls, uploaded, q } = await mount([STEP, OK], async () => false);
    await vi.waitFor(() => expect(q('[role=status]').textContent).toMatch(/cancelled/));
    expect(calls.length).toBe(1);
    expect(uploaded).not.toHaveBeenCalled();
  });

  it('507 font_quota shows an announced inline alert naming the quota', async () => {
    const { calls, stepUp, uploaded, q } = await mount([QUOTA]);
    await vi.waitFor(() => expect(q('[data-error=form]')).not.toBeNull());
    const alert = q('[data-error=form]');
    expect(alert.getAttribute('role')).toBe('alert');
    expect(alert.className).toBe('err');
    expect(alert.textContent).toBe(quotaMessage({ used: 67_000_000, quota: 67_108_864 }));
    expect(alert.textContent).toMatch(/quota is full \(63\.9 MiB of 64 MiB used\), so nothing was uploaded/);
    expect([calls.length, stepUp.mock.calls.length]).toEqual([1, 0]);
    expect(uploaded).not.toHaveBeenCalled();
    expect(q('[role=status]').textContent).toBe('');
  });

  it('a fresh step-up window: one POST, success path unchanged', async () => {
    const { calls, stepUp, uploaded, q } = await mount([OK]);
    await vi.waitFor(() => expect(uploaded).toHaveBeenCalledOnce());
    expect([calls.length, stepUp.mock.calls.length]).toEqual([1, 0]);
    expect(q('[role=status]').textContent).toMatch(/converts it to woff2/);
    expect(q('[role=alert]')).toBeNull();
  });
});

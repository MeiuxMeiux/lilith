// li-vault-export (BETA-SEC-V7-UI): owner-only master key export, hidden while lilithd's
// vault-export feature is off. Requests go through the shell's real admin client.
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { client } from '../../shell/src/api.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { json } from './mock.js';

const PASS = 'nocturne-night-passphrase';
const AGE = 'age-encryption.org/v1\n-> scrypt nocturne\n';
afterEach(() => (cleanup(), vi.restoreAllMocks(), localStorage.clear(), sessionStorage.clear()));
const wait = async (n = 10) => { for (let i = 0; i < n; i++) await settle(); };

function server({ role = 'owner', on = true } = {}) {
  const s = { calls: [], steppedUp: false };
  s.fetch = async (url, init = {}) => {
    const method = init.method ?? 'GET';
    s.calls.push({ url: String(url), method, headers: new Headers(init.headers), body: init.body ?? '' });
    if (url === '/admin/api/users') return role ? json({ me: { id: 'u1', role }, roles: [], users: [] }) : json({ error: 'forbidden' }, 403);
    if (url !== '/admin/api/vault/export' || method !== 'POST') return json({ error: 'not_found' }, 404);
    if (!on) return json({ error: 'vault_export_off' }, 404);
    if (!new Headers(init.headers).get('x-csrf-token')) return json({ error: 'csrf' }, 403);
    if (!s.steppedUp) return json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });
    return new Response(AGE, { status: 200, headers: { 'content-type': 'application/octet-stream' } });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne', stepUp: async () => ((s.steppedUp = true), true) });
  s.exports = () => s.calls.filter((c) => c.url === '/admin/api/vault/export' && c.headers.get('x-csrf-token'));
  return s;
}

async function mount(s) {
  const el = document.createElement('li-vault-export');
  el.api = s.api;
  el.doFetch = s.fetch;
  document.body.append(el);
  await wait();
  return el;
}
const btn = (el, label) => [...el.shadowRoot.querySelectorAll('li-button')].find((b) => b.textContent.trim() === label);
const fields = (el) => [...el.shadowRoot.querySelectorAll('li-input')].map((i) => i.shadowRoot.querySelector('input'));
async function fill(el, a, b) {
  btn(el, 'Export master key')?.click();
  await wait(4);
  const [p, c] = fields(el);
  for (const [f, v] of [[p, a], [c, b]]) (f.value = v), f.dispatchEvent(new Event('input', { bubbles: true }));
  await wait(2);
  btn(el, 'Export').click();
  await wait();
}

describe('li-vault-export', () => {
  it('feature off (404 vault_export_off): no button, no error shown, probed once', async () => {
    const s = server({ on: false });
    const el = await mount(s);
    expect(el.shadowRoot.querySelector('[data-export]')).toBeNull();
    expect(el.shadowRoot.querySelector('[role=alert], .warn')).toBeNull();
    expect(s.calls.filter((c) => c.url === '/admin/api/vault/export')).toHaveLength(1);
  });

  it('non-owner (admin, or no users.view): no button and no probe', async () => {
    for (const role of ['admin', null]) {
      const s = server({ role });
      const el = await mount(s);
      expect(el.shadowRoot.querySelector('[data-export]')).toBeNull();
      expect(s.calls.some((c) => c.url === '/admin/api/vault/export')).toBe(false);
      cleanup();
    }
  });

  it('owner, feature on: probe carries no CSRF; export posts {passphrase} with CSRF after step-up and downloads', async () => {
    const s = server();
    const url = vi.spyOn(URL, 'createObjectURL').mockReturnValue('blob:nocturne');
    vi.spyOn(URL, 'revokeObjectURL').mockImplementation(() => {});
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
    const el = await mount(s);
    expect(btn(el, 'Export master key')).toBeTruthy();
    const probe = s.calls.find((c) => c.url === '/admin/api/vault/export');
    expect(probe.headers.get('x-csrf-token')).toBeNull();
    expect(probe.body).toBe('');
    await fill(el, PASS, PASS);
    const sent = s.exports();
    expect(sent).toHaveLength(2); // StepUp 401, then exactly one retry
    for (const c of sent) {
      expect(c.headers.get('x-csrf-token')).toBe('csrf-nocturne');
      expect(JSON.parse(c.body)).toEqual({ passphrase: PASS });
      expect(c.url).not.toContain(PASS);
    }
    expect(url).toHaveBeenCalledTimes(1);
    expect(await url.mock.calls[0][0].text()).toBe(AGE);
    expect(click).toHaveBeenCalledTimes(1);
    expect(click.mock.contexts[0].download).toBe('vault-master.age');
    const dump = el.shadowRoot.innerHTML + fields(el).map((f) => f.value).join('');
    expect(dump).not.toContain(PASS);
    for (const st of [localStorage, sessionStorage]) expect(st.length).toBe(0);
  });

  it('mismatched confirm or a short passphrase: no request, fields wiped', async () => {
    const s = server();
    const el = await mount(s);
    await fill(el, PASS, `${PASS}x`);
    expect(el.shadowRoot.textContent).toContain('do not match');
    expect(fields(el).every((f) => f.value === '')).toBe(true);
    await fill(el, 'short', 'short');
    expect(el.shadowRoot.textContent).toContain('at least 12');
    expect(s.exports()).toHaveLength(0);
  });
});

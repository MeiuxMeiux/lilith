// li-agent-keys (agent keys for MCP): hidden without agents.manage; New key mints once
// through the real admin client (CSRF + step-up retry), shows the key once with Copy,
// drops it on Done; the list never carries a key; Revoke asks before the DELETE.
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { client } from '../../shell/src/api.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { json } from './mock.js';

const TOKEN = 'lat_nocturne_fixture_token';
afterEach(() => (cleanup(), vi.restoreAllMocks()));
const wait = async (n = 10) => { for (let i = 0; i < n; i++) await settle(); };

function server({ allowed = true } = {}) {
  const s = { calls: [], steppedUp: false, rows: [], done: [] };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body: init.body ?? '' });
    if (!u.startsWith('/admin/api/agents')) return json({ error: 'not_found' }, 404);
    if (!allowed) return json({ error: 'forbidden' }, 403);
    if (method === 'GET') return json({ tokens: s.rows });
    if (!new Headers(init.headers).get('x-csrf-token')) return json({ error: 'csrf' }, 403);
    if (!s.steppedUp) return json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });
    s.done.push({ method, url: u, body: init.body });
    if (method === 'POST') {
      const b = JSON.parse(init.body);
      s.rows.unshift({ id: 'k1', prefix: 'lat_noc', label: b.label, scopes: b.scopes, expires_ms: Date.now() + b.days * 864e5, revoked_ms: null });
      return json({ id: 'k1', token: TOKEN, expires_ms: s.rows[0].expires_ms }, 201);
    }
    s.rows[0].revoked_ms = Date.now();
    return new Response(null, { status: 204 });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne', stepUp: async () => ((s.steppedUp = true), true) });
  s.writes = () => s.done; // writes that passed CSRF + step-up
  return s;
}

async function mount(s) {
  const el = document.createElement('li-agent-keys');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return el;
}
const $ = (el, q) => el.shadowRoot.querySelector(q);
const act = async (el, a) => ($(el, `[data-act=${a}]`).click(), await wait());

describe('li-agent-keys', () => {
  it('no agents.manage (403): renders nothing, no error', async () => {
    const el = await mount(server({ allowed: false }));
    expect($(el, '[data-agents]')).toBeNull();
  });

  it('new key: read + edit ticked by default, publish not; mints once; key shown once', async () => {
    const s = server();
    const el = await mount(s);
    await act(el, 'agent-new');
    const ticked = [...el.shadowRoot.querySelectorAll('li-check')].filter((c) => c.checked).map((c) => c.value);
    expect(ticked).toEqual(['content.view', 'content.edit']);
    await act(el, 'agent-make');
    expect(s.writes()).toHaveLength(0);
    expect($(el, '.warn').textContent).toMatch(/Name the key/);
    const input = $(el, '[data-field=label]');
    (input.value = 'Nocturne laptop'), input.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await wait(2);
    await act(el, 'agent-make');
    expect(s.writes()).toHaveLength(1);
    expect(JSON.parse(s.writes()[0].body)).toEqual({ label: 'Nocturne laptop', scopes: ['content.view', 'content.edit'], days: 90 });
    expect($(el, '[data-agent-token] code').textContent).toBe(TOKEN);
    const write = vi.fn(async () => {});
    Object.defineProperty(navigator, 'clipboard', { value: { writeText: write }, configurable: true });
    await act(el, 'agent-copy');
    expect(write).toHaveBeenCalledWith(TOKEN);
    await act(el, 'agent-done');
    expect(el.shadowRoot.innerHTML).not.toContain(TOKEN);
    expect($(el, '[data-agent=k1]').textContent).toMatch(/Nocturne laptop.*Active/);
  });

  it('revoke asks first: cancel sends nothing, confirm sends one DELETE', async () => {
    const s = server();
    s.rows.push({ id: 'k1', prefix: 'lat_noc', label: 'Old', scopes: ['content.view'], expires_ms: Date.now() + 864e5, revoked_ms: null });
    const el = await mount(s);
    await act(el, 'agent-revoke');
    await act(el, 'agent-revoke-no');
    expect(s.writes()).toHaveLength(0);
    await act(el, 'agent-revoke');
    await act(el, 'agent-revoke-yes');
    expect(s.writes().map((c) => [c.method, c.url])).toEqual([['DELETE', '/admin/api/agents/k1']]);
    expect($(el, '[data-agent=k1]').textContent).toMatch(/Revoked/);
    expect($(el, '[data-act=agent-revoke]')).toBeNull();
  });
});

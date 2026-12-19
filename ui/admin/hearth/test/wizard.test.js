// li-admin-hearth: the Hearth wizard walks Checks -> What -> Where -> Owner key (gate token,
// existing setup ceremony, codes behind a switch) -> Plugins/Keys/Backups panels -> Done.
// Fakes only: gate, shell client, passkey creation and the panel loader. Fixture: "Nocturne".
import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { URLS } from '../../shell/src/auth.js';
import { GONE, PICKS, checks, hearth, start, tokenFromHash } from '../src/api.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';

const CODES = ['nocturne-aaaa-1111', 'nocturne-bbbb-2222'];
const OK = { ok: true, checks: [{ id: 'port', status: 'pass', detail: 'Port 8787 is free.', fix: null }] };
const wait = async (n = 10) => { for (let i = 0; i < n; i++) await settle(); };
const buf = (b) => new Uint8Array(b).buffer;
const attestation = () => ({ id: 'k', rawId: buf([1]), type: 'public-key', response: { attestationObject: buf([2]), clientDataJSON: buf([3]) } });
const BEGIN = { challenge: 'c1', options: { publicKey: { challenge: 'AQID', rp: { name: 'Nocturne' }, user: { id: 'BAU', name: 'owner', displayName: 'Nocturne Owner' }, pubKeyCredParams: [{ type: 'public-key', alg: -7 }] } } };
const root = (el) => el.shadowRoot;
const owner = (el) => root(el).querySelector('li-hearth-owner')?.shadowRoot;
const btn = (r, t) => [...r.querySelectorAll('li-button')].find((b) => b.textContent.trim() === t);
const h1 = (r) => r.querySelector('h1')?.textContent.trim();
const click = async (r, t) => (btn(r, t).click(), await wait());
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

function rig(doctor = OK) {
  const calls = [];
  const gate = { doctor: vi.fn(async () => checks(doctor)), owner: vi.fn(async () => 'nocturne-setup-token-0123456789') };
  const post = vi.fn(async (url, body) => {
    calls.push(url);
    if (url === URLS.setupBegin) return (expect(body.token).toBe('nocturne-setup-token-0123456789'), BEGIN);
    if (url === URLS.setupFinish) return { ok: true, csrf: 'tok-2' };
    if (url === URLS.recovery) return { set: 's1', codes: CODES };
    if (url === '/admin/api/starters/website') return { id: 'website', enabled: ['content'], already: [], added: ['home', 'about'] };
    throw new Error(`unexpected ${url}`);
  });
  const api = { post, get: vi.fn() };
  const loaded = [];
  const load = vi.fn(async (tag) => {
    loaded.push(tag);
    if (!customElements.get(tag)) customElements.define(tag, class extends HTMLElement {});
  });
  const creds = { create: vi.fn(async () => attestation()) };
  return { gate, api, load, creds, calls, loaded };
}

async function mount(r) {
  const el = document.createElement('li-admin-hearth');
  Object.assign(el, { gate: r.gate, api: r.api, load: r.load, creds: r.creds });
  document.body.append(el);
  await wait();
  return el;
}

describe('li-admin-hearth', () => {
  it('walks Website + Only this computer to Done', async () => {
    const r = rig();
    const el = await mount(r);
    expect(root(el).querySelector('[data-check="port"]').textContent).toContain('Port 8787 is free.');
    await click(root(el), 'Next');
    expect(h1(root(el))).toBe('What are you launching?');
    expect(root(el).querySelector('li-radio-group').value).toBe('website');
    expect(root(el).textContent).toContain('this switches on content');
    await click(root(el), 'Next');
    expect(h1(root(el))).toBe('Where will people reach it?');
    const radios = [...root(el).querySelectorAll('li-radio')];
    expect(radios.filter((x) => !x.disabled).map((x) => x.value)).toEqual(['local']);
    await click(root(el), 'Next');
    const field = owner(el).querySelector('li-input').shadowRoot.querySelector('input');
    field.value = 'Nocturne Owner';
    field.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await wait();
    await click(owner(el), 'Create passkey');
    expect(r.gate.owner).toHaveBeenCalledTimes(1);
    expect(r.calls).toEqual([URLS.setupBegin, URLS.setupFinish, URLS.recovery]);
    expect(owner(el).textContent).toContain(CODES[0]);
    expect(btn(owner(el), 'Next').disabled).toBe(true);
    owner(el).querySelector('li-switch').shadowRoot.querySelector('[role=switch]').click();
    await wait();
    await click(owner(el), 'Next');
    expect(r.calls.at(-1)).toBe('/admin/api/starters/website');
    expect(root(el).textContent).toContain('Switched on: content. 2 sample pages added');
    for (const [title, tag] of [['Turn things on', 'li-admin-plugins'], ['Your keys (optional)', 'li-admin-keys'], ['Backups', 'li-backups']]) {
      expect(h1(root(el))).toBe(title);
      const panel = root(el).querySelector(`.embed ${tag}`);
      expect(panel.api).toBe(r.api);
      await click(root(el), title.startsWith('Your keys') ? 'Next (skip is fine)' : 'Next');
    }
    expect(r.loaded).toEqual(['li-admin-plugins', 'li-admin-keys', 'li-backups']);
    expect(h1(root(el))).toBe('Your site is live');
    expect(root(el).textContent).not.toContain(CODES[0]);
  });

  it('a failed check keeps Next off', async () => {
    const r = rig({ ok: false, checks: [{ id: 'disk', status: 'fail', detail: 'Only 200 MB free.', fix: 'Free up space.' }] });
    const el = await mount(r);
    expect(root(el).querySelector('[data-check="disk"]').textContent).toContain('Free up space.');
    expect(btn(root(el), 'Next').disabled).toBe(true);
  });

  it('a closed gate says so in plain words and makes no ceremony', async () => {
    const r = rig();
    r.gate.owner = vi.fn(async () => Promise.reject(Object.assign(new Error(GONE), { kind: 'gone' })));
    const el = await mount(r);
    for (let i = 0; i < 3; i++) await click(root(el), 'Next');
    const field = owner(el).querySelector('li-input').shadowRoot.querySelector('input');
    field.value = 'Nocturne Owner';
    field.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await wait();
    await click(owner(el), 'Create passkey');
    expect(owner(el).querySelector('[role=alert]').textContent).toBe(GONE);
    expect(r.calls).toEqual([]);
    expect(r.creds.create).not.toHaveBeenCalled();
  });
});

describe('starters (HEARTH-04)', () => {
  it('picks mirror templates/starters: same ids, same plugins in order', () => {
    const list = (id) => /^plugins = \[(.*)\]$/m.exec(readFileSync(`../../../templates/starters/${id}.toml`, 'utf8'))[1];
    for (const p of PICKS) expect(list(p.id).split(',').map((x) => x.trim().replace(/"/g, '')), p.id).toEqual(p.plugins);
  });

  it('a starter this build lacks, or any failure, is a sentence and never throws', async () => {
    const no = Object.assign(new Error('Request failed (409).'), { status: 409, body: { error: 'unavailable', missing: ['funnels'] } });
    const api = (f) => ({ post: vi.fn(f) });
    expect(await start(api(async () => Promise.reject(no)), 'signups')).toContain('does not include funnels');
    expect(await start(api(async () => Promise.reject(new Error('boom'))), 'shop')).toContain('not applied (boom)');
    expect(await start(api(async () => ({ enabled: [], already: ['content'], added: ['home'] })), 'blank')).toBe('Switched on: content. 1 sample page added; change the words any time.');
  });
});

describe('gate calls', () => {
  it('send the token as a header only; 404 = gone; unknown status fails closed', async () => {
    const T = 'a'.repeat(64);
    expect(tokenFromHash(`#${T}`)).toBe(T);
    expect(tokenFromHash('#nothex')).toBe('');
    const seen = [];
    const f = async (url, init) => (seen.push([url, init.headers['x-hearth-token']]), url === '/hearth/api/doctor' ? new Response(JSON.stringify({ ok: true, checks: [{ id: 'x', status: 'odd' }] }), { status: 200 }) : new Response('', { status: 404 }));
    const g = hearth(T, f);
    expect((await g.doctor()).ok).toBe(false);
    await expect(g.owner()).rejects.toMatchObject({ kind: 'gone' });
    expect(seen).toEqual([['/hearth/api/doctor', T], ['/hearth/api/owner', T]]);
  });

  it('sources use kit controls only, no raw colors', () => {
    for (const f of ['Hearth.svelte', 'Owner.svelte', 'hearth.css']) {
      const s = readFileSync(`components/${f}`, 'utf8');
      expect(s).not.toMatch(/<(select|input|button|textarea)\b/);
      expect(s).not.toMatch(/#[0-9a-f]{3,6}\b|rgb\(|hsl\(/i);
    }
  });
});

// li-releases: renders manifests with per-target size + sha256, the current pointer and the
// rollback log; every write sends the CSRF token; a write needing step-up opens the prompt
// once and retries; cancel changes nothing; a minted code is shown once; typed refusals.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { CODE, SHA, server } from './mock.js';

const wait = async () => {
  for (let i = 0; i < 10; i++) await settle();
};
const q = (el, sel) => el.shadowRoot.querySelector(sel);
const all = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';
const click = async (el, sel) => (q(el, sel).click(), await wait());
const type = (el, sel, v) => {
  const i = q(el, sel);
  i.value = v;
  i.dispatchEvent(new Event('input', { bubbles: true }));
};
afterEach(() => cleanup());

async function mount(opts) {
  const s = server(opts);
  const el = document.createElement('li-releases');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

describe('li-releases', () => {
  it('lists manifests per channel with target size + sha256, current pointer and log', async () => {
    const { el } = await mount();
    expect(all(el, '[data-channel]').map((c) => c.dataset.channel)).toEqual(['beta', 'stable']);
    expect(text(el, '[data-channel="beta"] [data-current]')).toBe('Current: v0.2.0');
    expect(text(el, '[data-channel="stable"] [data-current]')).toBe('Nothing published yet.');
    expect(all(el, '[data-release]').map((r) => r.dataset.release)).toEqual(['v0.2.0', 'v0.1.0']);
    expect(text(el, '[data-release="v0.2.0"] [data-target="linux-x86_64"] [data-size]')).toBe('5.0 MiB');
    expect(text(el, '[data-release="v0.2.0"] [data-target="windows-x86_64"] [data-size]')).toBe('2.0 KiB');
    expect(text(el, '[data-release="v0.2.0"] [data-sha]')).toBe(SHA);
    expect(q(el, '[data-release="v0.2.0"] [data-chip="current"]')).not.toBeNull();
    expect(q(el, '[data-release="v0.2.0"] [data-act="point"]')).toBeNull();
    expect(all(el, '[data-channel="beta"] [data-history] li').length).toBe(2);
  });

  it('point back needs step-up: prompts once, retries with the CSRF token, moves the pointer', async () => {
    const { el, s } = await mount();
    await click(el, '[data-release="v0.1.0"] [data-act="point"]');
    expect(s.stepUps).toBe(1);
    expect(s.posts()).toEqual(['/admin/api/releases/point', '/admin/api/releases/point']);
    expect(s.calls.filter((c) => c.method === 'POST').every((c) => c.csrf === 'csrf-nocturne')).toBe(true);
    expect(text(el, '[data-result]')).toBe('beta now points at v0.1.0.');
    expect(text(el, '[data-channel="beta"] [data-current]')).toBe('Current: v0.1.0');
    await click(el, '[data-channel="beta"] [data-act="rollback"]');
    expect(text(el, '[data-channel="beta"] [data-current]')).toBe('Current: v0.2.0');
    expect(s.stepUps).toBe(1);
  });

  it('cancelled step-up changes nothing and says so', async () => {
    const { el, s } = await mount({ approve: false });
    await click(el, '[data-channel="beta"] [data-act="rollback"]');
    expect(s.head).toBe(2);
    expect(q(el, '[data-result]').className).toBe('err');
    expect(text(el, '[data-result]')).toMatch(/cancelled/);
  });

  it('publish sends the form; a bad version shows the typed refusal', async () => {
    const { el, s } = await mount();
    type(el, '[data-field="version"]', '1.0');
    type(el, '[data-field="path"]', 'nocturne-linux.bin');
    await click(el, '[data-act="publish"]');
    expect(text(el, '[data-result]')).toBe('The version must look like v1.2.3.');
    type(el, '[data-field="version"]', 'v0.3.0');
    await click(el, '[data-act="publish"]');
    expect(s.calls.at(-2).body).toEqual({ channel: 'beta', version: 'v0.3.0', notes: '', targets: [{ os: 'linux', arch: 'x86_64', path: 'nocturne-linux.bin' }] });
    expect(text(el, '[data-result]')).toBe('Published v0.3.0 on beta.');
    expect(text(el, '[data-channel="beta"] [data-current]')).toBe('Current: v0.3.0');
  });

  it('mint shows the code once (never stored), then revoke hides it', async () => {
    const { el } = await mount();
    type(el, '[data-field="label"]', 'Nocturne tester');
    await click(el, '[data-act="mint"]');
    expect(text(el, '[data-minted]')).toBe(CODE);
    expect(text(el, '[data-code="c0ffee01"]')).toContain('Nocturne tester');
    await click(el, '[data-act="revoke"]');
    expect(q(el, '[data-minted]')).toBeNull();
    expect(el.shadowRoot.innerHTML).not.toContain(CODE);
  });

  it('plugin off: the panel says so in plain words', async () => {
    const { el } = await mount({ off: true });
    expect(q(el, '[data-channel]')).toBeNull();
    expect(text(el, '[data-result]')).toBe('The releases plugin is off. Turn it on in Plugins first.');
  });
});

import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { FP } from './mock.js';
import { button, click, confirmStepUp, drop, mount, packs, status, wait, zip } from './helpers.js';

afterEach(cleanup);
const posts = (s) => s.calls.filter((c) => c.method === 'POST');

describe('li-admin-packs', () => {
  it('upload triggers step-up, retries once, then lists the pack with its signer fingerprint', async () => {
    const { el, s } = await mount();
    const root = packs(el);
    expect(root.querySelector('li-file-drop').accept).toBe('.zip,application/zip');
    drop(root, zip());
    await confirmStepUp(s);
    await wait();
    expect(posts(s)).toHaveLength(2);
    expect(posts(s)[0].headers.get('content-type')).toBe('application/zip');
    expect(posts(s)[1].body).toBeInstanceOf(ArrayBuffer);
    expect(status(root)).toBe('Installed Dusk 1.0.0. Signed by a trusted key.');
    const row = root.querySelector('[data-pack="nocturne-dusk"]');
    expect(row.querySelector('[data-signer] code').textContent).toBe(FP);
    expect(row.textContent).toMatch(/nocturne-dusk v1\.0\.0 · skin/);
  });

  it('a cancelled step-up uploads nothing and says so', async () => {
    const { el, s } = await mount();
    s.prompt.run = async () => false;
    const root = packs(el);
    drop(root, zip());
    await wait();
    const cancel = [...s.prompt.shadowRoot.querySelectorAll('li-button')].find((b) => /Cancel/.test(b.textContent));
    await click(cancel);
    await wait();
    expect(posts(s)).toHaveLength(1);
    expect(status(root)).toMatch(/cancelled/);
    expect(s.packs).toHaveLength(0);
  });

  const cases = [
    [{ reason: 'traversal', detail: '../../etc/x.css', signer: null }, /leave the pack folder/, '../../etc/x.css', 'Unsigned pack.'],
    [{ reason: 'script', detail: 'files/a.html: <script> tag', signer: FP }, /script code\. Packs are data only/, 'files/a.html: <script> tag', FP],
    [{ reason: 'untrusted', signer: FP }, /not signed by a key this product trusts/, '', FP],
    [{ reason: 'event_handler', detail: 'files/b.html' }, /event handler attribute/, 'files/b.html', 'Unsigned pack.'],
    [{ reason: 'brand_new_reason', detail: 'x' }, /does not know yet/, 'x', 'Unsigned pack.'],
  ];
  for (const [rejected, text, detail, signer] of cases) {
    it(`renders the typed refusal ${rejected.reason}`, async () => {
      const { el } = await mount((s) => ((s.stepped = true), (s.next = { rejected })));
      const root = packs(el);
      await drop(root, zip('bad.zip'));
      const box = root.querySelector('.refused');
      expect(box.getAttribute('role')).toBe('alert');
      expect(box.dataset.reason).toBe(rejected.reason);
      expect(box.textContent).toMatch(text);
      expect(root.querySelector('[data-detail] code')?.textContent ?? '').toBe(detail);
      const sig = root.querySelector('.refused [data-signer]');
      expect(sig.querySelector('code')?.textContent ?? sig.textContent).toBe(signer);
      expect(status(root)).toBe('bad.zip was not installed.');
    });
  }

  it('a file the drop zone refused never reaches the server', async () => {
    const { el, s } = await mount((x) => (x.stepped = true));
    const root = packs(el);
    await drop(root, null);
    expect(posts(s)).toHaveLength(0);
    expect(status(root)).toMatch(/one \.zip up to 8 MB/);
  });

  it('remove uninstalls through the endpoint', async () => {
    const { el, s } = await mount((x) => (x.stepped = true));
    const root = packs(el);
    await drop(root, zip());
    await click(button(root, 'uninstall'));
    expect(s.calls.some((c) => c.method === 'DELETE' && c.url === '/admin/api/packs/nocturne-dusk')).toBe(true);
    expect(root.querySelector('[data-pack]')).toBeNull();
    expect(status(root)).toBe('Removed Dusk.');
  });

  it('U5: the trust policy is always stated and unsigned or untrusted installs raise a banner', async () => {
    const row = (id, signer, trusted) => ({ id, name: id, version: '1.0.0', kind: 'skin', signer, trusted, state: 'active' });
    const { el, s } = await mount((x) => ((x.stepped = true), (x.packs = [row('nocturne-old', FP, true)])));
    const root = packs(el);
    expect(root.querySelector('[data-trust-policy]').textContent).toMatch(/Unsigned packs are accepted until trusted signing keys/);
    expect(root.querySelector('[data-unsigned]')).toBeNull();
    s.packs.push(row('nocturne-dawn', null, false), row('nocturne-noon', FP, false));
    await drop(root, zip()); // any refresh re-reads the list
    const banner = root.querySelector('[data-unsigned]');
    expect(banner.getAttribute('role')).toBe('note');
    expect(banner.textContent).toMatch(/^2 installed packs are not signed by a key this product trusts\./);
  });
});

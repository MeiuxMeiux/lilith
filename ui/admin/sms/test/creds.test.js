// L1-06 key status card in li-sms-setup: off / house / byo-incomplete / byo-ready answers in
// plain words, the key only as fingerprint + last four (anything else dropped), the mode
// shown read only with house unavailable, the $0 cap named as why sends are refused, a
// failed load says so, and the card makes no write.
import { afterEach, describe, expect, it } from 'vitest';
import { mount, q, qa, text } from './helpers.js';
import { creds, key } from '../src/creds.js';
import { C, server } from './mock.js';

const FP = 'a1b2c3d4e5f60718';
const BYO = { mode: 'byo', ready: false, missing: ['sender: an MG... service or a +E.164 number', 'key: sms/twilio_basic in the vault'], sender: '', key: null, cap_micros: 0 };
const READY = { mode: 'byo', ready: true, missing: [], sender: 'MG0000000000000000000000000000beef', key: { fingerprint: FP, last4: 'Q2x9' }, cap_micros: 0 };
afterEach(() => document.body.replaceChildren());

describe('sms key status card', () => {
  it('off: says texting is off; mode read only, house unavailable', async () => {
    const { el } = await mount();
    const seg = q(el, 'li-segmented[data-field="mode"]');
    expect(seg.value).toBe('off');
    expect(seg.hasAttribute('disabled')).toBe(true);
    expect(seg.options.find((o) => o.value === 'house').disabled).toBe(true);
    expect(text(el, '[data-blocker]')).toBe('Texting is off, so nothing is sent.');
    expect(text(el, '[data-key]')).toBe('not set');
  });

  it('house: unavailable on this box', async () => {
    const { el } = await mount({ creds: { mode: 'house', ready: true, missing: ['house keys are not loaded on this box (keeper)'], cap_micros: 0 } });
    expect(text(el, '[data-blocker]')).toBe('House keys are not available on this box, so nothing is sent.');
  });

  it('byo incomplete: lists exactly what is missing and links to Keys', async () => {
    const { el } = await mount({ creds: BYO });
    expect(text(el, '[data-blocker]')).toMatch(/^Before texts can go out, add: sender: /);
    expect(qa(el, '[data-missing] li').map((li) => li.textContent)).toEqual(BYO.missing);
    expect(q(el, 'a[data-act="keys"]').getAttribute('href')).toBe('#/p/keys');
  });

  it('byo ready: fingerprint + last four only; the $0 cap is why sends are refused', async () => {
    const { el, s } = await mount({ creds: READY });
    expect(text(el, '[data-key]')).toBe(`${FP} (ends Q2x9)`);
    expect(text(el, '[data-sender]')).toBe(READY.sender);
    expect(text(el, '[data-blocker]')).toMatch(/sends are refused: the sms:send spending cap is \$0/);
    expect(s.calls.filter((c) => c.method !== 'GET')).toEqual([]);
  });

  it('drops any key shape that is not fingerprint + last four', async () => {
    expect(key({ fingerprint: 'Basic QUMxMjM0OnNlY3JldA==', last4: 'cret' })).toBeNull();
    expect(key({ fingerprint: FP, last4: 'secret-value' })).toEqual({ fingerprint: FP, last4: '' });
    const s = server({ creds: { mode: 'byo', ready: true, key: { fingerprint: FP, last4: 'Q2x9', value: 'AC:tok' }, sender: 'x' } });
    expect(JSON.stringify(await creds(s.api))).not.toContain('tok');
  });

  it('a failed load says so; the wizard still shows', async () => {
    const { el } = await mount({ creds: 500 });
    expect(text(el, '[data-creds-err]')).not.toBe('');
    expect(q(el, '[data-blocker]')).toBeNull();
    expect(qa(el, '[data-step]').length).toBe(6);
  });

  it('asks the credentials route once on load', async () => {
    const s = server();
    const el = document.createElement('li-sms-setup');
    el.api = s.api;
    document.body.append(el);
    const { wait } = await import('./helpers.js');
    await wait();
    expect(s.lines().filter((l) => l === `GET ${C}`)).toHaveLength(1);
  });
});

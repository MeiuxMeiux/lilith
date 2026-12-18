import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { prefs, why } from '../src/api.js';
import { FIX } from './mock.js';
import { fire, mount, q, qa, sw } from './helpers.js';

afterEach(() => cleanup());

describe('notify data', () => {
  it('labels known kinds, keeps the known order, drops junk ids and bad digest times', () => {
    const p = prefs(FIX());
    expect(p.kinds.map((k) => k.kind)).toEqual(['booking.new', 'pickup.change', 'payment', 'digest.daily', 'progress.weekly']);
    expect(p.kinds[0].label).toBe('New bookings');
    expect(p.digest).toEqual({ time: '18:00', tz: 'America/New_York' });
    expect(prefs({ kinds: [], digest: { time: '25:00' } }).digest).toBeNull();
    expect(prefs(null)).toEqual({ kinds: [], digest: null });
  });
  it('explains a lock refusal in the server words', () => {
    expect(why({ kind: 'http', status: 409, body: { error: 'locked', why: 'Run affected.' } })).toBe('Run affected.');
  });
});

describe('li-admin-notify', () => {
  it('shows one switch per kind, on/off from the server', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-kind]')).toHaveLength(5);
    expect(sw(el, 'payment').checked).toBe(true);
    expect(sw(el, 'progress.weekly').checked).toBe(false);
  });

  it('a locked kind is a disabled switch that says why', async () => {
    const { el } = await mount();
    expect(sw(el, 'pickup.change').disabled).toBe(true);
    expect(q(el, '[data-kind="pickup.change"] [data-why]').textContent).toContain('pickup change');
  });

  it('flipping a switch PUTs the kind with the CSRF header and confirms', async () => {
    const { el, s } = await mount();
    await fire(sw(el, 'progress.weekly'), { checked: true });
    const c = s.calls.at(-1);
    expect([c.method, c.path, c.body]).toEqual(['PUT', '/p/mail/api/notify/me/kinds/progress.weekly', { on: true }]);
    expect(c.headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(sw(el, 'progress.weekly').checked).toBe(true);
    expect(q(el, '[data-result]').textContent).toBe('Weekly progress note: on.');
  });

  it('a refused change snaps back and shows the reason', async () => {
    const { el, s } = await mount();
    s.data.kinds.find((k) => k.kind === 'payment').locked = true;
    await fire(sw(el, 'payment'), { checked: false });
    expect(sw(el, 'payment').checked).toBe(true);
    expect(q(el, '[data-result]').className).toBe('err');
  });

  it('saves the digest time; the time is off while the digest is off', async () => {
    const { el, s } = await mount();
    expect(q(el, '[data-act="digest"]').disabled).toBe(true); // unchanged
    await fire(q(el, '[data-field="digest"]'), { value: '07:30' });
    q(el, '[data-act="digest"]').click();
    await fire(q(el, 'section'), {});
    expect(s.calls.at(-1).body).toEqual({ time: '07:30' });
    expect(q(el, '[data-result]').textContent).toBe('Daily digest at 07:30.');
    await fire(sw(el, 'digest.daily'), { checked: false });
    expect(q(el, '[data-field="digest"]').disabled).toBe(true);
    expect(q(el, '[data-digest-off]')).not.toBeNull();
  });

  it('a failed load says so', async () => {
    const { el } = await mount({ status: 500 });
    expect(q(el, '[data-result]').textContent).toBe('Request failed (500).');
  });
});

import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { red, state, why } from '../src/api.js';
import { FIX } from './mock.js';
import { act, fire, mount, q, qa } from './helpers.js';

afterEach(() => cleanup());
const SW = '[data-switch="booking.enabled"]';

describe('readiness data', () => {
  it('drops junk ids, blanks unsafe fix links, names the red checks a switch needs', () => {
    const st = state(FIX());
    expect(st.checks.map((c) => c.id)).toEqual(['waiver', 'runs', 'crew', 'mail']);
    expect(st.checks[1].fix).toBe('#/p/runs');
    expect(st.checks[2].fix).toBe('');
    expect(red(st.switches[0], st.checks).map((c) => c.id)).toEqual(['runs', 'crew']);
    expect(red({ needs: ['gone'] }, st.checks)[0]).toMatchObject({ id: 'gone', ok: false });
  });
  it('names the red checks in a 409', () => {
    expect(why({ kind: 'http', status: 409, body: { error: 'not_ready', red: ['runs'] } }, state(FIX()).checks)).toBe('Still not ready: Nocturne runs.');
  });
});

describe('li-admin-readiness', () => {
  it('lists every check, green or red, with reasons and safe fix-it links', async () => {
    const { el } = await mount();
    expect(q(el, '[data-count]').textContent).toBe('2 of 4 ready');
    expect(qa(el, '[data-ok="false"]').map((n) => n.dataset.check)).toEqual(['runs', 'crew']);
    expect(q(el, '[data-check="runs"] [data-fix]').getAttribute('href')).toBe('#/p/runs');
    expect(q(el, '[data-check="crew"] [data-fix]')).toBeNull();
    expect(q(el, '[data-check="waiver"] [data-fix]')).toBeNull();
  });

  it('the switch is locked while red and says why', async () => {
    const { el } = await mount();
    expect(q(el, `${SW} li-switch`).disabled).toBe(true);
    expect(q(el, `${SW} [data-why]`).textContent).toBe('Locked until these 2 are ready: Nocturne runs, Crew + ratio.');
  });

  it('turns on once green, without a passkey', async () => {
    const data = FIX();
    data.checks.forEach((c) => (c.ok = true));
    const { el, s } = await mount({ data });
    expect(q(el, `${SW} li-switch`).disabled).toBe(false);
    await fire(q(el, `${SW} li-switch`), { checked: true });
    expect(s.calls.find((c) => c.method === 'PUT').body).toEqual({ on: true });
    expect(s.asked).toBe(0);
    expect(q(el, `${SW} [data-result]`).textContent).toBe('Booking: on.');
    expect(q(el, `${SW} li-switch`).checked).toBe(true);
  });

  it('owner override: reason first, then passkey; stays listed red', async () => {
    const { el, s } = await mount();
    await act(el, 'anyway');
    await act(el, 'override');
    expect(q(el, `${SW} [data-result]`).textContent).toMatch(/at least 10/);
    await fire(q(el, '[data-field="reason"]'), { value: 'Owner preview for the crew' });
    await act(el, 'override');
    expect(s.asked).toBe(1);
    expect(s.calls.at(-2).body).toEqual({ on: true, override: true, reason: 'Owner preview for the crew' });
    expect(q(el, `${SW} li-switch`).checked).toBe(true);
    expect(q(el, `${SW} [data-red-on]`).textContent).toContain('Still not ready: Nocturne runs, Crew + ratio.');
  });

  it('a cancelled passkey or a non-owner leaves it off and says so', async () => {
    const { el, s } = await mount({ owner: false });
    await act(el, 'anyway');
    await fire(q(el, '[data-field="reason"]'), { value: 'Owner preview for the crew' });
    await act(el, 'override');
    expect(q(el, `${SW} [data-result]`).textContent).toBe('Only the owner can turn this on before every check is green.');
    expect(s.data.switches[0].on).toBe(false);
  });

  it('a failed load says so', async () => {
    const { el } = await mount({ status: 500 });
    expect(q(el, '[data-error]').textContent).toBe('Request failed (500).');
  });
});

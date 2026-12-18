import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, fire, mount, q, qa } from './helpers.js';

afterEach(() => cleanup());
const M1 = '[data-member="m1"]';
const RUNS = async (el) => fire(q(el, '[data-field="view"]'), { value: 'runs' });

describe('li-admin-crew roster', () => {
  it('lists members by name with tier chips and cert chips: red expired, amber inside 30 days', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-member]').map((n) => n.dataset.member)).toEqual(['m3', 'm1', 'm2']);
    expect(q(el, '[data-member="m2"] [data-tier]').textContent).toBe('Junior crew');
    expect(q(el, `${M1} [data-cert="cpr"]`).dataset.state).toBe('soon');
    expect(q(el, `${M1} [data-cert="cpr"]`).textContent).toBe('CPR / first aid: 12 days left');
    expect(q(el, `${M1} [data-cert="background"]`).dataset.state).toBe('ok');
    expect(q(el, '[data-member="m3"] [data-cert="cpr"]').dataset.state).toBe('expired');
    expect(q(el, '[data-member="m2"] [data-nocerts]')).not.toBeNull();
  });

  it('adds a member (name required) with the CSRF header', async () => {
    const { el, s } = await mount();
    await act(el, 'add-member');
    expect(q(el, '[data-result]').textContent).toBe('Give the member a name.');
    await fire(q(el, '[data-field="name"]'), { value: 'Dee Nox' });
    await fire(q(el, '[data-field="tier"]'), { value: 'junior' });
    await act(el, 'add-member');
    const c = s.calls.find((x) => x.method === 'POST');
    expect(c.body).toEqual({ name: 'Dee Nox', tier: 'junior', phone: '' });
    expect(c.headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-member="m5"]')).not.toBeNull();
  });

  it('adds a cert with li-select + li-date', async () => {
    const { el, s } = await mount();
    await act(el, 'add-cert', M1);
    await fire(q(el, `${M1} [data-field="kind"]`), { value: 'cpr' });
    await fire(q(el, `${M1} [data-field="expires"]`), { value: '2027-12-01' });
    await act(el, 'save-cert', M1);
    expect(s.calls.find((x) => x.method === 'POST')).toMatchObject({ path: '/p/crew/api/members/m1/certs', body: { kind: 'cpr', expires: '2027-12-01' } });
    expect(q(el, '[data-result]').textContent).toBe('Certificate added for Bo Reed.');
  });
});

describe('li-admin-crew runs', () => {
  it('shows crew per run and adults against the minimum', async () => {
    const { el } = await mount();
    await RUNS(el);
    expect(q(el, '[data-run="n1"] [data-assigned="m1"]').textContent).toContain('lead');
    expect(q(el, '[data-run="n1"] [data-adults]').textContent).toBe('1 of 2 adults');
    expect(q(el, '[data-run="n1"] [data-adults]').className).toContain('expired');
  });

  it('a member whose cert ends by the run day is blocked, with why', async () => {
    const { el } = await mount();
    await RUNS(el);
    const R = '[data-run="n1"]';
    await fire(q(el, `${R} [data-field="member"]`), { value: 'm3' });
    expect(q(el, `${R} [data-blocked]`).textContent).toBe('Not assignable: CPR / first aid ends 2026-12-01, on or before this run.');
    expect(q(el, `${R} [data-act="assign"]`).disabled).toBe(true);
  });

  it('assigns with a role; the server refusal (409) is shown', async () => {
    const { el, s } = await mount();
    await RUNS(el);
    const R = '[data-run="n2"]';
    await fire(q(el, `${R} [data-field="member"]`), { value: 'm2' });
    await fire(q(el, `${R} [data-field="role"]`), { value: 'crew' });
    await act(el, 'assign', R);
    expect(s.calls.find((x) => x.method === 'POST')).toMatchObject({ path: '/p/crew/api/runs/n2/crew', body: { member: 'm2', role: 'crew' } });
    expect(q(el, `${R} [data-assigned="m2"]`)).not.toBeNull();
    // The server is the judge: a cert it knows expired (the panel has not seen) answers 409.
    s.data.roster.members.find((m) => m.id === 'm2').certs = [{ id: 'c9', kind: 'background', expires: '2026-12-01' }];
    await fire(q(el, '[data-run="n1"] [data-field="member"]'), { value: 'm2' });
    await act(el, 'assign', '[data-run="n1"]');
    expect(q(el, '[data-result]').textContent).toBe('background expires before Nocturne run 1.');
    expect(q(el, '[data-result]').className).toBe('err');
    expect(q(el, '[data-run="n1"] [data-assigned="m2"]')).toBeNull();
  });

  it('remove never cancels: overbooked seats are flagged in the message', async () => {
    const { el, s } = await mount();
    await RUNS(el);
    await act(el, 'unassign', '[data-run="n1"]');
    expect(s.calls.find((x) => x.method === 'DELETE').path).toBe('/p/crew/api/runs/n1/crew/m1');
    expect(q(el, '[data-result]').textContent).toBe('Bo Reed removed from Nocturne run 1. 3 seats are now over capacity: flagged, nothing was cancelled.');
  });

  it('a failed load says so', async () => {
    const { el } = await mount({ status: 500 });
    expect(q(el, '[data-error]').textContent).toBe('Request failed (500).');
  });
});

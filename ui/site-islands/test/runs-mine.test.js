// "Your seats" on /me (DD-50, happy-dom): seats named by kid + trip, plain state words, Cancel
// follows the 48 h policy (refund or credit outside, credit only inside, unpaid = give back),
// a refund the server no longer offers is plain words with nothing changed.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import mine, { offer, result } from '../runs-mine.js';
import { env, RUNS } from './runs-fixture.js';

const R1 = 1767528000000, H = 3_600_000;
const seat = (id, state, paid, run = 'r1', dependent = 'k1') => ({ id, run, dependent, state, paid_cents: paid, total_cents: 12000 });
let calls, routes;
const json = (v, status = 200) => new Response(JSON.stringify(status < 300 ? env(v) : { ok: false, ...v }), { status, headers: { 'content-type': 'application/json' } });
beforeEach(() => {
  calls = [];
  routes = {
    'GET me/seats': () => json([seat('s1', 'confirmed', 12000), seat('s2', 'held', 0, 'r1', 'k2'), seat('s3', 'credited', 12000, 'r3')]),
    'GET runs': () => json(RUNS()),
    'GET me': () => new Response(JSON.stringify({ dependents: [{ id: 'k1', display_name: 'Wren' }, { id: 'k2', display_name: 'Ash' }] })), // household answers bare
    'POST seats/s1/cancel': (b) => json({ id: 's1', state: b?.want === 'credit' ? 'credited' : 'refunded', refund_cents: b?.want === 'credit' ? 0 : 12000, credit_cents: b?.want === 'credit' ? 12000 : 0 }),
    'POST seats/s2/cancel': () => json({ id: 's2', state: 'cancelled', refund_cents: 0, credit_cents: 0 }),
  };
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    const key = `${init.method || 'GET'} ${String(url).replace('/p/runs/api/', '').replace('/p/household/api/', '')}`;
    const body = init.body ? JSON.parse(init.body) : undefined;
    calls.push({ key, body });
    return (routes[key] || (() => json({ error: 'nope' }, 404)))(body);
  });
  document.body.innerHTML = '<section data-island="runs-mine" data-csrf="tok"><p>Sign in to see your seats.</p></section>';
});
const el = () => document.querySelector('[data-island="runs-mine"]');
const flush = async () => { for (let i = 0; i < 8; i++) await new Promise((r) => setTimeout(r, 0)); };
const buttons = (id) => [...el().querySelectorAll(`[data-seat="${id}"] button`)].map((b) => b.textContent);

describe('offer (the 48 h policy)', () => {
  const trip = { starts: R1 };
  it('gives a choice outside the cutoff, credit inside, release when unpaid, nothing when gone', () => {
    expect(offer(seat('a', 'confirmed', 100), trip, R1 - 49 * H)).toBe('choice');
    expect(offer(seat('a', 'confirmed', 100), trip, R1 - 48 * H)).toBe('choice');
    expect(offer(seat('a', 'confirmed', 100), trip, R1 - 47 * H)).toBe('credit');
    expect(offer(seat('a', 'held', 0), trip, R1 - 2 * H)).toBe('release');
    expect(offer(seat('a', 'credited', 100), trip, R1 - 72 * H)).toBe(null);
    expect(offer(seat('a', 'confirmed', 100), trip, R1 + H)).toBe(null);
    expect(offer(seat('a', 'confirmed', 100), trip, R1 - 30 * H, 24)).toBe('choice');
  });
  it('says what a cancel did in plain words', () => {
    expect(result({ refund_cents: 12000 })).toBe('Cancelled. $120 goes back to you.');
    expect(result({ credit_cents: 2550 })).toBe('Cancelled. $25.50 credit is on your account for the next trip.');
    expect(result({})).toBe('Cancelled. The seat went back.');
  });
});

describe('runs-mine island', () => {
  it('lists seats by kid and trip with plain words; refund or credit 72 h out', async () => {
    await mine(el(), { now: () => R1 - 72 * H });
    const text = el().textContent;
    expect(text).toContain('Your seats');
    expect(text).toContain('Wren: Trip'); // a run titled only by its day says Trip; the date follows
    expect(text).not.toContain('Sign in to see your seats.');
    expect(fetch.mock.calls.map(([u]) => String(u))).toContain('/p/household/api/me'); // runs has no /me
    expect(text).toContain('Booked');
    expect(text).toContain('Held, not paid yet');
    expect(text).toContain('Cancelled, credit added');
    expect(buttons('s1')).toEqual(['Cancel for a refund', 'Cancel for credit']);
    expect(buttons('s2')).toEqual(['Give the seat back']);
    expect(buttons('s3')).toEqual([]);
    expect(el().querySelectorAll('select, input[type=checkbox], input[type=radio]').length).toBe(0);
  });
  it('inside 48 h only credit is offered, and the cancel asks for credit', async () => {
    await mine(el(), { now: () => R1 - 10 * H });
    expect(buttons('s1')).toEqual(['Cancel for credit']);
    el().querySelector('[data-seat="s1"] button').click();
    await flush();
    expect(calls.find((c) => c.key === 'POST seats/s1/cancel').body).toEqual({ want: 'credit' });
    expect(el().querySelector('.li-hh-status').textContent).toBe('Cancelled. $120 credit is on your account for the next trip.');
    expect(buttons('s1')).toEqual([]);
  });
  it('a refund the server refuses is plain words and nothing changes', async () => {
    routes['POST seats/s1/cancel'] = () => json({ error: 'invalid' }, 422);
    await mine(el(), { now: () => R1 - 49 * H });
    el().querySelector('[data-seat="s1"] button').click();
    await flush();
    expect(el().querySelector('.li-hh-status').textContent).toContain('a refund is not offered');
    expect(buttons('s1')).toEqual(['Cancel for a refund', 'Cancel for credit']);
    expect(el().querySelector('[data-seat="s1"] button').disabled).toBe(false);
  });
  it('signed out: the refusal in plain words, no list', async () => {
    routes['GET me/seats'] = () => json({ error: 'forbidden' }, 401);
    await mine(el());
    expect(el().dataset.state).toBe('refused');
    expect(el().querySelector('.li-hh-status').textContent).toBe('Sign in to book seats.');
    expect(el().querySelector('.li-runs-mine')).toBe(null);
  });
  it('no seats: points to the trips', async () => {
    routes['GET me/seats'] = () => json([]);
    await mine(el());
    expect(el().querySelector('.li-runs-mine a').getAttribute('href')).toBe('/trips');
  });
});

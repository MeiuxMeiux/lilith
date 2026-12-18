// Booking stepper (happy-dom, Nocturne fixture on the DD-07 contract): trip -> kids -> checks
// -> extras -> promo -> pay -> done, hold countdown + expiry, each blocked requirement named,
// add-on address via custom fields, policy version sent, credit, no native controls.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import book from '../runs-book.js';
import { reset } from '../runs-seats.js';
import { env, RUNS } from './runs-fixture.js';

const DETAIL = () => ({ ...RUNS()[1], stops: [{ id: 's1', name: 'Nocturne library lot', at: 1767526200000 }],
  addons: [{ id: 'a1', name: 'Door pickup', kind: 'zone', price: 0, left: 3, zones: [{ id: 'z1', name: 'Near', price: 1500 }, { id: 'z2', name: 'Far', price: 3000 }], fields: [{ key: 'street', label: 'Street address', max: 120 }, { key: 'zip', label: 'ZIP', max: 10 }] }],
  methods: ['manual', 'stripe'], policy: { version: 3, text: 'Cancel 48 h ahead for a refund.\n\nRain checks are credit.' } });
const QUOTE = { lines: [{ label: '2 seats', amount: 20000 }, { label: 'Door pickup (Far)', amount: 3000 }], total: 23000, credit: 2500 };
let calls, routes, reqs, clock;
const raw = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
/** Served answers come enveloped like the plugin; refusals are { ok: false, error }. */
const json = (v, status = 200) => raw(status < 300 ? env(v) : { ok: false, ...v }, status);
beforeEach(() => {
  reset(); calls = []; clock = 1_000_000;
  reqs = { kids: [{ dependent: 'k1', ok: true, missing: [] }, { dependent: 'k2', ok: false, missing: [{ kind: 'waiver', doc: 'nocturne-ride', label: 'the Nocturne ride waiver' }, { kind: 'attestation', label: 'the Nocturne park membership' }] }] };
  routes = {
    'GET runs': () => json(RUNS()), 'GET runs/r1': () => json(DETAIL()),
    'GET me': () => new Response(JSON.stringify({ dependents: [{ id: 'k1', display_name: 'Wren' }, { id: 'k2', display_name: 'Ash' }], credit: 2500 })), // household answers bare
    'POST runs/r1/hold': (b) => json({ id: b.dependent === 'k1' ? 'b1' : 'b2', run: 'r1', dependent: b.dependent, state: 'held', hold_until: clock + 600_000 }),
    'POST seats/b1/cancel': () => json({ id: 'b1', state: 'cancelled' }), 'POST seats/b2/cancel': () => json({ id: 'b2', state: 'cancelled' }),
    'GET bookings/b1/requirements': () => json(reqs), 'PUT bookings/b1/extras': () => json(QUOTE),
    'POST bookings/b1/promo': (b) => (b.code === 'NOCT10' ? json({ ...QUOTE, total: 21000 }) : json({ error: 'bad_code' }, 422)),
    'POST bookings/b1/pay': () => json({ state: 'confirmed' }),
  };
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    const key = `${init.method || 'GET'} ${String(url).replace('/p/runs/api/', '').replace('/p/household/api/', '')}`;
    const body = init.body ? JSON.parse(init.body) : undefined;
    calls.push({ key, body, headers: init.headers || {} });
    return (routes[key] || (() => json({ error: 'nope' }, 404)))(body);
  });
  document.body.innerHTML = '<section data-island="runs-book" data-csrf="tok"><p>Trips are listed on the trips page.</p></section>';
});
afterEach(() => { reset(); document.body.innerHTML = ''; vi.useRealTimers(); });
const flush = async () => { for (let i = 0; i < 8; i++) await new Promise((r) => setTimeout(r, 0)); };
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const btn = (t) => $$('button').find((b) => b.textContent === t || b.getAttribute('aria-labelledby') && $(`#${b.getAttribute('aria-labelledby')}`)?.textContent === t);
const click = async (b) => { b.click(); await flush(); };
const el = () => $('[data-island]');
const mount = async (o = {}) => { const c = await book(el(), { now: () => clock, ...o }); await flush(); return c; };
const NATIVE = 'select, input[type=checkbox], input[type=radio], input[type=file], input[type=date], input[type=time], input[type=number], [style]';
const toKids = async () => { await mount(); await click($('[data-run=r1]')); };
const toChecks = async () => { await toKids(); await click(btn('Wren')); await click(btn('Ash')); await click(btn('Hold these seats')); };

describe('runs stepper', () => {
  it('trip list shows price + seats from data; full trips say so', async () => {
    await mount();
    expect(el().dataset.step).toBe('trip');
    expect($('[data-run=r2] .li-runs-price').textContent).toBe('Reg. $120, launch special $100 (save $20)');
    expect($$('.li-runs-seats').map((s) => s.textContent)).toEqual(['6 of 10 left', 'Last 2 seats', 'Full: join waitlist']);
    expect($(NATIVE)).toBeNull();
  });
  it('booking off or signed out leaves plain words', async () => {
    routes['GET runs'] = () => json({ error: 'booking_closed' }, 403);
    await mount();
    expect([el().dataset.state, $('.li-hh-status').textContent]).toEqual(['refused', 'Booking is not open yet.']);
  });
  it('holds seats, then counts down and returns to kids when the hold runs out', async () => {
    vi.useFakeTimers({ toFake: ['setInterval', 'clearInterval'] });
    await toChecks();
    expect(calls.filter((c) => c.key === 'POST runs/r1/hold').map((c) => c.body)).toEqual([{ dependent: 'k1' }, { dependent: 'k2' }]);
    expect(calls.find((c) => c.key === 'POST runs/r1/hold').headers['x-csrf-token']).toBe('tok');
    expect($('.li-runs-hold').textContent).toBe('Seats held for 10:00');
    clock += 61_000; vi.advanceTimersByTime(1000);
    expect($('.li-runs-hold').textContent).toBe('Seats held for 08:59');
    clock += 600_000; vi.advanceTimersByTime(1000); await flush();
    expect([el().dataset.step, $('.li-hh-status').textContent, $('.li-runs-hold').hidden]).toEqual(['kids', 'Your hold ran out and the seats went back. Start again.', true]);
  });
  it('a full answer on hold names the problem and updates the count', async () => {
    const first = routes['POST runs/r1/hold'];
    routes['POST runs/r1/hold'] = (b) => (b.dependent === 'k2' ? json({ error: 'full' }, 409) : first(b));
    routes['GET runs/r1'] = () => json({ ...DETAIL(), seats_left: calls.some((c) => c.key === 'POST runs/r1/hold') ? 1 : 6 });
    await toChecks();
    expect(calls.filter((c) => c.key === 'POST seats/b1/cancel')).toHaveLength(1);
    expect(el().dataset.step).toBe('kids');
    expect($('.li-hh-status').textContent).toMatch(/Those seats just went/);
    expect($('.li-runs-count').textContent).toMatch(/Last seat/);
  });
  it('each blocked requirement says exactly what is missing; sign inline; continue once green', async () => {
    await toChecks();
    expect($$('[data-kid=k2] .li-runs-missing').map((p) => p.firstChild.textContent)).toEqual(['Ash: sign the Nocturne ride waiver', 'Ash: confirm the Nocturne park membership']);
    expect($('[data-kid=k1]').dataset.state).toBe('ok');
    expect(btn('Continue').disabled).toBe(true);
    reqs.kids[1] = { dependent: 'k2', ok: true, missing: [] };
    await click(btn('Check again'));
    expect(btn('Continue').disabled).toBe(false);
  });
  it('extras: zone + address fields required, then promo, policy version + credit sent, done', async () => {
    reqs.kids[1].ok = true;
    await toChecks();
    await click(btn('Continue'));
    expect(el().dataset.step).toBe('extras');
    await click($('[data-addon=a1] [role=switch]'));
    await click(btn('Continue'));
    expect($('.li-hh-status').textContent).toBe('Pick a zone for Door pickup.');
    await click($('[data-addon=a1] .li-hh-pick'));
    await click($$('[data-addon=a1] [role=option]')[1]);
    await click(btn('Continue'));
    expect($$('[data-addon=a1] .li-hh-why').filter((w) => !w.hidden).map((w) => w.textContent)).toEqual(['Street address is needed for Door pickup.', 'ZIP is needed for Door pickup.']);
    $$('[data-addon=a1] input').forEach((i, n) => { i.value = ['1 Nocturne Way', '00000'][n]; });
    await click(btn('Continue'));
    expect(calls.find((c) => c.key === 'PUT bookings/b1/extras').body).toEqual({ addons: [{ id: 'a1', zone: 'z2', fields: { street: '1 Nocturne Way', zip: '00000' } }] });
    $('input').value = 'NOPE';
    await click(btn('Apply code'));
    expect($('.li-hh-why:not([hidden])').textContent).toBe('That promo code is not valid for this trip.');
    $('input').value = 'NOCT10';
    await click(btn('Apply code'));
    expect($$('.li-runs-quote dd').at(-1).textContent).toBe('$210');
    await click(btn('Continue'));
    expect($('.li-runs-policy').textContent).toMatch(/Rain checks are credit/);
    await click($('[data-method=manual]'));
    expect($('.li-hh-status').textContent).toBe('Accept the booking policy to finish.');
    $$('[role=switch]').forEach((s) => s.click());
    await click($('[data-method=manual]'));
    expect(calls.find((c) => c.key === 'POST bookings/b1/pay').body).toEqual({ method: 'manual', policy_version: 3, use_credit: true });
    expect([el().dataset.state, $('.li-runs-done h2').textContent]).toEqual(['done', 'You are booked!']);
    expect($(NATIVE)).toBeNull();
  });
  it('stripe redirects only to https or same-origin paths', async () => {
    reqs.kids[1].ok = true;
    const away = vi.fn();
    routes['POST bookings/b1/pay'] = () => json({ state: 'pending_payment', redirect: 'https://pay.example.test/s/1' });
    await mount({ away }); await click($('[data-run=r1]')); await click(btn('Wren')); await click(btn('Hold these seats'));
    for (const t of ['Continue', 'Continue', 'Continue']) await click(btn(t));
    $$('[role=switch]').at(-1).click();
    await click($('[data-method=stripe]'));
    expect(away).toHaveBeenCalledWith('https://pay.example.test/s/1');
  });
  it('full trip offers the waitlist instead of a hold', async () => {
    routes['GET runs/r1'] = () => json({ ...DETAIL(), seats_left: 0 });
    routes['POST runs/r1/waitlist'] = () => json('w1');
    await toKids();
    await click(btn('Wren'));
    await click(btn('Join the waitlist'));
    expect($('.li-hh-status').textContent).toBe('Your kid is on the waitlist. We will write if seats open.');
    expect(calls.filter((c) => c.key === 'POST runs/r1/waitlist').map((c) => c.body)).toEqual([{ dependent: 'k1' }]);
    expect(calls.some((c) => c.key === 'POST runs/r1/hold')).toBe(false);
  });
});

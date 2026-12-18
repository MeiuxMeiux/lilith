// Runs client + live seats + hero windows (happy-dom, Nocturne fixture in the plugin's shapes):
// price and seats lines come from data, held seats count as taken, junk rows dropped, one shared
// fetch for every island, booking off = a still hero frame.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { countdown, missingText, price, priceLabel, runs, seatsLabel } from '../runs-api.js';
import seats, { reset } from '../runs-seats.js';
import hero, { STILL } from '../runs-hero.js';
import { env, RUNS } from './runs-fixture.js';


let gets;
const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
beforeEach(() => { reset(); gets = 0; globalThis.fetch = vi.fn(async () => { gets++; return json(env(RUNS())); }); });
afterEach(() => { reset(); document.body.innerHTML = ''; vi.useRealTimers(); });

describe('runs contract', () => {
  it('price line from data: list, named promo, saving; never hard-coded', () => {
    const p = price({ list: 12000, promo: { name: 'launch special', price: 10000 } });
    expect(priceLabel(p, 'USD')).toBe('Reg. $120, launch special $100 (save $20)');
    expect(priceLabel(price({ list: 9950, promo: { name: 'early bird', price: 8000 } }), 'USD')).toBe('Reg. $99.50, early bird $80 (save $19.50)');
    expect(priceLabel(price({ list: 12000, promo: { name: 'not a deal', price: 15000 } }), 'USD')).toBe('$120');
    expect(price(null)).toEqual({ list: 0, promo: null, final: 0, save: 0 });
  });
  it('seat lines', () => {
    expect([seatsLabel(6, 10), seatsLabel(2, 10), seatsLabel(1, 10), seatsLabel(0, 10)]).toEqual(['6 of 10 left', 'Last 2 seats', 'Last seat', 'Full: join waitlist']);
  });
  it('drops junk, sorts soonest first, clamps left to seats, hold countdown mm:ss', () => {
    const s = runs([...RUNS(), { id: 'r9', capacity: 4, seats_left: 40, starts_ms: 1 }]);
    expect(s.runs.map((r) => r.id)).toEqual(['r9', 'r1', 'r2', 'r3']);
    expect(s.runs[0].left).toBe(4);
    expect(runs(null)).toEqual({ enabled: false, currency: 'USD', runs: [] });
    expect([countdown(1000 + 605_000, 1000), countdown(0, 5000)]).toEqual(['10:05', '00:00']);
    expect(missingText('Wren', { kind: 'waiver', label: 'the Nocturne ride waiver' })).toBe('Wren: sign the Nocturne ride waiver');
    expect(missingText('Wren', { kind: 'attestation' })).toBe('Wren: confirm the membership attestation');
  });
});

describe('seats island', () => {
  it('paints each trip from one shared fetch, then refreshes live', async () => {
    vi.useFakeTimers();
    document.body.innerHTML = '<span data-island="runs-seats" data-run="r1">?</span><span data-island="runs-seats" data-run="r2"></span><span data-island="runs-seats" data-run="r3"></span><span data-island="runs-seats" data-show="price"></span>';
    const els = [...document.querySelectorAll('[data-island]')];
    await Promise.all(els.map((e) => seats(e)));
    expect(els.map((e) => e.textContent)).toEqual(['6 of 10 left', 'Last 2 seats', 'Full: join waitlist', '$120']);
    expect(els.map((e) => e.dataset.state)).toEqual(['open', 'low', 'full', 'open']);
    expect(gets).toBe(1);
    globalThis.fetch = vi.fn(async () => { gets++; const v = RUNS(); v[1].seats_left = 5; return json(env(v)); });
    await vi.advanceTimersByTimeAsync(30_000);
    expect(els[0].textContent).toBe('5 of 10 left');
    expect(gets).toBe(2);
    expect(els[0].getAttribute('aria-live')).toBe('polite');
  });
  it('booking off: state off, text left as served', async () => {
    globalThis.fetch = vi.fn(async () => json({ ok: false, error: 'booking_closed' }, 403));
    document.body.innerHTML = '<span data-island="runs-seats" data-run="r1">Coming soon</span>';
    const el = document.querySelector('span');
    expect(await seats(el)).toBeNull();
    expect([el.textContent, el.dataset.state]).toEqual(['Coming soon', 'off']);
  });
});

describe('hero windows', () => {
  it('one window per seat, lit for each seat still free on the next open trip', async () => {
    document.body.innerHTML = '<div class="li-hero"><div class="li-hero-windows" data-island="runs-hero" aria-hidden="true"></div></div>';
    const el = document.querySelector('[data-island]');
    await hero(el);
    expect(el.children.length).toBe(10);
    expect(el.querySelectorAll('[data-free]').length).toBe(6);
    expect([el.dataset.state, el.dataset.label]).toEqual(['live', '6 of 10 left']);
    expect(el.querySelector('[style]')).toBeNull();
  });
  it('booking off or offline = still frame, nothing lit', async () => {
    globalThis.fetch = vi.fn(async () => { throw new Error('offline'); });
    document.body.innerHTML = '<div data-island="runs-hero"></div>';
    const el = document.querySelector('div');
    expect(await hero(el)).toBeNull();
    expect([el.children.length, el.querySelectorAll('[data-free]').length, el.dataset.state]).toEqual([STILL, 0, 'still']);
  });
});

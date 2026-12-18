// Owner overview (A1-06): the five numbers equal the report tables' own totals on fixed data,
// each number opens its report, the next five trips skip past and cancelled ones, empty states
// are plain words, and every report takes custom from/to days.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { fire, mount, q, qa, wait } from './helpers.js';
import { FIX } from './mock.js';
import { table, win } from '../src/api.js';
import { nextTrips, totals } from '../src/overview.js';

afterEach(() => cleanup());
const tile = (el, k) => q(el, `[data-tile="${k}"]`).textContent.replace(/\s+/g, ' ').trim();
const D = Date.UTC(2026, 11, 8);

describe('overview data', () => {
  it('totals are the sums of the report tables (cancelled trips left out)', () => {
    const f = FIX();
    const t = (k) => f[k].data;
    const runs = { ...t('runs'), rows: [...t('runs').rows, ['nx', '2026-12-14', 1, 4, 0, 0, 0, 0, 0, 0, 0]] };
    expect(totals({ runs, revenue: t('revenue'), balances: t('balances'), checks: t('checks'), waitlist: t('waitlist') }))
      .toEqual({ seats: 5, money: 33000, due: 6000, dueSeats: 1, checks: 0, waiting: 2 });
    // the same numbers the Money table prints
    expect(table(f.revenue).rows.map((r) => r[2])).toEqual(['$80.00', '-$50.00', '$300.00']);
  });
  it('next trips: five, soonest first, none past or cancelled, full marked', () => {
    const n = nextTrips({ ok: true, data: { runs: FIX().trips } }, D);
    expect(n.map((r) => r.id)).toEqual(['n1', 'n2', 'n3', 'n4', 'n5']);
    expect(n[1]).toMatchObject({ seats: 8, taken: 8 });
  });
  it('custom from/to days are inclusive and order-proof; week is seven days', () => {
    expect(win('custom', '2026-12-08', { from: '2026-12-10', to: '2026-12-12' })).toEqual({ from: Date.UTC(2026, 11, 10), to: Date.UTC(2026, 11, 13) });
    expect(win('custom', '2026-12-08', { from: '2026-12-12', to: '2026-12-10' }).from).toBe(Date.UTC(2026, 11, 10));
    expect(win('week', '2026-12-08')).toEqual({ from: D, to: D + 7 * 864e5 });
  });
});

describe('li-admin-reports overview', () => {
  it('opens first with five numbers and the next five trips', async () => {
    const { el, s } = await mount();
    expect(q(el, '[data-field="view"]').value).toBe('overview');
    expect(tile(el, 'seats')).toBe('5 seats filled');
    expect(tile(el, 'money')).toBe('$330.00 money in');
    expect(tile(el, 'due')).toBe('$60.00 still due on 1 seat');
    expect(tile(el, 'checks')).toBe('0 Every check is done');
    expect(tile(el, 'waiting')).toBe('2 on a waitlist');
    expect(qa(el, '[data-trip]').map((n) => n.dataset.trip)).toEqual(['n1', 'n2', 'n3', 'n4', 'n5']);
    expect(q(el, '[data-trip="n2"] [data-full]').textContent).toBe('Full');
    expect(q(el, '[data-trip="n1"] [data-full]').textContent).toBe('4 of 10');
    const r = s.calls.find((c) => c.path === '/p/runs/api/admin/reports/runs');
    expect(r.search).toBe(`?from=${D}&to=${D + 7 * 864e5}`);
  });
  it('each number opens its report', async () => {
    const { el } = await mount();
    q(el, '[data-tile="due"] li-button').click();
    await wait();
    expect(q(el, '[data-field="view"]').value).toBe('money');
    expect(qa(el, '[data-report]').map((n) => n.dataset.report)).toEqual(['revenue', 'paid', 'balances']);
  });
  it('plain words when the period is empty', async () => {
    const data = FIX();
    for (const k of ['runs', 'revenue', 'balances', 'waitlist']) data[k].data.rows = [];
    data.trips = [];
    const { el } = await mount({ data });
    expect(tile(el, 'seats')).toBe('0 No seats booked yet');
    expect(tile(el, 'due')).toBe('$0.00 Nothing is owed');
    expect(q(el, '[data-overview] [data-empty]').textContent).toMatch(/No trips coming up/);
  });
  it('custom dates show two date pickers and refetch every report with them', async () => {
    const { el, s } = await mount();
    await fire(q(el, '[data-field="view"]'), { value: 'waitlist' });
    await fire(q(el, '[data-field="range"]'), { value: 'custom' });
    await fire(q(el, 'li-date[data-field="from"]'), { value: '2026-12-10' });
    await fire(q(el, 'li-date[data-field="to"]'), { value: '2026-12-12' });
    const last = s.calls.filter((c) => /reports\/(waitlist|noshows)$/.test(c.path)).slice(-2);
    expect(last.map((c) => c.search)).toEqual(Array(2).fill(`?from=${Date.UTC(2026, 11, 10)}&to=${Date.UTC(2026, 11, 13)}`));
    expect(q(el, '[data-csv="waitlist"]').getAttribute('href')).toContain(`from=${Date.UTC(2026, 11, 10)}`);
  });
});

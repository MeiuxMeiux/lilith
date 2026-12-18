import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { fire, mount, q, qa } from './helpers.js';

afterEach(() => cleanup());
const view = (el, v) => fire(q(el, '[data-field="view"]'), { value: v });
const tbl = (el, kind) => q(el, `[data-report="${kind}"] li-table`);

describe('li-admin-reports', () => {
  it('bookings by run for the next 7 days with a server CSV link', async () => {
    const { el, s } = await mount();
    s.calls.length = 0;
    await view(el, 'runs');
    expect(s.calls[0].path).toBe('/p/runs/api/admin/reports/runs');
    expect(s.calls[0].search).toMatch(/^\?from=\d+&to=\d+$/);
    const t = tbl(el, 'runs');
    expect(t.rows[0]).toMatchObject({ run: 'n1', confirmed: '3', booked_cents: '$400.00' });
    expect(t.columns.find((c) => c.key === 'booked_cents').label).toBe('booked');
    expect(q(el, '[data-csv="runs"]').getAttribute('href')).toMatch(/^\/p\/runs\/api\/admin\/reports\/runs\.csv\?from=/);
  });
  it('money shows revenue, paid state by method and balances; empty tables say so', async () => {
    const { el } = await mount();
    await view(el, 'money');
    expect(qa(el, '[data-report]').map((n) => n.dataset.report)).toEqual(['revenue', 'paid', 'balances']);
    expect(tbl(el, 'revenue').rows.map((r) => r.cents)).toEqual(['$80.00', '-$50.00', '$300.00']);
    await view(el, 'checks');
    expect(q(el, '[data-report="checks"] [data-empty]')).not.toBeNull();
    expect(tbl(el, 'waivers').rows[0].missing).toBe('1');
  });
  it('range change refetches with the past window', async () => {
    const { el, s } = await mount();
    await view(el, 'runs');
    const n = s.calls.length;
    await fire(q(el, '[data-field="range"]'), { value: 'past' });
    expect(s.calls.length).toBe(n + 1);
    expect(s.calls.at(-1).search).not.toBe(s.calls[n - 1].search);
  });
  it('cert expiries list expired and soon certs from the roster, with a defused local CSV', async () => {
    const { el } = await mount();
    await view(el, 'certs');
    const t = tbl(el, 'certs');
    expect(t.rows.map((r) => [r.member, r.state, r.days_left])).toEqual([['Ash Vale', 'expired', '-7'], ['Bo Reed', 'soon', '12']]);
    expect(q(el, '[data-csv="certs"]').getAttribute('href')).toMatch(/^data:text\/csv/);
  });
  it('audit lists every profile view/change, filters by person, and defuses the CSV', async () => {
    const { el, s } = await mount();
    await view(el, 'audit');
    expect(s.calls.at(-1)).toMatchObject({ path: '/p/household/api/admin/access', search: '?subject=' });
    expect(tbl(el, 'audit').rows[0]).toMatchObject({ actor: 'staff1', action: 'view' });
    expect(decodeURIComponent(q(el, '[data-csv="audit"]').getAttribute('href'))).toContain(`"'+1 call"`);
    await fire(q(el, '[data-field="subject"]'), { value: 'kid:k1' });
    expect(s.calls.at(-1).search).toBe('?subject=kid%3Ak1');
  });
  it('says why when the server refuses', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-error]').textContent).toBe('You do not have access to reports.');
  });
});

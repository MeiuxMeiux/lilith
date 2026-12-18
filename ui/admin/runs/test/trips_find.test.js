import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa } from './helpers.js';
import { changes, csv, find, status } from '../src/trips_find.js';
import { runs } from '../src/api.js';

afterEach(() => { cleanup(); vi.restoreAllMocks(); });
const at = (d, h) => Date.UTC(2027, 0, d, h);
const trip = (id, d, o = {}) => ({ id, title: 'Nocturne day', template: 't1', starts: at(d, 16), ends: at(d, 20), tz: 'America/New_York', seats: 10, held: 0, booked: 0, open: true, price: { list: 12000, promo: null }, ...o });
const MORE = () => [trip('r3', 17), trip('r4', 24, { title: 'Nocturne full', booked: 10 }), trip('r5', 31, { cancelled: true, open: false }), trip('r6', 12, { title: '=HYPERLINK("x")' })];
const ids = (el) => qa(el, '[data-run]').map((r) => r.dataset.run);
const puts = (s) => s.calls.filter((c) => c.method === 'PUT');

/** Mounted with six trips in January (r1, r2 from the mock + MORE). */
async function six(fail = []) {
  const m = await mount();
  m.s.runs.push(...MORE());
  m.s.fail = fail;
  await pick(q(m.el, 'li-date[data-field=from]'), '2027-01-02');
  return m;
}

describe('trips: status, find, sort (pure)', () => {
  const list = runs({ runs: [trip('a', 3), trip('b', 5, { open: false }), trip('c', 7, { held: 4, booked: 6 }), trip('d', 9, { cancelled: true })] });
  it('status: cancelled, then full (held counts), then open or closed', () => {
    expect(list.map(status)).toEqual(['open', 'closed', 'full', 'cancelled']);
  });
  it('filters by status and words (title, template, day), sorts', () => {
    expect(find(list, '', 'closed').map((r) => r.id)).toEqual(['b']);
    expect(find(list, '2027-01-07').map((r) => r.id)).toEqual(['c']);
    expect(find(list, 'NOCTURNE', 'all', 'latest').map((r) => r.id)).toEqual(['d', 'c', 'b', 'a']);
    expect(find(list, '', 'all', 'fullest')[0].id).toBe('c');
  });
  it('a bulk change skips cancelled trips and trips already so', () => {
    expect(changes(list, ['a', 'b', 'd'], false)).toEqual(['a']);
    expect(changes(list, ['a', 'b', 'd'], true)).toEqual(['b']);
  });
  it('CSV: formula cells get a leading quote, quotes and commas are quoted', () => {
    const text = csv(runs({ runs: [trip('x', 3, { title: '=SUM(A1)', template: '+t, "two"' }), trip('y', 4, { title: '@me', open: false })] }));
    const [head, one, two] = text.split('\r\n');
    expect(head).toBe('Day,Time,Trip,Template,Status,Seats,Taken,Held,List price,Promo');
    expect(one).toBe(`2027-01-03,11:00,'=SUM(A1),"'+t, ""two""",Open,10,0,0,$120,`);
    expect(two).toMatch(/^2027-01-04,11:00,'@me,t1,Closed,/);
    expect(text.endsWith('\r\n')).toBe(true);
  });
});

describe('li-admin-runs trips: find and change many', () => {
  it('From/To reloads the range; search, status and sort narrow what is shown', async () => {
    const { el, s } = await six();
    expect(s.calls.filter((c) => c.method === 'GET').at(-1).q).toEqual({ from: '2027-01-02', to: '2027-01-31' });
    expect(ids(el)).toEqual(['r1', 'r2', 'r6', 'r3', 'r4', 'r5']);
    await pick(q(el, 'li-segmented[data-field=status]'), 'full');
    expect(ids(el)).toEqual(['r4']);
    await pick(q(el, 'li-segmented[data-field=status]'), 'closed');
    expect(ids(el)).toEqual(['r2']);
    await pick(q(el, 'li-segmented[data-field=status]'), 'all');
    await pick(q(el, 'li-input[data-field=find]'), 'early');
    expect(ids(el)).toEqual(['r1']);
    await pick(q(el, 'li-input[data-field=find]'), '');
    await pick(q(el, 'li-segmented[data-field=sort]'), 'latest');
    expect(ids(el)[0]).toBe('r5');
    await pick(q(el, 'li-input[data-field=find]'), 'zzz');
    expect(q(el, '[data-none]')).toBeTruthy();
  });
  it('select all shown + Close: one PUT per open trip, cancelled left out, a failed trip is named and stays picked', async () => {
    const { el, s } = await six(['r3']);
    q(el, 'li-check[data-field=all]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: true } }));
    await pick(q(el, 'li-segmented[data-field=sort]'), 'soonest');
    expect(q(el, 'li-button[data-act=bulk-close]').textContent).toBe('Close 5');
    await act(el, 'bulk-close');
    expect(puts(s).map((c) => c.path.split('/').pop())).toEqual(['r1', 'r6', 'r3', 'r4']);
    expect(puts(s).filter((c) => c.body).every((c) => c.body.open === false)).toBe(true);
    expect(q(el, '[role=status]').textContent).toBe('Closed 3 of 4 trips.');
    expect(qa(el, '[data-fail]').map((n) => n.dataset.fail)).toEqual(['r3']);
    expect(q(el, '[data-fail=r3]').textContent).toBe('2027-01-17 11:00 Nocturne day: That clashes with current bookings. Preview first.');
    expect(q(el, 'li-button[data-act=bulk-open]').textContent).toBe('Open 1');
  });
  it('Export CSV saves what is shown, formula cells escaped', async () => {
    const { el } = await six();
    const blobs = [];
    vi.spyOn(URL, 'createObjectURL').mockImplementation((b) => (blobs.push(b), 'blob:x'));
    vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(() => {});
    await pick(q(el, 'li-input[data-field=find]'), 'hyperlink');
    await act(el, 'export');
    const text = await blobs[0].text();
    expect(text.split('\r\n')[1]).toBe(`2027-01-12,11:00,"'=HYPERLINK(""x"")",t1,Open,10,0,0,$120,`);
    expect(text.split('\r\n').length).toBe(3);
  });
  it('no trips: the empty state offers Make a template, which opens Templates', async () => {
    const { el, s } = await mount();
    s.runs.length = 0;
    await pick(q(el, 'li-date[data-field=month]'), '2027-03-09');
    expect(s.calls.filter((c) => c.method === 'GET').at(-1).q).toEqual({ from: '2027-03-01', to: '2027-03-31' });
    await act(el, 'make', '[data-empty]');
    expect(q(el, 'li-segmented[data-field=view]').getAttribute('value') ?? q(el, 'li-segmented[data-field=view]').value).toBe('templates');
  });
});

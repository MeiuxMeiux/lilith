import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa, wait } from './helpers.js';
import { checkTemplate, dates, templates } from '../src/api.js';
import { TEMPLATES } from './mock.js';

afterEach(() => cleanup());
const writes = (s) => s.calls.filter((c) => c.method !== 'GET');
const set = (el, sel, value) => pick(q(el, sel), value);

describe('li-admin-runs trips', () => {
  it('lists the month soonest first in local time, seats taken (held counts), price from data', async () => {
    const { el, s } = await mount();
    expect(s.calls[0].q).toEqual({ from: '2027-01-01', to: '2027-01-31' });
    expect(qa(el, '[data-run]').map((r) => r.dataset.run)).toEqual(['r1', 'r2']);
    expect(q(el, '[data-run=r1] .k').textContent).toBe('2027-01-10 11:00');
    expect(q(el, '[data-run=r1]').textContent).toMatch(/Nocturne early, 4 h/);
    expect(q(el, '[data-run=r1] [data-seats]').textContent).toBe('4 of 10 taken (2 held)');
    expect(q(el, '[data-run=r1] [data-price]').textContent).toBe('Reg. $120, launch special $100');
  });
  it('open/close and per-trip seats + price override; seats never below taken', async () => {
    const { el, s } = await mount();
    await act(el, 'toggle', '[data-run=r2]');
    expect(writes(s)[0]).toMatchObject({ method: 'PUT', path: '/p/runs/api/admin/runs/r2', body: { open: true } });
    expect(writes(s)[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    await act(el, 'edit', '[data-run=r1]');
    await set(el, '[data-edit=r1] li-input[data-field=seats]', '3');
    await act(el, 'save', '[data-edit=r1]');
    expect(q(el, '[role=alert]').textContent).toBe('4 seats are already taken: seats cannot go below that.');
    await set(el, '[data-edit=r1] li-input[data-field=seats]', '8');
    await set(el, '[data-edit=r1] li-input[data-field=price]', '110');
    await act(el, 'save', '[data-edit=r1]');
    expect(writes(s)[1].body).toEqual({ seats: 8, list_cents: 11000 });
  });
  it('move: preview names affected families, then moves and tells them', async () => {
    const { el, s } = await mount();
    await act(el, 'move', '[data-run=r1]');
    expect(q(el, '[data-move=r1] li-date').getAttribute('value') ?? q(el, '[data-move=r1] li-date').value).toBe('2027-01-10');
    await set(el, '[data-move=r1] li-input[data-field=hours]', '5');
    await act(el, 'preview', '[data-move=r1]');
    expect(writes(s)[0].body).toEqual({ day: '2027-01-10', start_min: 660, block_min: 300, apply: false });
    expect(q(el, '[data-preview]').textContent).toMatch(/2 bookings are affected:.*g1.*g2/s);
    expect(q(el, '[data-act=apply]').textContent).toBe('Move and tell 2 families');
    await act(el, 'apply', '[data-move=r1]');
    expect(writes(s)[1].body).toMatchObject({ block_min: 300, apply: true });
    expect(q(el, '[role=status]').textContent).toBe('Trip moved; 2 families told.');
  });
  it('Bookings opens the trip booking board: kids, paid, checks; no missing routes', async () => {
    const { el, s } = await mount();
    await act(el, 'bookings', '[data-run=r1]');
    for (let i = 0; i < 50 && !q(el, '[data-run=r1] li-runs-board')?.shadowRoot?.querySelector('[data-seat]'); i++) await new Promise((r) => setTimeout(r, 20));
    const b = q(el, '[data-run=r1] li-runs-board');
    expect(b.run).toBe('r1');
    expect(b.shadowRoot.querySelectorAll('[data-seat]')).toHaveLength(4);
    b.shadowRoot.querySelector('[data-seat=s2] li-button[data-act=pay]').click(); await wait();
    b.shadowRoot.querySelector('[data-seat=s2] li-button[data-act=send]').click(); await wait();
    expect(s.board.calls.find((c) => c.method === 'POST')).toMatchObject({ path: '/p/runs/api/admin/seats/s2/paid', body: { amount: 5000 } });
    expect(b.shadowRoot.querySelector('[data-seat=s2] [data-paid]').dataset.paid).toBe('paid');
    expect(s.calls.filter((c) => /bookings/.test(c.path))).toEqual([]);
  });
});

describe('li-admin-runs templates', () => {
  it('template rules: any day set, any 15-min block length 1-12 h, range, skips', () => {
    const t = { title: 'Nocturne', days: [0, 3], start: '16:00', minutes: 180, from: '2027-01-01', to: '2027-01-14', skips: ['2027-01-03'], seats: '10', price: '120' };
    expect(checkTemplate(t).body).toMatchObject({ days: [0, 3], minutes: 180, seats: 10, list: 12000, on: false });
    expect(checkTemplate({ ...t, minutes: 300 }).body.minutes).toBe(300);
    expect(Object.keys(checkTemplate({ ...t, days: [], minutes: 50, to: '2026-12-01', price: 'x' }).err)).toEqual(['days', 'minutes', 'to', 'price']);
    expect(dates({ ...t })).toEqual(['2027-01-06', '2027-01-10', '2027-01-13']);
    expect(templates({ templates: [...TEMPLATES(), { id: 'no good' }] }).length).toBe(1);
  });
  it('edits with li-check days, li-time, li-date; shows trips made; bulk edit previews', async () => {
    const { el, s } = await mount();
    await set(el, 'li-segmented[data-field=view]', 'templates');
    expect(q(el, '[data-template=t1]').textContent).toMatch(/Sun 11:00, 4 h, 2027-01-03 to 2027-01-31, 1 skipped, 10 seats, \$120, off/);
    await act(el, 'edit', '[data-template=t1]');
    expect(q(el, '[data-made]').textContent).toBe('Makes 4 trips.');
    q(el, 'li-check[data-day="3"]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: true } }));
    await wait();
    await set(el, '[data-editor] li-input[data-field=hours]', '3');
    await act(el, 'save', '[data-editor]');
    expect(writes(s)[0]).toMatchObject({ method: 'PUT', path: '/p/runs/api/admin/templates/t1', body: { weekdays: [0, 3], block_min: 180, skip: ['2027-01-17'], start_min: 660 } });
    await act(el, 'bulk', '[data-template=t1]');
    await act(el, 'preview', '[data-move=t1]');
    expect(q(el, '[data-preview]').textContent).toMatch(/3 future trips change\. 1 bookings are affected/);
    await act(el, 'apply', '[data-move=t1]');
    expect(q(el, '[role=status]').textContent).toBe('3 trips changed; 1 families told.');
  });
});

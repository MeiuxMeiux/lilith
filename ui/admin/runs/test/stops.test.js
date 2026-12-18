// Pickup stops (A1-03): the default + one trip's own stop, Save off until a field changes, a
// confirm before any write (each save queues one notice per family), the server's count after,
// "Use the default again", and history with who changed what.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa, wait } from './helpers.js';
import { changed, checkStop, current, stops } from '../src/stops_api.js';

afterEach(() => cleanup());
const writes = (s) => s.calls.filter((c) => c.method !== 'GET');
const btn = (el, sel) => q(el, `li-button[data-act="${sel}"]`);
const set = (el, scope, f, v) => pick(q(el, `${scope} li-input[data-field=${f}]`), v);
/** The lazy Stops chunk loads on first use: wait until its form has read the server. */
const ready = (el, id) => vi.waitFor(() => { if (!q(el, `[data-stops=${id}] [data-current]`)) throw new Error('stops not loaded'); });
async function stopsView(opts) {
  const m = await mount(opts);
  await pick(q(m.el, 'li-segmented[data-field=view]'), 'stops');
  await ready(m.el, 'default');
  await wait();
  return m;
}

describe('stops client', () => {
  it('checks the same limits as the server and spots a real change', () => {
    expect(checkStop({ name: ' ', address: '', at: '' }).err).toEqual({ name: 'Give the stop a name.', at: 'Minutes before the start is a whole number from 0 to 600.' });
    expect(checkStop({ name: 'x'.repeat(121), address: 'é'.repeat(121), at: '601' }).err).toMatchObject({ name: expect.any(String), address: expect.any(String), at: expect.any(String) });
    expect(checkStop({ name: ' Lot ', address: ' 1 Way ', at: '15' }).body).toEqual({ name: 'Lot', address: '1 Way', at_min: 15 });
    const s = stops([{ id: 1, run: null, name: 'Lot', address: '', at_min: 30, cleared: false, by: 'u1', at_ms: 1 }, { id: 'x' }])[0];
    expect(changed({ name: 'Lot', address: '', at: '30' }, s)).toBe(false);
    expect(changed({ name: 'Lot', address: '', at: '45' }, s)).toBe(true);
    expect(current([{ ...s, cleared: true }])).toBe(null);
  });
});

describe('li-admin-runs pickup stops', () => {
  it('default stop: Save stays off until a change, then asks first and shows the queued count', async () => {
    const { el, s } = await stopsView();
    expect(q(el, '[data-stops=default] li-input[data-field=name]').value).toBe('Nocturne lot');
    expect(btn(el, 'save-stop').disabled).toBe(true);
    await set(el, '[data-stops=default]', 'at', '45');
    expect(btn(el, 'save-stop').disabled).toBe(false);
    await act(el, 'save-stop');
    expect(writes(s)).toEqual([]);
    expect(q(el, '[data-confirm]').textContent).toMatch(/future trip that uses the default gets a notice/);
    expect(q(el, '[data-confirm]').textContent).not.toMatch(/\d/);
    await act(el, 'confirm');
    expect(writes(s)).toHaveLength(1);
    expect(writes(s)[0]).toMatchObject({ method: 'PUT', path: '/p/runs/api/admin/stops', body: { name: 'Nocturne lot', address: '1 Example Way', at_min: 45 } });
    expect(q(el, '[role=status]').textContent).toBe('Saved. 3 families queued a notice across 2 trips.');
    const h = qa(el, '[data-history] li').map((l) => l.textContent);
    expect(h[0]).toMatch(/Nocturne Owner: Nocturne lot, 1 Example Way, 45 min before the start/);
    expect(h[1]).toMatch(/an admin: Nocturne lot, 1 Example Way, 30 min before the start/);
  });
  it('Back cancels without a write; a bad field never opens the confirm', async () => {
    const { el, s } = await stopsView();
    await set(el, '[data-stops=default]', 'at', '700');
    await act(el, 'save-stop');
    expect(q(el, '[data-confirm]')).toBe(null);
    await set(el, '[data-stops=default]', 'at', '20');
    await act(el, 'save-stop');
    await act(el, 'cancel');
    expect(q(el, '[data-confirm]')).toBe(null);
    expect(writes(s)).toEqual([]);
  });
  it('one trip: own stop, then "Use the default again" (body null); names fall back without users.view', async () => {
    const { el, s } = await mount({ users: false });
    await act(el, 'stop', '[data-run=r1]');
    await ready(el, 'r1');
    await wait();
    expect(q(el, '[data-stops=r1] [data-current]').textContent).toMatch(/uses the default: Nocturne lot/);
    expect(btn(el, 'use-default')).toBe(null);
    expect(btn(el, 'save-stop').disabled).toBe(true);
    await set(el, '[data-stops=r1]', 'name', 'Nocturne corner');
    await act(el, 'save-stop');
    expect(q(el, '[data-confirm]').textContent).toMatch(/Every family booked on this trip gets a notice/);
    await act(el, 'confirm');
    expect(writes(s)[0]).toMatchObject({ method: 'PUT', path: '/p/runs/api/admin/runs/r1/stop', body: { name: 'Nocturne corner', at_min: 30 } });
    expect(q(el, '[data-stops=r1] [role=status]').textContent).toBe('Saved. 2 families queued a notice.');
    expect(q(el, '[data-stops=r1] [data-history] li').textContent).toMatch(/an admin: Nocturne corner/);
    await act(el, 'use-default');
    await act(el, 'confirm');
    expect(writes(s)[1]).toMatchObject({ path: '/p/runs/api/admin/runs/r1/stop', body: null });
    expect(q(el, '[data-stops=r1] [data-history] li').textContent).toMatch(/back to the default stop/);
    expect(q(el, '[data-stops=r1] [data-current]').textContent).toMatch(/uses the default/);
  });
});

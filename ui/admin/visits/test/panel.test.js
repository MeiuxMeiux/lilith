import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa } from './helpers.js';
import { EMPTY } from './mock.js';

afterEach(() => cleanup());
const gets = (s) => s.calls.filter((c) => c.method === 'GET');
const cells = (el, t) => qa(el, `[data-table="${t}"] [data-row] .k`).map((c) => c.textContent);

describe('li-admin-visits', () => {
  it('loads the last 30 days: totals, sparkline, tables, privacy note', async () => {
    const { el, s } = await mount();
    expect(gets(s).map((c) => c.path).sort()).toEqual(['/p/visits/api/devices', '/p/visits/api/pages', '/p/visits/api/referrers', '/p/visits/api/summary']);
    expect(gets(s)[0].q).toEqual({ from: '2026-11-08', to: '2026-12-07' });
    expect(q(el, '[data-total]').textContent).toBe('121');
    expect(q(el, '[data-uniques]').textContent).toBe('69');
    expect(q(el, '[data-anon]').textContent).toMatch(/^6 of these/);
    expect(q(el, 'svg.spark path.t').getAttribute('d')).toMatch(/^M0 /);
    expect(cells(el, 'pages')).toEqual(['/', '/updates/<b>first-light</b>', '/contact']);
    expect(q(el, 'b')).toBeNull();
    expect(cells(el, 'refs')[0]).toBe('Direct or unknown');
    expect(cells(el, 'devices')).toEqual(['Phone', 'Desktop']);
    expect(q(el, '[data-privacy]').textContent).toMatch(/No cookies.*Do Not Track/s);
  });

  it('empty state: zeros, no sparkline, a plain line in each table', async () => {
    const { el } = await mount({ data: EMPTY });
    expect(q(el, '[data-total]').textContent).toBe('0');
    expect(q(el, '[data-empty]').textContent).toMatch(/No visits/);
    expect(q(el, 'svg.spark')).toBeNull();
    expect(qa(el, '[data-table] [data-empty]').length).toBe(3);
  });

  it('a preset reloads the range; Custom shows two li-date pickers and reloads on change', async () => {
    const { el, s } = await mount();
    await pick(q(el, 'li-segmented'), '7');
    expect(gets(s).at(-1).q).toEqual({ from: '2026-12-01', to: '2026-12-07' });
    await pick(q(el, 'li-segmented'), 'custom');
    expect(qa(el, '[data-range] li-date').length).toBe(2);
    await pick(q(el, 'li-date[data-field="from"]'), '2026-10-01');
    expect(gets(s).at(-1).q).toEqual({ from: '2026-10-01', to: '2026-12-07' });
    await pick(q(el, 'li-date[data-field="to"]'), '2026-09-01');
    expect(gets(s).at(-1).q).toEqual({ from: '2026-09-01', to: '2026-10-01' });
  });

  it('a 1-day range and zero uniques still draw', async () => {
    const data = { ...EMPTY, summary: { days: [{ day: '2026-12-07', n: 4, uniques: 0 }], total: 4, uniques: 0 } };
    const { el } = await mount({ data });
    await pick(q(el, 'li-segmented'), 'custom');
    await pick(q(el, 'li-date[data-field="from"]'), '2026-12-07');
    expect(q(el, '[data-uniques]').textContent).toBe('0');
    expect(q(el, 'svg.spark path.t').getAttribute('d')).toBe('M0 2H300');
    expect(q(el, 'svg.spark path.u').getAttribute('d')).toBe('M0 58H300');
  });

  it('past 200 rows a table is virtual and follows the scroll', async () => {
    const big = { rows: Array.from({ length: 500 }, (_, i) => ({ path: `/p/${i}`, n: 1000 - i })) };
    const { el } = await mount({ data: { ...EMPTY, pages: big } });
    const box = q(el, '[data-table="pages"] [role=table]');
    expect(box.getAttribute('aria-rowcount')).toBe('501');
    expect(box.hasAttribute('data-virtual')).toBe(true);
    expect(cells(el, 'pages').length).toBeLessThan(40);
    box.scrollTop = 300 * 32;
    box.dispatchEvent(new Event('scroll'));
    await new Promise((r) => setTimeout(r, 0));
    expect(cells(el, 'pages')).toContain('/p/300');
    expect(cells(el, 'pages')).not.toContain('/p/0');
  });

  it('forget: confirm dialog, step-up, retry, reload', async () => {
    const { el, s } = await mount();
    await act(el, 'forget');
    expect(q(el, 'li-modal').open).toBe(true);
    expect(q(el, 'li-date[data-field="before"]').value).toBe('2025-12-07');
    await pick(q(el, 'li-date[data-field="before"]'), '2026-01-01');
    const n = gets(s).length;
    await act(el, 'confirm');
    expect(s.asked).toBe(1);
    expect(s.forgot).toEqual(['2026-01-01']);
    expect(s.calls.filter((c) => c.method === 'POST').at(-1).headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-forget-status]').textContent).toMatch(/Forgot 3 daily rows/);
    expect(gets(s).length).toBe(n + 4);
  });

  it('forget: a cancelled passkey or an admin changes nothing and says why', async () => {
    const { el, s } = await mount({}, false);
    await act(el, 'forget');
    await act(el, 'confirm');
    expect(s.forgot).toEqual([]);
    expect(q(el, '[data-modal-err]').textContent).toMatch(/cancelled/);
    cleanup();
    const b = await mount({ owner: false, stepped: true });
    await act(b.el, 'forget');
    await act(b.el, 'confirm');
    expect(q(b.el, '[data-modal-err]').textContent).toMatch(/Only the owner/);
  });

  it('a 403 load shows no access', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-mode="denied"]')).not.toBeNull();
  });
});

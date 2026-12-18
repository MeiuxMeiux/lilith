import { describe, expect, it } from 'vitest';
import { rows, summary } from '../src/api.js';
import { clamp, days, last, pick } from '../src/range.js';
import { MAX, spark } from '../src/spark.js';
import { LIMIT, ROW, slice } from '../src/window.js';

const NOW = '2026-12-07';
const sum = (d) => summary({ days: d });
const nums = (path) => [...path.matchAll(/-?\d+(\.\d+)?/g)].map((m) => +m[0]);

describe('ranges', () => {
  it('presets count back from today, both ends included', () => {
    expect(last(7, NOW)).toEqual({ from: '2026-12-01', to: NOW });
    expect(days(last(1, NOW))).toEqual([NOW]);
    expect(days(pick('365', '', '', NOW)).length).toBe(365);
  });
  it('custom ranges are ordered, never future, at most 400 days', () => {
    expect(clamp('2026-12-05', '2026-12-01', NOW)).toEqual({ from: '2026-12-01', to: '2026-12-05' });
    expect(clamp('2026-12-01', '2027-03-01', NOW).to).toBe(NOW);
    expect(days(clamp('2020-01-01', NOW, NOW)).length).toBe(400);
    expect(clamp('nope', '', NOW)).toEqual(last(30, NOW));
    expect(clamp('2026-02-30', '2026-03-02', NOW)).toEqual({ from: '2026-03-02', to: '2026-03-02' });
  });
});

describe('summary + rows', () => {
  it('sorts days, drops junk, caps uniques at visits, sums when totals are absent', () => {
    const s = sum([{ day: '2026-12-02', n: 4, uniques: 9 }, { day: 'x', n: 5 }, { day: '2026-12-01', n: -1, uniques: 1 }]);
    expect(s.days).toEqual([{ day: '2026-12-01', n: 0, uniques: 0 }, { day: '2026-12-02', n: 4, uniques: 4 }]);
    expect([s.total, s.uniques, s.anonymous]).toEqual([4, 4, 0]);
    expect(summary(null)).toEqual({ days: [], total: 0, uniques: 0, anonymous: 0 });
  });
  it('rows rank biggest first and drop zero counts', () => {
    expect(rows({ rows: [{ path: '/b', n: 2 }, { path: '/a', n: 2 }, { path: '/c', n: 9 }, { path: '/z', n: 0 }] }, 'path').map((r) => r.key)).toEqual(['/c', '/a', '/b']);
    expect(rows({}, 'host')).toEqual([]);
  });
});

describe('sparkline', () => {
  it('empty range: flat line at the baseline, peak 0, no NaN', () => {
    const v = spark(sum([]), last(30, NOW));
    expect(v.top).toBe(0);
    expect(v.total).not.toMatch(/NaN|Infinity/);
    expect(new Set(nums(v.total).filter((_, i) => i % 2))).toEqual(new Set([58]));
  });
  it('one day: a level line across the width', () => {
    const v = spark(sum([{ day: NOW, n: 5, uniques: 2 }]), last(1, NOW));
    expect(v.total).toBe('M0 2H300');
    expect(v.uniques).toBe('M0 35.6H300');
    expect(v.points).toBe(1);
  });
  it('400 days fold into at most MAX points and keep the sum', () => {
    const r = clamp('2025-01-01', NOW, NOW);
    const d = days(r).map((day, i) => ({ day, n: (i % 7) + 1, uniques: 1 }));
    const v = spark(sum(d), r);
    expect(v.points).toBeLessThanOrEqual(MAX);
    expect(v.per).toBe(4);
    expect(v.total.split(/[ML]/).filter(Boolean).length).toBe(v.points);
    expect(v.total).not.toMatch(/NaN/);
  });
  it('zero uniques: the uniques line lies on the baseline, totals still drawn', () => {
    const v = spark(sum([{ day: '2026-12-06', n: 3, uniques: 0 }, { day: NOW, n: 6, uniques: 0 }]), last(2, NOW));
    expect(v.uniques).toBe('M0 58L300 58');
    expect(v.total).toBe('M0 30L300 2');
  });
});

describe('virtual window', () => {
  it('renders everything up to LIMIT rows', () => {
    expect(slice(LIMIT, 5000)).toEqual({ start: 0, end: LIMIT, before: 0, after: 0 });
  });
  it('past LIMIT renders the rows in view plus overscan, spacers keep the height', () => {
    const w = slice(1000, 100 * ROW);
    expect([w.start, w.end]).toEqual([94, 118]);
    expect(w.before + (w.end - w.start) * ROW + w.after).toBe(1000 * ROW);
    expect(slice(1000, 1e9).end).toBe(1000);
  });
});

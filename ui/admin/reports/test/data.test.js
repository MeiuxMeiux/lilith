import { describe, expect, it } from 'vitest';
import { csvUrl, money, table, win } from '../src/api.js';
import { cell, csv, href } from '../src/csv.js';

describe('reports data', () => {
  it('formats cents as dollars and leaves junk blank', () => {
    expect([money(12000), money(-500), money(0), money('x'), money(1.5)]).toEqual(['$120.00', '-$5.00', '$0.00', '', '']);
  });
  it('cleans a server table: money columns formatted, bad cols dropped, objects blanked', () => {
    const t = table({ ok: true, data: { cols: ['run', 'paid_cents', 'Bad Col!'], rows: [['n1', 4000, 'x', 'extra'], 'junk', [{ a: 1 }, null]] } });
    expect(t.cols).toEqual(['run', 'paid_cents']);
    expect(t.rows).toEqual([['n1', '$40.00'], ['', '']]);
  });
  it('windows run dates from the ISO day', () => {
    const t = Date.parse('2026-12-08T00:00:00Z');
    expect(win('next', '2026-12-08')).toEqual({ from: t, to: t + 90 * 864e5 });
    expect(win('past', '2026-12-08').from).toBe(t - 30 * 864e5);
    expect(win('all', '2026-12-08')).toEqual({ from: 0, to: Number.MAX_SAFE_INTEGER });
    expect(csvUrl('runs', 'next', '2026-12-08')).toBe(`/p/runs/api/admin/reports/runs.csv?from=${t}&to=${t + 90 * 864e5}`);
  });
  it('CSV quotes every cell and defuses = + - @ tab CR', () => {
    expect(['=1+1', '+1', '-1', '@SUM(A1)', '\tx', '\rx'].map(cell)).toEqual(['"\'=1+1"', '"\'+1"', '"\'-1"', '"\'@SUM(A1)"', '"\'\tx"', '"\'\rx"']);
    expect(cell('say "hi"')).toBe('"say ""hi"""');
    expect(cell(null)).toBe('""');
    expect(csv({ cols: ['a', 'b'], rows: [['1', '=x']] })).toBe('"a","b"\n"1","\'=x"\n');
    expect(decodeURIComponent(href({ cols: ['a'], rows: [] }).split(',')[1])).toBe('"a"\n');
  });
});

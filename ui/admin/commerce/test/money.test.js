import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { money, sum } from '../src/money.js';

describe('money', () => {
  it('formats integer cents with separators, never a float', () => {
    expect(money(0)).toBe('$0.00');
    expect(money(5)).toBe('$0.05');
    expect(money(123405)).toBe('$1,234.05');
    expect(money(-250)).toBe('-$2.50');
    expect(money(900719925474099)).toBe('$9,007,199,254,740.99');
    expect(money(1.5)).toBe('—');
    expect(money('100')).toBe('—');
    expect(sum([100, 2.5, 'x', 5])).toBe(105);
  });

  it('src never parses money as a float', () => {
    for (const f of ['money.js', 'model.js', 'api.js']) {
      expect(readFileSync(new URL("../src/" + f, import.meta.url), "utf8")).not.toMatch(/parseFloat|toFixed/);
    }
  });
});

// Model tests: ledger reconciliation (cents exact, integer math), threshold badges,
// deterministic forecast on a fixed clock, CI report validation.
import { describe, expect, it } from 'vitest';
import fx from './fixtures/costs.json';
import { badge, cents, dollars, level, percent } from '../src/money.js';
import { caps, totals } from '../src/ledger.js';
import { bounds, elapsed, forecast } from '../src/forecast.js';
import { parseCiReport } from '../src/ci.js';
import { meters } from '../src/model.js';

const NOV16 = Date.UTC(2026, 10, 16);

describe('ledger totals reconcile with the fixture', () => {
  const t = totals(fx.entries, fx.caps, '2026-11');
  const by = Object.fromEntries(t.scopes.map((s) => [s.scope, s]));

  it('counts held + committed in the month only; released, expired and October cost nothing', () => {
    expect(by['ai.images']).toMatchObject({ micros: 3_734_568, cents: 373, units: 3, calls: 3, cap: 4_000_000 });
    expect(by['ai.text']).toMatchObject({ micros: 100_000, cents: 10, units: 1203, calls: 2, cap: 1_000_000 });
    expect(by['mail.send']).toMatchObject({ micros: 500_000, cents: 50, units: 500, calls: 2, cap: 1_000_000 });
    expect(by['storage.r2']).toMatchObject({ micros: 9_999, cents: 0, cap: 0 });
  });

  it('kinds and the grand total sum micros first, then round down to cents once', () => {
    expect(t.kinds.ai).toMatchObject({ micros: 3_834_568, cents: 383, cap: 5_000_000 });
    expect(t.kinds.mail).toMatchObject({ micros: 500_000, cents: 50, units: 500 });
    expect(t.micros).toBe(4_344_567);
    expect(t.cents).toBe(434);
    expect(t.micros).toBe(t.scopes.reduce((a, s) => a + s.micros, 0));
    expect(dollars(t.cents)).toBe('$4.34');
  });

  it('the month cap is the latest month row per scope; day rows and old rows are ignored', () => {
    expect(caps(fx.caps)).toEqual({ 'ai.images': 4_000_000, 'ai.text': 1_000_000, 'mail.send': 1_000_000 });
  });

  it('stays exact past 2^53 intermediate products', () => {
    expect(percent(Number.MAX_SAFE_INTEGER, Number.MAX_SAFE_INTEGER)).toBe(100);
    expect(cents(Number.MAX_SAFE_INTEGER)).toBe(900_719_925_474);
  });
});

describe('threshold badges', () => {
  it.each([
    [69, 0, 'ok'],
    [70, 70, 'notice'],
    [89, 70, 'notice'],
    [90, 90, 'warn'],
    [99, 90, 'warn'],
    [100, 100, 'over'],
    [130, 100, 'over'],
  ])('%i%% -> level %i (%s)', (pct, lvl, state) => {
    expect(level(pct * 10_000, 1_000_000)).toBe(lvl);
    expect(badge(pct * 10_000, 1_000_000).state).toBe(state);
  });

  it('just under a threshold does not round up', () => {
    expect(level(699_999, 1_000_000)).toBe(0);
    expect(level(899_999, 1_000_000)).toBe(70);
    expect(level(999_999, 1_000_000)).toBe(90);
  });

  it('a $0 cap: nothing used is ok, anything used is over', () => {
    expect(badge(0, 0).state).toBe('ok');
    expect(badge(1, 0).state).toBe('over');
  });
});

describe('forecast on a fixed clock', () => {
  it('extends the line to month end (15 of 30 days gone doubles)', () => {
    expect(bounds('2026-11')).toEqual({ start: Date.UTC(2026, 10, 1), end: Date.UTC(2026, 11, 1) });
    expect(forecast(3_834_568, NOV16, '2026-11')).toBe(7_669_136);
    expect(forecast(3_834_568, NOV16, '2026-11')).toBe(forecast(3_834_568, NOV16, '2026-11'));
    expect(elapsed(NOV16, '2026-11')).toBe(50);
  });

  it('floors, and returns use as-is outside the month', () => {
    expect(forecast(10, Date.UTC(2026, 10, 4), '2026-11')).toBe(100);
    expect(forecast(1, Date.UTC(2026, 10, 1) + 7 * 3_600_000, '2026-11')).toBe(102);
    expect(forecast(5, Date.UTC(2026, 11, 2), '2026-11')).toBe(5);
    expect(forecast(5, Date.UTC(2026, 9, 2), '2026-11')).toBe(5);
  });

  it('meters carry forecast badges from the same clock', () => {
    const doc = { month: '2026-11', now: NOV16, totals: totals(fx.entries, fx.caps, '2026-11'), storage: { a: 900_000, b: 10_000_000 }, free: { mail: 3000, a: 1_000_000, b: 10_000_000 } };
    const m = Object.fromEntries(meters(doc).map((x) => [x.id, x]));
    expect([m.ai.badge.level, m.ai.ahead.level, m.ai.forecast]).toEqual([70, 100, 7_669_136]);
    expect([m.mail.used, m.mail.limit, m.mail.badge.level]).toEqual([500, 3000, 0]);
    expect([m['storage-a'].badge.level, m['storage-b'].badge.level]).toEqual([90, 100]);
    expect(m.ci).toBeUndefined();
  });
});

describe('pasted CI report', () => {
  const ok = { period: '2026-11', minutes_used: 15, minutes_included: 2000, runs: [{ id: 'a', minutes: 10 }, { id: 'b', minutes: 5 }] };

  it('accepts a valid report', () => {
    expect(parseCiReport(JSON.stringify(ok))).toEqual({ period: '2026-11', used: 15, included: 2000, runs: ok.runs });
  });

  it.each([
    ['', /Paste a CI report first/],
    ['{"period": "2026-11",', /not valid JSON/],
    ['[1,2]', /one JSON object/],
    ['{"period":"Nov","minutes_used":1,"minutes_included":1}', /"period" as a month/],
    ['{"period":"2026-11","minutes_used":1.5,"minutes_included":1}', /"minutes_used" as a whole number/],
    ['{"period":"2026-11","minutes_used":1,"minutes_included":-1}', /"minutes_included" as a whole number/],
    ['{"period":"2026-11","minutes_used":1,"minutes_included":1,"runs":{}}', /must be a list/],
    [JSON.stringify({ ...ok, minutes_used: 16 }), /add up to 15 minutes but "minutes_used" says 16/],
    ['x'.repeat(70_000), /over 64 KB/],
  ])('rejects %#: clear error', (text, msg) => {
    expect(() => parseCiReport(text)).toThrow(msg);
  });
});

// Ledger rollups that mirror lilith-ledger's own sums (caps.rs `spent_in`): an entry counts
// toward a month when its `month` matches and its status is `held` or `committed`;
// `released` and `expired` rows are kept for history but cost nothing. A scope's month cap
// is its latest `ledger_caps` row (highest seq); no row means a $0 cap. Scopes group into
// kinds by their first dotted segment (ai.images -> ai). All sums are BigInt micro-dollars.
import { cents, count } from './money.js';

export const KINDS = ['ai', 'mail', 'storage', 'other'];
const LIVE = new Set(['held', 'committed']);
const SCOPE = /^[a-z][a-z0-9_.-]{0,63}$/;

export const kindOf = (scope) => {
  const k = String(scope).split('.')[0];
  return KINDS.includes(k) ? k : 'other';
};

/** Entries that cost money in `month`, with bad rows dropped. */
export const live = (entries, month) =>
  (Array.isArray(entries) ? entries : []).filter(
    (e) => e && SCOPE.test(e.scope ?? '') && e.month === month && LIVE.has(e.status),
  );

/** Latest month cap per scope: `{ scope: micros }`. */
export function caps(rows) {
  const best = new Map();
  for (const r of Array.isArray(rows) ? rows : []) {
    if (r?.period !== 'month' || !SCOPE.test(r.scope ?? '') || !Number.isSafeInteger(r.seq)) continue;
    if (!best.has(r.scope) || best.get(r.scope).seq < r.seq) best.set(r.scope, r);
  }
  return Object.fromEntries([...best].map(([s, r]) => [s, count(r.cap_micros)]));
}

/**
 * Per-scope and per-kind totals for `month`:
 * `{ scopes: [{scope, kind, micros, cents, units, calls, cap}], kinds: {ai: {...}}, micros, cents }`.
 * `micros` values are Numbers when safe; the BigInt sums guard against overflow.
 */
export function totals(entries, capRows, month) {
  const cap = caps(capRows);
  const by = new Map();
  for (const e of live(entries, month)) {
    const s = by.get(e.scope) ?? { scope: e.scope, kind: kindOf(e.scope), m: 0n, units: 0n, calls: 0 };
    s.m += BigInt(count(e.micros));
    s.units += BigInt(count(e.units));
    s.calls += 1;
    by.set(e.scope, s);
  }
  for (const s of Object.keys(cap)) if (!by.has(s)) by.set(s, { scope: s, kind: kindOf(s), m: 0n, units: 0n, calls: 0 });
  const kinds = Object.fromEntries(KINDS.map((k) => [k, { m: 0n, units: 0n, cap: 0n, calls: 0 }]));
  let all = 0n;
  const scopes = [...by.values()]
    .sort((a, b) => (a.scope < b.scope ? -1 : 1))
    .map((s) => {
      const k = kinds[s.kind];
      k.m += s.m;
      k.units += s.units;
      k.cap += BigInt(cap[s.scope] ?? 0);
      k.calls += s.calls;
      all += s.m;
      return { scope: s.scope, kind: s.kind, micros: Number(s.m), cents: cents(Number(s.m)), units: Number(s.units), calls: s.calls, cap: cap[s.scope] ?? 0 };
    });
  const out = (k) => ({ micros: Number(k.m), cents: cents(Number(k.m)), units: Number(k.units), cap: Number(k.cap), calls: k.calls });
  return {
    scopes,
    kinds: Object.fromEntries(KINDS.map((k) => [k, out(kinds[k])])),
    micros: Number(all),
    cents: cents(Number(all)),
  };
}

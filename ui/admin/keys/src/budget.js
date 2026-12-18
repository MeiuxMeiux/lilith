// Budget caps (K1-08 ledger shapes): money is integer micro-dollars; the month cap per
// scope is the latest ledger_caps row, and no row means a $0 cap (every paid call is
// refused). Lowering is open to the panel; raising is owner-only and the server answers
// it with a StepUp 401, which the shell's admin client turns into the passkey prompt and
// one retry. This module never raises a cap by itself and never assumes a default above 0.

export const BUDGETS = '/admin/api/budgets';
export const capUrl = (scope) => `${BUDGETS}/${encodeURIComponent(scope)}`;
const SCOPE = /^[a-z][a-z0-9_.-]{0,63}$/;
const micros = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);

/** Server row -> {scope, provider, cap, spent} (micro-dollars, missing cap = 0). */
export function row(r) {
  if (typeof r?.scope !== 'string' || !SCOPE.test(r.scope)) return null;
  return {
    scope: r.scope,
    provider: String(r.provider ?? r.scope.split('.').pop()),
    cap: micros(r.cap_micros),
    spent: micros(r.spent_micros),
  };
}

export async function budgets(api) {
  const d = await api.get(BUDGETS);
  const rows = (Array.isArray(d?.scopes) ? d.scopes : []).map(row).filter(Boolean);
  return { month: typeof d?.month === 'string' ? d.month : '', rows };
}

/** 1234567 -> "$1.23" (cents, rounded down: never overstate headroom). */
export function dollars(u) {
  const c = Math.floor(micros(u) / 10_000);
  return `$${Math.floor(c / 100)}.${String(c % 100).padStart(2, '0')}`;
}

/** "12" / "12.5" / "12.50" -> micro-dollars, or null when not a plain amount. */
export function parseDollars(s) {
  const m = /^\s*\$?(\d{1,7})(?:\.(\d{1,2}))?\s*$/.exec(String(s ?? ''));
  if (!m) return null;
  return Number(m[1]) * 1_000_000 + Number((m[2] ?? '').padEnd(2, '0')) * 10_000;
}

/** 'raise' | 'lower' | 'same' for a cap change. */
export const direction = (from, to) => (to > from ? 'raise' : to < from ? 'lower' : 'same');

/** PUT the new month cap; the admin client handles step-up + retry for a raise. */
export async function setCap(api, scope, cap) {
  const r = await api.put(capUrl(scope), { period: 'month', cap_micros: cap });
  return row(r) ?? null;
}

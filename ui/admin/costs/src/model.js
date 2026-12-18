// Costs endpoint (served by the kernel; mocked in tests) and the meters the screen draws.
// GET /admin/api/costs ->
//   { month: "2026-11", now_ms, entries: [ledger_entries rows], caps: [ledger_caps rows],
//     storage: { class_a, class_b, puts, gets, heads, deletes, signs },   // S5-01 OpCounts, this month
//     free_tier: { mail_messages, storage_class_a, storage_class_b } }
// Read only: caps are set in the Keys & budgets panel, never here.
import { badge, count } from './money.js';
import { forecast, MONTH, monthOf } from './forecast.js';
import { totals } from './ledger.js';

export const COSTS = '/admin/api/costs';
export const KEYS_HREF = '#/p/keys';

/** Load and normalize the costs document. `now` (ms) overrides the server clock. */
export async function load(api, now) {
  if (!api?.get) throw new Error('The admin connection is not ready, so costs cannot load.');
  const d = (await api.get(COSTS)) ?? {};
  const clock = Number.isSafeInteger(now) ? now : Number.isSafeInteger(d.now_ms) ? d.now_ms : Date.now();
  const month = MONTH.test(d.month ?? '') ? d.month : monthOf(clock);
  const s = d.storage ?? {};
  const f = d.free_tier ?? {};
  return {
    month,
    now: clock,
    totals: totals(d.entries, d.caps, month),
    storage: { a: count(s.class_a), b: count(s.class_b) },
    free: { mail: count(f.mail_messages), a: count(f.storage_class_a), b: count(f.storage_class_b) },
  };
}

function meter(id, label, unit, used, limit, now, month, extra = {}) {
  const next = forecast(used, now, month);
  return { id, label, unit, used, limit, forecast: next, badge: badge(used, limit), ahead: badge(next, limit), ...extra };
}

/** Meters for the dashboard, in screen order. `ci` is a parsed CI report or null. */
export function meters(doc, ci = null) {
  const { month, now, totals: t } = doc;
  const out = [
    meter('ai', 'AI spend', 'usd', t.kinds.ai.micros, t.kinds.ai.cap, now, month, { budget: true }),
    meter('mail-spend', 'Mail spend', 'usd', t.kinds.mail.micros, t.kinds.mail.cap, now, month, { budget: true }),
    meter('mail', 'Mail volume', 'count', t.kinds.mail.units, doc.free.mail, now, month, { of: 'free tier', noun: 'messages' }),
    meter('storage-a', 'Storage ops, class A (writes)', 'count', doc.storage.a, doc.free.a, now, month, { of: 'free tier', noun: 'ops' }),
    meter('storage-b', 'Storage ops, class B (reads)', 'count', doc.storage.b, doc.free.b, now, month, { of: 'free tier', noun: 'ops' }),
  ];
  if (ci) out.push(meter('ci', `CI minutes (${ci.period})`, 'count', ci.used, ci.included, now, ci.period, { of: 'included', noun: 'minutes' }));
  return out;
}

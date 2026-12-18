// View models over shaped orders (src/api.js): days are UTC, money stays integer cents.
import { sum } from './money.js';

/** "YYYY-MM-DD" (UTC) of a millisecond timestamp. */
export const dayOf = (ms) => new Date(ms).toISOString().slice(0, 10);

/** Orders created on the same UTC day as `now`. */
export const today = (orders, now) => orders.filter((o) => dayOf(o.created_ms) === dayOf(now));

/** Payments taken (captured or later) per UTC day, newest day first, refunds netted out. */
export function byDay(payments, refunds) {
  const days = new Map();
  const at = (d) => days.get(d) ?? days.set(d, { day: d, count: 0, paid: [], refunded: [] }).get(d);
  for (const o of payments) {
    if (!['captured', 'partially_refunded', 'refunded'].includes(o.pay)) continue;
    const d = at(dayOf(o.created_ms));
    d.count += 1;
    d.paid.push(o.total_cents);
  }
  for (const r of refunds) at(dayOf(r.at_ms)).refunded.push(r.total_cents);
  return [...days.values()]
    .map((d) => ({ day: d.day, count: d.count, paid_cents: sum(d.paid), refunded_cents: sum(d.refunded), net_cents: sum(d.paid) - sum(d.refunded) }))
    .sort((a, b) => (a.day < b.day ? 1 : -1));
}

/** The next fulfil steps for an order: paid -> start; fulfilling -> tracking, complete. */
export function steps(o) {
  if (o.state === 'paid') return ['start'];
  if (o.state === 'fulfilling') return ['tracking', 'complete'];
  return [];
}

/** Fulfilment queue: paid (to pick) then fulfilling (to pack and ship), oldest first. */
export const queue = (orders) =>
  orders.filter((o) => steps(o).length).sort((a, b) => (a.state === b.state ? a.created_ms - b.created_ms : a.state === 'paid' ? -1 : 1));

/** Counter actions per state: placed -> pay, cancel; paid -> cancel. */
export function actions(o) {
  if (o.state === 'placed') return ['pay', 'cancel'];
  if (o.state === 'paid') return ['cancel'];
  return [];
}

/** Can finance refund it? Only a pending refund (a cancelled paid order). */
export const refundable = (o) => o.state === 'refund_pending';

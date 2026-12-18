// Trip defaults (A1-04) over plugins/runs/src/config.rs: GET config -> Cfg (hold_ms, offer_ms in
// ms), PUT config/{key} { value: "string" }, one key per call. The keys written here are the
// stored ones: hold_minutes and offer_hours, not the ms the read answers. booking_enabled lives
// in Readiness and policy_version in the policy screen, so neither is edited here.
import { BASE, cents, data } from './api.js';

const nat = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const int = (s) => (/^\d{1,9}$/.test(String(s ?? '').trim()) ? Number(String(s).trim()) : NaN);
const dollars = (c) => (nat(c) / 100).toFixed(nat(c) % 100 ? 2 : 0);

/** Cfg -> form strings (what the inputs show). */
export const toForm = (c) => ({
  seats: String(nat(c?.seats)), price: dollars(c?.list_cents), hold: String(Math.round(nat(c?.hold_ms) / 60000)),
  offer: String(Math.round(nat(c?.offer_ms) / 3600000)), hours: String(nat(c?.block_minutes) / 60),
  sibling: c?.sibling_on === true, sibling_pct: String(nat(c?.sibling_pct)), refund: String(nat(c?.operator_refund_pct)),
});

/** Form -> { body: { key: "value" } } in the stored keys, or { err: { field: words } }. */
export function checkSettings(f) {
  const err = {};
  const seats = int(f.seats);
  if (!(seats >= 1 && seats <= 200)) err.seats = 'Seats is a whole number from 1 to 200.';
  const list = cents(f.price);
  if (list === null || Number.isNaN(list)) err.price = 'Type the list price, like 120 or 120.50.';
  const hold = int(f.hold);
  if (!(hold >= 1 && hold <= 1440)) err.hold = 'Hold is 1 to 1440 minutes.';
  const offer = int(f.offer);
  if (!(offer >= 1 && offer <= 168)) err.offer = 'A waitlist offer lasts 1 to 168 hours.';
  const m = Math.round(Number(String(f.hours ?? '').trim()) * 60);
  if (!String(f.hours ?? '').trim() || !Number.isInteger(m) || m < 60 || m > 720 || m % 15) err.hours = 'Length is 1 to 12 hours, in quarter hours (like 3, 4.5 or 5).';
  const pct = int(f.sibling_pct);
  if (!(pct >= 0 && pct <= 100)) err.sibling_pct = 'A percent from 0 to 100.';
  const refund = int(f.refund);
  if (!(refund >= 0 && refund <= 100)) err.refund = 'A percent from 0 to 100.';
  if (Object.keys(err).length) return { err };
  return { body: { seats: String(seats), list_cents: String(list), hold_minutes: String(hold), offer_hours: String(offer), block_minutes: String(m), sibling_on: String(!!f.sibling), sibling_pct: String(pct), operator_refund_pct: String(refund) } };
}

/** Fields whose text differs from what was loaded. */
export const unsaved = (f, was) => Object.keys(was).filter((k) => String(f[k]).trim() !== String(was[k]).trim());

export const loadSettings = async (api) => data(await api.get(`${BASE}/config`));
/** Writes only the keys that differ from `was` (stored-key bodies), in order; the count written. */
export async function saveSettings(api, body, was) {
  const old = checkSettings(was).body || {};
  const keys = Object.keys(body).filter((k) => body[k] !== old[k]);
  for (const k of keys) await api.put(`${BASE}/config/${k}`, { value: body[k] });
  return keys.length;
}

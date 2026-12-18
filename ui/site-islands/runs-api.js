// Runs booking client over the runs plugin (/p/runs/api, plugins/runs/src/web_public.rs).
// Every answer is { ok, data } (errors { ok: false, error: word }); call() hands back `data`.
// Money is integer cents. Public reads never carry identities: seats left only.
// GET  runs -> [Summary]   GET runs/<id> -> Summary   Summary = { id, day, starts_ms, ends_ms,
//      tz, capacity, seats_left, list_cents, promo: name | null, price_cents }  (open runs)
// POST runs/<id>/hold { dependent, addons?, coupon? } -> seat { id, hold_until, .. } (per kid)
// POST runs/<id>/waitlist { dependent } -> entry id        POST seats/<id>/cancel -> seat
// run() also reads the DD-08 extras (stops, addons, methods, policy) once the detail has them.
// Not served yet (ui/admin/runs/test/routes.js MISSING, DD-08): GET me -> { dependents,
// credit }; bookings/<b>/requirements | extras | promo | pay (b = the first held seat).
import { csrf } from './csrf.js';
export const API = '/p/runs/api/';
export const ERR = {
  sign_in: 'Sign in to book seats.',
  full: 'Those seats just went. Pick fewer kids or join the waitlist.',
  closed: 'Booking for this trip is closed.',
  hold_expired: 'Your hold ran out and the seats went back. Start again.',
  bad_code: 'That promo code is not valid for this trip.',
  requirements: 'Some kids still need something before they can ride. See below.',
  policy_changed: 'The policy changed. Read the new version and confirm again.',
  disabled: 'Booking is not open yet.',
  booking_closed: 'Booking is not open yet.',
  already_booked: 'That kid already has a seat on this trip.',
  not_guardian: 'You can only book seats for your own kids.',
  coupon_invalid: 'That promo code is not valid for this trip.',
};
const STATUS = { 401: ERR.sign_in, 403: ERR.sign_in, 409: ERR.full, 410: ERR.hold_expired, 422: 'Something here is missing or too long. Check it and try again.', 429: 'Too many tries. Wait a minute and try again.' };
const ID = /^[A-Za-z0-9_-]{1,64}$/;
const str = (v, n = 120) => (typeof v === 'string' ? v.trim().slice(0, n) : '');
const cents = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const ms = (v) => (Number.isSafeInteger(v) && v > 0 ? v : 0);
const ok = (x) => x && ID.test(String(x.id ?? ''));
const arr = (v) => (Array.isArray(v) ? v : []);

/** Price from data: list + optional named promo; `save` is what the promo takes off. */
export function price(p) {
  const list = cents(p?.list);
  const pr = p?.promo && cents(p.promo.price) < list ? { name: str(p.promo.name, 40), price: cents(p.promo.price) } : null;
  return { list, promo: pr, final: pr ? pr.price : list, save: pr ? list - pr.price : 0 };
}

export function run(r) {
  const seats = cents(r?.capacity);
  return {
    id: String(r.id), title: str(r.title, 80) || str(r.day, 10) || 'Trip', starts: ms(r.starts_ms), ends: ms(r.ends_ms), tz: str(r.tz, 40) || 'UTC',
    seats, left: Math.min(cents(r.seats_left), seats), open: r.open !== false,
    price: price({ list: r.list_cents, promo: r.promo ? { name: r.promo, price: r.price_cents } : null }),
    stops: arr(r.stops).filter(ok).map((s) => ({ id: String(s.id), name: str(s.name, 80), at: ms(s.at) })),
    addons: arr(r.addons).filter(ok).map((a) => ({
      id: String(a.id), name: str(a.name, 60), kind: a.kind === 'zone' ? 'zone' : 'flat', price: cents(a.price), left: cents(a.left),
      zones: arr(a.zones).filter(ok).map((z) => ({ id: String(z.id), name: str(z.name, 60), price: cents(z.price) })),
      fields: arr(a.fields).filter((f) => /^[a-z0-9_]{1,32}$/.test(f?.key)).map((f) => ({ key: f.key, label: str(f.label, 60) || f.key, max: Math.min(cents(f.max) || 120, 200) })),
    })),
    methods: arr(r.methods).filter((m) => m === 'manual' || m === 'stripe').length ? arr(r.methods).filter((m) => m === 'manual' || m === 'stripe') : ['manual'],
    policy: r.policy && Number.isSafeInteger(r.policy.version) && str(r.policy.text, 4000) ? { version: r.policy.version, text: str(r.policy.text, 4000) } : null,
  };
}

/** Clean the GET runs `data` (a Summary list); junk rows dropped, soonest first. Booking off
 *  shows as a booking_closed refusal on the first write, not here. */
export const runs = (v) => ({ enabled: Array.isArray(v), currency: 'USD', runs: arr(v).filter(ok).map(run).sort((a, b) => a.starts - b.starts) });

export const money = (c, cur = 'USD') => {
  const n = c / 100;
  return new Intl.NumberFormat('en-US', { style: 'currency', currency: cur, minimumFractionDigits: Number.isInteger(n) ? 0 : 2 }).format(n);
};

/** "Reg. $120, launch special $100 (save $20)" or just "$120". */
export function priceLabel(p, cur) {
  if (!p.promo) return money(p.list, cur);
  return `Reg. ${money(p.list, cur)}, ${p.promo.name || 'special'} ${money(p.promo.price, cur)} (save ${money(p.save, cur)})`;
}

/** "6 of 10 left" | "Last 2 seats" | "Last seat" | "Full: join waitlist". */
export function seatsLabel(left, seats) {
  if (left <= 0) return 'Full: join waitlist';
  if (left === 1) return 'Last seat';
  if (left <= 2) return `Last ${left} seats`;
  return `${left} of ${seats} left`;
}

/** "mm:ss" until `until` (ms), never negative. */
export const countdown = (until, now) => {
  const s = Math.max(0, Math.ceil((until - now) / 1000));
  return `${String(Math.floor(s / 60)).padStart(2, '0')}:${String(s % 60).padStart(2, '0')}`;
};

/** One call; resolves { j: data } or { t: plain-words refusal, code, j: error body }.
 *  `base` + `bare` reach another plugin that answers without the {ok, data} envelope. */
export async function call(el, method, path, body, { base = API, bare = false } = {}) {
  const headers = { accept: 'application/json', 'x-csrf-token': await csrf(el) };
  if (body !== undefined) headers['content-type'] = 'application/json';
  try {
    const r = await fetch(base + path, { method, credentials: 'same-origin', headers, body: body === undefined ? undefined : JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    return r.ok ? { j: bare ? j : j?.data ?? null } : { t: ERR[j.error] || STATUS[r.status] || `Not saved (${r.status}). Try again.`, code: j.error || r.status, j };
  } catch {
    return { t: 'You seem to be offline: nothing was saved.', code: 'offline' };
  }
}

/** The guardian's kids live on the household plugin (runs has no /me): GET /p/household/api/me,
 *  answered bare ({dependents}), resolved like `call` so the islands read `m.j.dependents`. */
export const me = (el) => call(el, 'GET', 'me', undefined, { base: '/p/household/api/', bare: true });

/** Plain words for one missing requirement: "Wren: sign the Nocturne ride waiver". */
export const missingText = (name, m) => `${name}: ${m.kind === 'waiver' ? 'sign' : 'confirm'} ${str(m.label, 80) || (m.kind === 'waiver' ? 'the waiver' : 'the membership attestation')}`;

/** Hold one seat per kid; on a refusal the seats already held go back. -> { seats, until } | { t, code } */
export async function hold(el, run, kids) {
  const got = [];
  for (const k of kids) {
    const x = await call(el, 'POST', `runs/${encodeURIComponent(run)}/hold`, { dependent: k });
    if (x.t) { await release(el, got.map((s) => s.id)); return x; }
    got.push(x.j);
  }
  return { seats: got.map((s) => String(s.id)), until: Math.min(...got.map((s) => ms(s.hold_until) || Infinity)) };
}
/** Give held seats back (the plugin's member cancel). */
export const release = (el, seats) => Promise.all(seats.map((id) => call(el, 'POST', `seats/${encodeURIComponent(id)}/cancel`)));
/** Waitlist each kid; the first refusal stops. -> { n } | { t, code } */
export async function waitlist(el, run, kids) {
  for (const k of kids) {
    const x = await call(el, 'POST', `runs/${encodeURIComponent(run)}/waitlist`, { dependent: k });
    if (x.t) return x;
  }
  return { n: kids.length };
}

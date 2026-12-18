// My notifications (DD-11 over DD-15's contract; mocked in tests until the routes land).
// Per user, mail channel only in this wave. The server owns defaults (by role) and locks:
// a kind it marks `locked` cannot be turned off right now (e.g. pickup.change while one of
// my bookings is affected) and says why.
// GET /p/mail/api/notify/me                  -> { kinds: [{ kind, on, locked?, why? }], digest: { time, tz } | null }
// PUT /p/mail/api/notify/me/kinds/{kind} { on } -> { kind, on }   (409 { error: 'locked', why })
// PUT /p/mail/api/notify/me/digest { time }  -> { time, tz }      (time "HH:MM", 24 h)
export const BASE = '/p/mail/api/notify/me';
export const LABELS = {
  'booking.new': ['New bookings', 'Each new booking, as it happens.'],
  'booking.cancel': ['Cancellations', 'Each cancelled booking.'],
  waitlist: ['Waitlist', 'Someone joins or leaves a waitlist.'],
  'pickup.change': ['Pickup changes', 'A pickup time or place changes.'],
  payment: ['Payments', 'Paid, failed, refunded or marked paid.'],
  'digest.daily': ['Daily digest', "Tomorrow's counts, holds, waitlist and expiring certificates."],
  'progress.weekly': ['Weekly progress note', 'What shipped and what is next, on Mondays.'],
  reminder: ['Reminders', 'Before each trip: time, pickup point, what to bring.'],
};
const KIND = /^[a-z]+(\.[a-z]+)?$/;
const TIME = /^([01]\d|2[0-3]):[0-5]\d$/;
const str = (v, n = 160) => (typeof v === 'string' ? v.slice(0, n) : '');

/** One kind row, labelled; unknown kinds keep their id as the label. */
export function row(k) {
  const [label, hint] = LABELS[k.kind] ?? [k.kind, ''];
  return { kind: k.kind, label, hint, on: k.on === true, locked: k.locked === true, why: str(k.why) };
}

/** The settings, cleaned: known order first, junk dropped. */
export function prefs(v) {
  const order = Object.keys(LABELS);
  const rank = (k) => (order.includes(k) ? order.indexOf(k) : order.length);
  const kinds = (Array.isArray(v?.kinds) ? v.kinds : [])
    .filter((k) => KIND.test(str(k?.kind)))
    .map(row)
    .sort((a, b) => rank(a.kind) - rank(b.kind) || (a.kind < b.kind ? -1 : 1));
  const d = v?.digest;
  const digest = d && TIME.test(str(d.time)) ? { time: d.time, tz: str(d.tz, 64) } : null;
  return { kinds, digest };
}

export const load = async (api) => prefs(await api.get(BASE));
export const setKind = async (api, kind, on) => (await api.put(`${BASE}/kinds/${encodeURIComponent(kind)}`, { on: on === true }))?.on === true;

export async function setDigest(api, time) {
  if (!TIME.test(str(time))) throw Object.assign(new Error('Pick a time first.'), { kind: 'input' });
  const v = await api.put(`${BASE}/digest`, { time });
  return { time: TIME.test(str(v?.time)) ? v.time : time, tz: str(v?.tz, 64) };
}

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 409 && e?.body?.error === 'locked') return str(e.body.why) || 'This one cannot be turned off right now.';
  if (e?.status === 401 || e?.status === 403) return 'Sign in again to change your notifications.';
  if (e?.status === 400) return 'The server refused that change.';
  return e?.message || 'The request failed.';
}

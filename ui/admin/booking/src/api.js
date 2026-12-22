// Booking endpoints (mocked in tests). Calls go through the shell's client `.api` (CSRF on
// writes, StepUp retry). Requests are the intake plugin's request mode (DS-12):
// GET  /p/intake/admin/requests[?status=]       -> {requests: [Request]}   (intake.read)
// POST /p/intake/admin/requests/{id}/{action}   {note?, override?, override_short?,
//      hold_days?} -> {status}
//      action = hold | accept | decline | cancel | note (intake.manage); 409 intake.taken /
//      intake.day_full = the day is booked: the owner may resend with override: true; 422
//      intake.too_short = under the minimum: override_short: true. Neither answers the other.
// GET  /admin/api/plugins/intake/settings -> {schema, values}; PUT {settings} (availability)
// GET  /p/events/admin/events -> {events} (public gigs on the calendar; 403/404 = none)
// POST /p/mail/admin/boxes/compose {idem_key, address_id, to, subject, text} (mail.js)
// POST /p/calendar/admin/feed-token {} -> {path, url} (calendar.manage + step-up; rotates)
export const BASE = '/p/intake/admin/requests';
export const SETTINGS = '/admin/api/plugins/intake/settings';
export const EVENTS = '/p/events/admin/events';
export const FEED = '/p/calendar/admin/feed-token';
export const STATUSES = ['new', 'held', 'accepted', 'declined', 'cancelled', 'expired'];
/** Legal moves per status (BOOKING.md); the server is the judge, this only hides buttons. */
export const MOVES = {
  new: ['accept', 'hold', 'decline'],
  held: ['accept', 'hold', 'decline'],
  accepted: ['cancel'],
};

const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);
const obj = (v) => (v && typeof v === 'object' && !Array.isArray(v) ? v : {});
const list = (v) => (Array.isArray(v) ? v : []);
const enc = (id) => encodeURIComponent(String(id));

/** One request as the panel keeps it. `details` keeps short strings only. */
export function request(r) {
  const d = obj(r?.details);
  const details = Object.fromEntries(Object.entries(d).filter(([, v]) => typeof v === 'string').map(([k, v]) => [k, v.slice(0, 2000)]));
  return {
    id: str(r?.id),
    email: str(r?.email),
    name: str(r?.name),
    details,
    start_ms: int(r?.start_ms),
    end_ms: int(r?.end_ms),
    day: str(r?.day),
    tz: str(r?.tz) || 'UTC',
    status: STATUSES.includes(r?.status) ? r.status : 'new',
    hold_until_ms: int(r?.hold_until_ms),
    override_ok: r?.override_ok === true,
    flagged: r?.flagged === true,
    created_ms: int(r?.created_ms),
  };
}

export function need(api) {
  if (!api?.get || !api?.post || !api?.put) throw new Error('The admin connection is not ready, so bookings cannot load.');
  return api;
}

/** Every request (spam is never listed), soonest first. */
export const requests = async (api) => list((await need(api).get(BASE))?.requests).map(request).sort((a, b) => a.start_ms - b.start_ms);

/** Move one request; resolves to the new status. `o` = {note, override, override_short, hold_days}. */
export async function act(api, id, action, o = {}) {
  const body = {};
  if (o.note) body.note = String(o.note).slice(0, 4000);
  if (o.override) body.override = true;
  if (o.override_short) body.override_short = true;
  if (action === 'hold' && Number.isSafeInteger(o.hold_days)) body.hold_days = o.hold_days;
  return str((await need(api).post(`${BASE}/${enc(id)}/${action}`, body))?.status);
}

/** A refusal the owner may override: the day is taken, or shorter than the minimum. */
export const clash = (e) => (e?.status === 409 && ['intake.taken', 'intake.day_full'].includes(e?.body?.error)) || e?.body?.error === 'intake.too_short';

/** The saved intake settings (`values`), {} when none are saved yet. */
export const settings = async (api) => obj((await need(api).get(SETTINGS))?.values);
export const saveSettings = (api, values) => need(api).put(SETTINGS, { settings: values });

/** Gigs from the events plugin; an absent plugin or role is an empty list, not an error. */
export async function gigs(api) {
  try {
    return list((await need(api).get(EVENTS))?.events)
      .filter((e) => e?.status !== 'cancelled' && Number.isSafeInteger(e?.starts_at))
      .map((e) => ({ id: str(e.id), title: str(e.title), starts_at: e.starts_at, tz: str(e.tz) || 'UTC', public: e.public === true }));
  } catch (e) {
    if ([403, 404].includes(e?.status)) return [];
    throw e;
  }
}

/** The nav badge: requests waiting on the owner (new ones). */
export const waiting = (all) => all.filter((r) => r.status === 'new').length;

/** Mint the private calendar (ICS) link; each mint stops the previous one. */
export const feedLink = async (api) => str((await need(api).post(FEED, {}))?.url);

// Change details (BK-12 corrections): date, start, end, venue, city and a note, read and
// written as wall-clock times in the request's own (venue) zone. The server makes a new
// request with a new id and cancels the old one; Undo (15 minutes) runs on the new id.
// POST /p/intake/admin/requests/{id}/correct {note?, start_ms?, end_ms?, details?, override?}
//      -> {id}   409 intake.taken / intake.day_full = the night is booked (override)
// POST /p/intake/admin/requests/{id}/undo-change {} -> {id}   422 = window closed / nothing
import { epoch, shift, wall } from '../../events/src/zone.js';
import { BASE, need } from './api.js';

export const FIXABLE = ['new', 'held', 'accepted'];
export const UNDO_MS = 15 * 60 * 1000;
const enc = (id) => encodeURIComponent(String(id));

/** The form's opening values for request `r`. */
export function form(r) {
  const s = wall(r.start_ms, r.tz);
  const e = wall(r.end_ms || r.start_ms, r.tz);
  return { date: s.date, start: s.time, end: r.end_ms ? e.time : '', venue: r.details.venue ?? '', city: r.details.city ?? '', note: '' };
}

/** The correct body; an end at or before the start is the next day. Throws plain words. */
export function body(r, f, { taken = false, short = false } = {}) {
  const start_ms = epoch(f.date, f.start, r.tz);
  if (start_ms === null) throw new Error('Pick a date and a start time.');
  let end_ms = r.end_ms ? start_ms : 0;
  if (f.end) {
    end_ms = epoch(f.date, f.end, r.tz);
    if (end_ms === null) throw new Error('That end time is not a time.');
    if (end_ms <= start_ms) end_ms = shift(end_ms, r.tz, 1);
  }
  const details = { ...r.details, venue: f.venue.trim(), city: f.city.trim() };
  for (const k of ['venue', 'city']) if (!details[k]) delete details[k];
  const b = { start_ms, details, note: String(f.note ?? '').slice(0, 4000) };
  if (end_ms) b.end_ms = end_ms;
  if (taken) b.override = true;
  if (short) b.override_short = true;
  return b;
}

/** Correct request `id`; resolves to the new request id. */
export const correct = async (api, id, b) => String((await need(api).post(`${BASE}/${enc(id)}/correct`, b))?.id ?? '');
/** Undo the last change that made request `id`; resolves to the restored request id. */
export const undoChange = async (api, id) => String((await need(api).post(`${BASE}/${enc(id)}/undo-change`, {}))?.id ?? '');
/** Is the undo still open at `now`? */
export const undoOpen = (u, now = Date.now()) => !!u && now < u.until;

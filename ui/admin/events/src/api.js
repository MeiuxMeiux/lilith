// Events endpoints (plugins/events/src/admin.rs; mocked in tests). Calls go through the shell's
// client `.api` (CSRF header on writes). events.edit edits events and reads venues;
// events.manage adds venues. Update replaces the whole row, so every write sends `input()`.
// GET  /p/events/admin/events       -> {events: [Event]}
// POST /p/events/admin/events       Input -> {id}; 400 {error}
// POST /p/events/admin/events/{id}  Input -> {id}; 404 unknown
// GET  /p/events/admin/venues       -> {venues: [Venue]}
// POST /p/events/admin/venues       Venue -> {id}
// POST /p/events/admin/venues/{id}  Venue -> {id}; 404 unknown (events.manage)
import { shift } from './zone.js';

export const BASE = '/p/events/admin';
export const KINDS = ['gig', 'radio', 'residency', 'private'];
export const STATUSES = ['draft', 'announced', 'cancelled', 'past'];

const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const ms = (v) => (Number.isFinite(v) ? Math.trunc(v) : null);
const enc = (id) => encodeURIComponent(String(id));

/** One stored event as the panel keeps it. */
export const event = (e) => ({
  id: str(e?.id),
  title: str(e?.title),
  kind: KINDS.includes(e?.kind) ? e.kind : 'private',
  starts_at: ms(e?.starts_at) ?? 0,
  ends_at: ms(e?.ends_at),
  tz: str(e?.tz) || 'UTC',
  venue_id: str(e?.venue_id) || null,
  city: str(e?.city),
  ticket_url: str(e?.ticket_url),
  flyer_media_id: str(e?.flyer_media_id),
  status: STATUSES.includes(e?.status) ? e.status : 'draft',
  public: e?.public === true,
  notes_private: str(e?.notes_private),
});

export const venue = (v) => ({ id: str(v?.id), name: str(v?.name), city: str(v?.city), address: str(v?.address), url: str(v?.url) });

/** The write body: every Input field, nothing else (no id, no updated_at). */
export function input(e) {
  const x = event(e);
  delete x.id;
  return x;
}

/** The client, or a clear error when the panel is mounted without one. */
export function need(api) {
  if (!api?.get || !api?.post) throw new Error('The admin connection is not ready, so events cannot load.');
  return api;
}

/** Soonest first; the list filter is applied by `shown`. */
export const events = async (api) => list((await need(api).get(`${BASE}/events`))?.events).map(event).sort((a, b) => a.starts_at - b.starts_at);
export const venues = async (api) => list((await need(api).get(`${BASE}/venues`))?.venues).map(venue);

export const create = async (api, e) => str((await need(api).post(`${BASE}/events`, input(e)))?.id);
export const save = async (api, e) => (await need(api).post(`${BASE}/events/${enc(e.id)}`, input(e)), e.id);
export const addVenue = async (api, v) => str((await need(api).post(`${BASE}/venues`, venue(v)))?.id);
export const editVenue = async (api, v) => (await need(api).post(`${BASE}/venues/${enc(v.id)}`, venue(v)), v.id);

/** A new draft for the same night a week on (recurring nights): private until announced. */
export function copy(e, days = 7) {
  const x = event(e);
  const span = x.ends_at === null ? null : x.ends_at - x.starts_at;
  const starts = shift(x.starts_at, x.tz, days) ?? x.starts_at + days * 864e5;
  return { ...x, id: '', starts_at: starts, ends_at: span === null ? null : starts + span, status: 'draft', public: false };
}

/** What the public block will show: announced or cancelled, public, not a private kind. */
export const live = (e) => e.public && e.kind !== 'private' && (e.status === 'announced' || e.status === 'cancelled');

/** The public switch: on announces a draft; off only hides (status kept). */
export function flip(e, on) {
  const x = event(e);
  if (!on) return { ...x, public: false };
  return { ...x, public: true, status: x.status === 'draft' ? 'announced' : x.status, kind: x.kind === 'private' ? 'gig' : x.kind };
}

/** Rows for a filter: '' = upcoming (not past, soonest first), or one status. */
export function shown(all, filter, now = Date.now()) {
  if (STATUSES.includes(filter)) return all.filter((e) => e.status === filter);
  if (filter === 'all') return all;
  return all.filter((e) => e.status !== 'past' && (e.ends_at ?? e.starts_at) >= now - 864e5);
}

/** Poster sizes (plugins/events/src/poster.rs) with their pixels. */
export const POSTER_SIZES = [
  { value: 'feed', label: 'Feed 4:5', w: 1080, h: 1350 },
  { value: 'story', label: 'Story 9:16', w: 1080, h: 1920 },
  { value: 'a4', label: 'Print A4', w: 1240, h: 1754 },
];
/** The saved row's short hash: a new value after every save, so the preview never goes stale. */
export function rev(e) {
  let h = 5381;
  for (const c of JSON.stringify(event(e))) h = ((h * 33) ^ c.charCodeAt(0)) >>> 0;
  return h.toString(36);
}
/** GET /p/events/admin/events/{id}/poster/{size}.png (events.edit; rendered on the server). */
export const posterUrl = (e, size) => `${BASE}/events/${enc(e.id)}/poster/${encodeURIComponent(size)}.png?v=${rev(e)}`;

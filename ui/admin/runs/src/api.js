// Runs admin client over the runs plugin (/p/runs/api/admin, perm runs.manage). Calls go
// through the shell client `.api` (CSRF on writes). Every answer is { ok, data } (errors
// { ok: false, error: word }); `data()` unwraps. Money is integer cents, times ms since epoch.
// Live routes (plugins/runs/src/web_admin.rs) and how the views' shapes map onto them:
// PUT   runs/{id} { open? , seats?, list_cents? } -> Run              (view sends list in cents)
// POST  runs/{id}/move { day, start_min, block_min, apply } -> { runs: [[id, starts, ends]],
//       seats, guardians: [id] }     (apply false = preview, no write; view: date/start/minutes)
// POST  templates { name, weekdays, start_min, block_min, from_day, to_day, skip, tz, active }
//       -> id, then POST templates/{id}/generate -> [run id]       (seats + price: settings)
// POST  templates/{id}/bulk { start_min, block_min, from_ms, apply } -> same as move
// GET runs?from&to -> { runs }, GET templates -> { templates }, PUT templates/{id}. Bookings on
// a trip are seats: li-runs-board (board_api.js) marks them paid; refunds have no route yet.
export const BASE = '/p/runs/api/admin';
export const DAYS = ['Sun', 'Mon', 'Tue', 'Wed', 'Thu', 'Fri', 'Sat'];
export const METHODS = [{ value: 'cash', label: 'Cash' }, { value: 'cashapp', label: 'Cash App' }, { value: 'stripe', label: 'Card' }, { value: 'comp', label: 'Comp' }];
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const HM = /^([01]\d|2[0-3]):[0-5]\d$/;
const str = (v, n = 120) => (typeof v === 'string' ? v.trim().slice(0, n) : '');
const nat = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const okId = (v) => typeof v === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(v);
const arr = (v) => (Array.isArray(v) ? v : []);
const enc = encodeURIComponent;

export const money = (c) => `$${(nat(c) / 100).toFixed(nat(c) % 100 ? 2 : 0)}`;
/** "$100" | "100.50" -> cents; '' -> null (use the template); junk -> NaN. */
export function cents(s) {
  const t = str(String(s ?? '')).replace(/^\$/, '');
  if (!t) return null;
  return /^\d{1,6}(\.\d{1,2})?$/.test(t) ? Math.round(Number(t) * 100) : NaN;
}
export const hm = (ms, tz) => new Intl.DateTimeFormat('en-GB', { timeZone: tz, hour: '2-digit', minute: '2-digit', hourCycle: 'h23' }).format(ms);
export const ymd = (ms, tz) => new Intl.DateTimeFormat('en-CA', { timeZone: tz, year: 'numeric', month: '2-digit', day: '2-digit' }).format(ms);
export const length = (m) => `${Math.floor(m / 60)} h${m % 60 ? ` ${m % 60} min` : ''}`;

export const runs = (v) => arr(v?.runs).filter((r) => okId(r?.id)).map((r) => ({
  id: r.id, title: str(r.title, 80) || 'Run', template: str(r.template, 64), starts: nat(r.starts), ends: nat(r.ends), tz: str(r.tz, 40) || 'UTC',
  seats: nat(r.seats), held: nat(r.held), booked: nat(r.booked), open: r.open === true, cancelled: r.cancelled === true,
  list: nat(r.price?.list), promo: r.price?.promo ? { name: str(r.price.promo.name, 40), price: nat(r.price.promo.price) } : null,
})).sort((a, b) => a.starts - b.starts);

export const templates = (v) => arr(v?.templates).filter((t) => okId(t?.id)).map((t) => ({
  id: t.id, title: str(t.title, 80), days: arr(t.days).filter((d) => Number.isInteger(d) && d >= 0 && d <= 6),
  start: HM.test(t.start) ? t.start : '11:00', minutes: nat(t.minutes) || 240, from: DAY.test(t.from) ? t.from : '', to: DAY.test(t.to) ? t.to : '',
  skips: arr(t.skips).filter((d) => DAY.test(d)), seats: nat(t.seats) || 10, list: nat(t.list), on: t.on === true,
}));

/** Template form check -> { body } or { err: { field: words } }. Any block length 1-12 h. */
export function checkTemplate(t) {
  const err = {};
  if (!str(t.title)) err.title = 'Give the template a name.';
  if (!t.days?.length) err.days = 'Pick at least one day of the week.';
  if (!HM.test(t.start || '')) err.start = 'Pick a start time.';
  const m = Number(t.minutes);
  if (!Number.isInteger(m) || m < 60 || m > 720 || m % 15) err.minutes = 'Length is 1 to 12 hours, in 15-minute steps.';
  if (!DAY.test(t.from || '')) err.from = 'Pick the first day.';
  if (!DAY.test(t.to || '') || (t.from && t.to < t.from)) err.to = 'Pick a last day on or after the first.';
  const s = Number(t.seats);
  if (!Number.isInteger(s) || s < 1 || s > 200) err.seats = 'Seats is a whole number from 1 to 200.';
  const list = cents(t.price);
  if (list === null || Number.isNaN(list)) err.price = 'Type the list price, like 120 or 120.50.';
  if (Object.keys(err).length) return { err };
  return { body: { title: str(t.title, 80), days: [...t.days].sort(), start: t.start, minutes: m, from: t.from, to: t.to, skips: [...new Set(t.skips || [])].sort(), seats: s, list, on: !!t.on } };
}

/** Dates a template makes (YYYY-MM-DD, local calendar), skips removed; capped at 400. */
export function dates(t) {
  const out = [];
  if (!DAY.test(t.from || '') || !DAY.test(t.to || '')) return out;
  for (let d = new Date(`${t.from}T00:00:00Z`); out.length < 400 && d <= new Date(`${t.to}T00:00:00Z`); d.setUTCDate(d.getUTCDate() + 1)) {
    const k = d.toISOString().slice(0, 10);
    if (t.days.includes(d.getUTCDay()) && !t.skips.includes(k)) out.push(k);
  }
  return out;
}

export const why = (e) => (e?.body?.error === 'overlap' ? 'Another booking is held or accepted at that time. Pick another time, or skip that day.' : null) || ({ 401: 'Sign in again.', 403: 'You do not have permission for runs.', 404: 'Runs are not installed or this item is gone.', 409: 'That clashes with current bookings. Preview first.', 422: 'Something is missing or out of range.', 501: 'The server cannot do this yet.' })[e?.status] || str(e?.body?.error) || 'Could not reach the server. Try again.';

/** The `data` of a { ok, data } answer. */
export const data = (v) => v?.data;
const mins = (hhmm) => Number(hhmm.slice(0, 2)) * 60 + Number(hhmm.slice(3, 5));
const tz = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
/** A move/bulk report in the view's words: one notice per guardian once applied. */
const report = (r, apply) => ({ runs: arr(r?.runs).length, affected: arr(r?.guardians).filter(okId).map((g) => ({ booking: g, guardian: g, kids: [] })), notified: apply ? arr(r?.guardians).length : 0 });
const moveBody = (b) => ({ ...(DAY.test(b.date) ? { day: b.date } : {}), ...(HM.test(b.start || '') ? { start_min: mins(b.start) } : {}), ...(b.minutes ? { block_min: Number(b.minutes) } : {}), apply: !b.preview });

export const load = async (api, from, to) => runs(data(await api.get(`${BASE}/runs?from=${enc(from)}&to=${enc(to)}`)));
export const loadTemplates = async (api) => templates(data(await api.get(`${BASE}/templates`)));
export const patch = async (api, id, body) => data(await api.put(`${BASE}/runs/${enc(id)}`, 'open' in body ? { open: body.open } : { seats: body.seats, list_cents: body.list ?? null }));
export const move = async (api, id, body) => report(data(await api.post(`${BASE}/runs/${enc(id)}/move`, moveBody(body))), !body.preview);
export async function bulk(api, id, body) {
  const { day, ...b } = moveBody(body);
  const from = day ? Date.parse(`${day}T00:00:00Z`) : 0;
  return report(data(await api.post(`${BASE}/templates/${enc(id)}/bulk`, { ...b, from_ms: from })), !body.preview);
}
/** checkTemplate body -> the plugin's Template; new = create then generate its runs. */
export const toTemplate = (b) => ({ name: b.title, weekdays: b.days, start_min: mins(b.start), block_min: b.minutes, from_day: b.from, to_day: b.to, skip: b.skips, tz: tz(), active: !!b.on });
export async function saveTemplate(api, id, body) {
  if (id) return data(await api.put(`${BASE}/templates/${enc(id)}`, toTemplate(body)));
  const made = data(await api.post(`${BASE}/templates`, toTemplate(body)));
  const ids = data(await api.post(`${BASE}/templates/${enc(made)}/generate`, {}));
  return { id: made, runs: arr(ids).length };
}

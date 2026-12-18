// Request detail (Details on a request card): the request with every submitted field, its
// log (action, from, to, note, time), its corrections and the guest's texts.
// GET /p/intake/admin/requests/{id}          -> {request, log: [ReqEvent]}   (intake.read)
// GET /p/intake/admin/requests/{id}/changes  -> {changes: [Change]}          (oldest first)
// GET /p/intake/admin/requests/{id}/thread   -> {thread: [ThreadMsg]}        (oldest first)
// The request + log call decides: 403 / 404 there is the error. Changes and thread are
// extras: a 403 / 404 on either is an empty section, which the panel hides.
import { BASE, need, request } from './api.js';

const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);
const list = (v) => (Array.isArray(v) ? v : []);
const enc = (id) => encodeURIComponent(String(id));

/** Log words per action (the server writes these; unknown ones show as written). */
export const DID = { submit: 'Asked', hold: 'Held', accept: 'Accepted', decline: 'Declined', cancel: 'Cancelled', expire: 'Expired', note: 'Note' };
/** Change kinds (BK-12). */
export const CHANGED = { reschedule: 'Moved', edit: 'Details changed', undo: 'Change undone' };
/** Field order for the submitted form; any other field follows, sorted. */
const ORDER = ['phone', 'kind', 'venue', 'city', 'guests', 'budget', 'message'];
const TITLE = { phone: 'Phone', kind: 'Kind of event', venue: 'Venue', city: 'City', guests: 'Guests', budget: 'Budget', message: 'Message' };
const words = (k) => TITLE[k] ?? (k.charAt(0).toUpperCase() + k.slice(1)).replaceAll('_', ' ');

/** Every submitted field with a value, as [label, value] (known ones first). */
export function fields(r) {
  const d = r?.details ?? {};
  const keys = Object.keys(d).filter((k) => str(d[k]).trim());
  const known = ORDER.filter((k) => keys.includes(k));
  const rest = keys.filter((k) => !ORDER.includes(k)).sort();
  return [...known, ...rest].map((k) => ({ key: k, label: words(k), value: d[k] }));
}

const event = (e) => ({ seq: int(e?.seq), action: str(e?.action), from: str(e?.from), to: str(e?.to), actor: str(e?.actor), note: str(e?.note).slice(0, 4000), at_ms: int(e?.at_ms) });
const line = (l) => ({ field: str(l?.field), from: str(l?.from), to: str(l?.to) });
const change = (c) => ({ seq: int(c?.seq), kind: str(c?.kind), from_id: str(c?.from_id), to_id: str(c?.to_id), lines: list(c?.lines).map(line), actor: str(c?.actor), note: str(c?.note), at_ms: int(c?.at_ms) });
const text = (m) => ({ seq: int(m?.seq), dir: m?.dir === 'in' ? 'in' : 'out', channel: str(m?.channel), body: str(m?.body).slice(0, 4000), at_ms: int(m?.at_ms) });

async function extra(api, url, key) {
  try {
    return list((await api.get(url))?.[key]);
  } catch (e) {
    if ([403, 404].includes(e?.status)) return [];
    throw e;
  }
}

/** Everything for one request. Notes are the log rows with a note, newest first. */
export async function detail(api, id) {
  need(api);
  const u = `${BASE}/${enc(id)}`;
  const [one, changes, thread] = await Promise.all([api.get(u), extra(api, `${u}/changes`, 'changes'), extra(api, `${u}/thread`, 'thread')]);
  const log = list(one?.log).map(event).sort((a, b) => a.seq - b.seq);
  return {
    request: request(one?.request),
    log,
    notes: log.filter((e) => e.note).reverse(),
    changes: changes.map(change).sort((a, b) => a.seq - b.seq),
    thread: thread.map(text).sort((a, b) => a.seq - b.seq),
  };
}

/** "13 Mar 2027, 21:00" in the venue zone (log and text times). */
export function stamp(ms, tz = 'UTC') {
  if (!ms) return '';
  try {
    return new Intl.DateTimeFormat('en-GB', { timeZone: tz, dateStyle: 'medium', timeStyle: 'short' }).format(ms);
  } catch {
    return new Date(ms).toISOString().slice(0, 16).replace('T', ' ');
  }
}

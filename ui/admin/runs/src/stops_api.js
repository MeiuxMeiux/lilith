// Pickup stops (A1-03) over plugins/runs/src/stops.rs, all under /p/runs/api/admin, answers
// { ok, data }:
// GET stops[?run=id] -> newest first [{ id, run, name, address, at_min, cleared, by, at_ms }];
//   [0] is the latest, cleared = that trip is back on the default.
// PUT stops { name, address, at_min } -> { runs, guardians }     (default: future trips without their own)
// PUT runs/{id}/stop { ... } | null -> { runs, guardians }        (one trip; null = default again)
// Every PUT queues one notice per guardian even when nothing changed, so views keep Save off
// until a field differs. There is no preview route: views never guess a count before saving.
// `by` is a user id; names come from /admin/api/users when the viewer may list users.
import { BASE, data } from './api.js';

const str = (v, n) => (typeof v === 'string' ? v.trim().slice(0, n) : '');
const nat = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const arr = (v) => (Array.isArray(v) ? v : []);
const enc = encodeURIComponent;
const bytes = (s) => new TextEncoder().encode(s).length;

export const stops = (v) => arr(v).filter((s) => Number.isSafeInteger(s?.id)).map((s) => ({
  id: s.id, run: typeof s.run === 'string' ? s.run : null, name: str(s.name, 120), address: str(s.address, 240),
  at: nat(s.at_min), cleared: s.cleared === true, by: str(s.by, 64), when: nat(s.at_ms),
}));

/** The latest row that still counts: a cleared trip row means "uses the default". */
export const current = (list) => (list[0] && !list[0].cleared ? list[0] : null);

/** Form { name, address, at } -> { body } or { err: { field: words } }. Same limits as the server. */
export function checkStop(f) {
  const err = {};
  const name = str(String(f.name ?? ''), 1000);
  const address = str(String(f.address ?? ''), 1000);
  const at = Number(String(f.at ?? '').trim());
  if (!name) err.name = 'Give the stop a name.';
  else if (bytes(name) > 120) err.name = 'Keep the name under 120 characters.';
  if (bytes(address) > 240) err.address = 'Keep the address under 240 characters.';
  if (String(f.at ?? '').trim() === '' || !Number.isInteger(at) || at < 0 || at > 600) err.at = 'Minutes before the start is a whole number from 0 to 600.';
  if (Object.keys(err).length) return { err };
  return { body: { name, address, at_min: at } };
}

/** True when the form differs from the stop in force (null = none yet). */
export const changed = (f, s) => !s || str(String(f.name ?? ''), 1000) !== s.name || str(String(f.address ?? ''), 1000) !== s.address || String(f.at ?? '').trim() !== String(s.at);

const told = (v) => ({ runs: arr(v?.runs).length, families: arr(v?.guardians).length });

export const loadStops = async (api, run = '') => stops(data(await api.get(`${BASE}/stops${run ? `?run=${enc(run)}` : ''}`)));
export const saveDefault = async (api, body) => told(data(await api.put(`${BASE}/stops`, body)));
/** body null = the trip uses the default again. */
export const saveRunStop = async (api, run, body) => told(data(await api.put(`${BASE}/runs/${enc(run)}/stop`, body)));

/** id -> name, or an empty map when the viewer may not list users (403) or the call fails. */
export async function names(api) {
  try {
    const v = await api.get('/admin/api/users');
    return new Map(arr(v?.users ?? v?.data?.users).filter((u) => typeof u?.id === 'string').map((u) => [u.id, str(u.name, 80) || 'an admin']));
  } catch {
    return new Map();
  }
}

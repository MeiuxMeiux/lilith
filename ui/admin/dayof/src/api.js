// Day-of endpoints (DD-09 UI over DD-08; mocked in tests until the plugin routes land). Reads go
// through the shell client `.api`; writes go through the offline queue (queue.js) and carry
// { key, client } so a replay after flaky Wi-Fi is applied once. Role comes from the server:
// helper = names + headcount per leg; supervisor = + paid, unmet checks, allergy flags, pickups,
// check-in/out and incidents. Medical detail is never in the manifest (household reason path).
// Reads answer { ok: true, data: <body below> } (plugin envelope); `data()` unwraps, as in runs.
// GET  /p/runs/api/day/runs?date=YYYY-MM-DD -> { runs: [{ id, title, starts, ends, tz }] } (assigned)
// GET  /p/runs/api/day/runs/{id}/manifest -> { run, role, legs: [{ id, label, at, expected, counted }],
//      kids: [{ id, name, paid?, unmet?: [label], allergy?: [word], pickups?: [{ id, name, relation }],
//      checks: { [leg]: 'in'|'out' } }] }                       (legs: any count, from the run's data)
// POST .../runs/{id}/legs/{leg}/count { counted, key, client }               (helper + supervisor)
// POST .../runs/{id}/checks { dependent, leg, dir: 'in'|'out', key, client }  (supervisor)
// POST .../runs/{id}/checkout { dependent, leg, pickup, code, key, client }   (supervisor, online only:
//      the code is never stored; wrong code -> 422 { error: 'code' }, 429 after 5 misses/min)
// POST .../runs/{id}/incidents { kind, note, dependent?, leg?, at, key, client } (supervisor)
// A replayed key answers 200 (or 409 duplicate): both count as applied.
export const BASE = '/p/runs/api/day';
export const PAID = { unpaid: 'Unpaid', partial: 'Part paid', paid: 'Paid', refunded: 'Refunded', credit: 'Credit' };
export const KINDS = [{ value: 'injury', label: 'Injury' }, { value: 'missing', label: 'Missing child' }, { value: 'behaviour', label: 'Behaviour' }, { value: 'allergy', label: 'Allergy reaction' }, { value: 'other', label: 'Other' }];
const str = (v, n = 120) => (typeof v === 'string' ? v.trim().slice(0, n) : '');
const nat = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const okId = (v) => typeof v === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(v);
const arr = (v) => (Array.isArray(v) ? v : []);
const enc = encodeURIComponent;
const data = (v) => v?.data;

export const hm = (ms, tz) => new Intl.DateTimeFormat('en-US', { timeZone: tz, hour: 'numeric', minute: '2-digit' }).format(ms);

export const runs = (v) => arr(v?.runs).filter((r) => okId(r?.id)).map((r) => ({
  id: r.id, title: str(r.title, 80) || 'Run', starts: nat(r.starts), ends: nat(r.ends), tz: str(r.tz, 40) || 'UTC',
})).sort((a, b) => a.starts - b.starts);

/** Server manifest -> view model. A helper never keeps supervisor fields even if sent. */
export function manifest(v) {
  const role = v?.role === 'supervisor' ? 'supervisor' : 'helper';
  const sup = role === 'supervisor';
  const r = runs({ runs: [v?.run] })[0] || null;
  const legs = arr(v?.legs).filter((l) => okId(l?.id)).map((l) => ({ id: l.id, label: str(l.label, 40) || 'Leg', at: nat(l.at), expected: nat(l.expected), counted: nat(l.counted) })).sort((a, b) => a.at - b.at);
  const kids = arr(v?.kids).filter((k) => okId(k?.id)).map((k) => {
    const checks = {};
    for (const l of legs) if (k.checks?.[l.id] === 'in' || k.checks?.[l.id] === 'out') checks[l.id] = k.checks[l.id];
    const kid = { id: k.id, name: str(k.name, 60) || 'Child', checks };
    if (!sup) return kid;
    return { ...kid, paid: PAID[k.paid] ? k.paid : 'unpaid', unmet: arr(k.unmet).map((u) => str(u, 40)).filter(Boolean), allergy: arr(k.allergy).map((a) => str(a, 30)).filter(Boolean), pickups: arr(k.pickups).filter((p) => okId(p?.id)).map((p) => ({ id: p.id, name: str(p.name, 60), relation: str(p.relation, 30) })) };
  }).sort((a, b) => a.name.localeCompare(b.name));
  return { run: r, role, legs, kids };
}

/** Headcount line for a leg tile. */
export const count = (l) => `${l.counted} of ${l.expected}`;
/** Kids checked in for a leg (supervisor view keeps the tile honest against chips). */
export const inFor = (kids, leg) => kids.filter((k) => k.checks[leg] === 'in').length;

export const why = (e) => ({ 401: 'Sign in again.', 403: 'You are not on this trip.', 404: 'This trip is gone or day-of is not installed.', 422: e?.body?.error === 'code' ? 'That code does not match. Ask the adult to read it again.' : 'Something is missing.', 429: 'Too many tries. Wait a minute, then call the office.' })[e?.status] || 'No connection. Try again in a moment.';

export const loadRuns = async (api, date) => runs(data(await api.get(`${BASE}/runs?date=${enc(date)}`)));
export const loadManifest = async (api, id) => manifest(data(await api.get(`${BASE}/runs/${enc(id)}/manifest`)));

/** Queue item for a write: path + body (key/client are added by the queue). */
export const op = {
  count: (run, leg, counted) => ({ path: `${BASE}/runs/${enc(run)}/legs/${enc(leg)}/count`, body: { counted } }),
  check: (run, dependent, leg, dir) => ({ path: `${BASE}/runs/${enc(run)}/checks`, body: { dependent, leg, dir } }),
  incident: (run, body) => ({ path: `${BASE}/runs/${enc(run)}/incidents`, body }),
};
/** Check-out is online only: the pickup code never touches storage. */
export const checkout = (api, run, body) => api.post(`${BASE}/runs/${enc(run)}/checkout`, body);

// Visits admin endpoints (plugins/visits; mocked in tests from test/fixture.json). Every
// call goes through the shell's client `.api` (CSRF header on POST). Perm visits.view reads;
// forget is owner-only and needs a fresh passkey: a 403 step_up runs `stepUp()`, retry once.
// GET  /p/visits/api/summary?from&to   -> { days: [{ day, n, uniques }], total, uniques, anonymous }
// GET  /p/visits/api/pages?from&to     -> { rows: [{ path, n }] }
// GET  /p/visits/api/referrers?from&to -> { rows: [{ host, n }] }   (host "" = direct / none)
// GET  /p/visits/api/devices?from&to   -> { rows: [{ device, n }] }
// POST /p/visits/api/forget?before=YYYY-MM-DD -> { ok, deleted }    (owner, step-up, audited)
export const BASE = '/p/visits/api';
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const num = (v) => (Number.isSafeInteger(v) && v > 0 ? v : 0);
const str = (v) => (typeof v === 'string' ? v : '');
const q = (r) => `from=${encodeURIComponent(r.from)}&to=${encodeURIComponent(r.to)}`;

/** One summary, cleaned: days sorted, junk rows dropped, totals recomputed if absent. */
export function summary(v) {
  const days = (Array.isArray(v?.days) ? v.days : [])
    .filter((d) => DAY.test(str(d?.day)))
    .map((d) => ({ day: d.day, n: num(d.n), uniques: Math.min(num(d.uniques), num(d.n)) }))
    .sort((a, b) => (a.day < b.day ? -1 : a.day > b.day ? 1 : 0));
  const sum = (k) => days.reduce((t, d) => t + d[k], 0);
  return {
    days,
    total: Number.isSafeInteger(v?.total) ? num(v.total) : sum('n'),
    uniques: Number.isSafeInteger(v?.uniques) ? num(v.uniques) : sum('uniques'),
    anonymous: num(v?.anonymous),
  };
}

/** Table rows as { key, n }, biggest first (ties by key), keyed by `field`. */
export function rows(v, field) {
  return (Array.isArray(v?.rows) ? v.rows : [])
    .map((r) => ({ key: str(r?.[field]), n: num(r?.n) }))
    .filter((r) => r.n > 0)
    .sort((a, b) => b.n - a.n || (a.key < b.key ? -1 : a.key > b.key ? 1 : 0));
}

/** Everything the panel shows for one range, fetched in parallel. */
export async function load(api, range) {
  const [s, p, r, d] = await Promise.all(['summary', 'pages', 'referrers', 'devices'].map((k) => api.get(`${BASE}/${k}?${q(range)}`)));
  return { summary: summary(s), pages: rows(p, 'path'), referrers: rows(r, 'host'), devices: rows(d, 'device') };
}

export const needsStepUp = (e) => e?.status === 403 && e?.body?.error === 'step_up';
const cancelled = () => Object.assign(new Error('Passkey confirmation was cancelled, so nothing was forgotten.'), { kind: 'step_up_cancelled' });

/** Forget every daily row before `before` (ISO day). Resolves to the number of rows deleted. */
export async function forget(api, before, stepUp) {
  if (!DAY.test(str(before))) throw Object.assign(new Error('Choose a day first.'), { kind: 'input' });
  const go = () => api.post(`${BASE}/forget?before=${encodeURIComponent(before)}`, {});
  let v;
  try {
    v = await go();
  } catch (e) {
    if (!needsStepUp(e)) throw e;
    if (!(await stepUp())) throw cancelled();
    v = await go();
  }
  return num(v?.deleted);
}

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 401 || (e?.status === 403 && e?.body?.error !== 'step_up')) return 'Only the owner can forget visits.';
  if (e?.status === 400) return 'The server refused that day.';
  return e?.message || 'The request failed.';
}

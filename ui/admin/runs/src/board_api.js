// Booking board + policy client over the runs plugin (web_board*.rs, web_money.rs; perm
// runs.manage). Answers are { ok, data } (errors { ok: false, error, unmet? }); `data()` unwraps.
// The shapes below are the `data`. Money is integer cents, times ms since epoch.
// GET  /p/runs/api/admin/runs/{id}/board -> { run: { id, title, starts, tz, cancelled },
//      checks: [{ id, label, required }], rows: [{ seat, kid, guardian, state,
//      paid: { state: unpaid|partial|paid|refunded|credit, method, cents, total },
//      checks: { [checkId]: { ok, by, at } }, override: { reason, by, at } | null }] }
// POST /p/runs/api/admin/seats/{seat}/checks/{check} { ok } -> row             (logged, who/when)
// POST /p/runs/api/admin/runs/{id}/board/bulk { seats: [seat], check, ok } -> { rows, failed }
// POST /p/runs/api/admin/seats/{seat}/paid { method, amount, note } -> seat   (no amount = due)
// POST /p/runs/api/admin/seats/{seat}/override { reason } -> row
// GET  /p/runs/api/admin/checks -> { checks: [{ id, label, required, on }] }
// PUT  /p/runs/api/admin/checks { checks: [{ id?, label, required, on }] } -> { checks }
// POST /p/runs/api/admin/runs/{id}/rain-check { preview, notify } -> { seats, guardians,
//      credit_cents, refund_cents, notified, next: [{ id, title, starts, tz }] }; preview writes
//      nothing, a repeat cancels nothing more and answers the same totals.
import { data } from './api.js';
import { lines } from './csv.js';
export const BASE = '/p/runs/api/admin';
export const PAID = { unpaid: 'Unpaid', partial: 'Partial', paid: 'Paid', refunded: 'Refunded', credit: 'Credit' };
export const STATE = { held: 'Held', pending_checks: 'Pending checks', confirmed: 'Confirmed', waitlisted: 'Waitlisted', cancelled: 'Cancelled', rain_checked: 'Rain-checked' };
export const FILTERS = [{ value: 'all', label: 'All' }, { value: 'checks', label: 'Needs checks' }, { value: 'unpaid', label: 'Not paid' }, { value: 'confirmed', label: 'Confirmed' }];
const str = (v, n = 120) => (typeof v === 'string' ? v.trim().slice(0, n) : '');
const nat = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const okId = (v) => typeof v === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(v);
const arr = (v) => (Array.isArray(v) ? v : []);
const enc = encodeURIComponent;
const post = async (api, url, body) => data(await api.post(url, body)); // full URL at each call: ui_parity reads them

const mark = (m) => (m && typeof m === 'object' ? { ok: m.ok === true, by: str(m.by, 60), at: nat(m.at) } : { ok: false, by: '', at: 0 });
export const checks = (v) => arr(v?.checks).filter((c) => okId(c?.id)).map((c) => ({ id: c.id, label: str(c.label, 40) || c.id, required: c.required === true, on: c.on !== false }));
export function row(r, ids) {
  const p = r?.paid || {};
  return {
    seat: r.seat, kid: str(r.kid, 60) || 'Child', guardian: str(r.guardian, 80), state: STATE[r.state] ? r.state : 'held',
    paid: { state: PAID[p.state] ? p.state : 'unpaid', method: str(p.method, 20), cents: nat(p.cents), total: nat(p.total) },
    checks: Object.fromEntries(ids.map((id) => [id, mark(r.checks?.[id])])),
    override: r.override?.reason ? { reason: str(r.override.reason, 200), by: str(r.override.by, 60), at: nat(r.override.at) } : null,
  };
}
export function board(v) {
  const cs = checks(v).filter((c) => c.on);
  const ids = cs.map((c) => c.id);
  const r = v?.run || {};
  return {
    run: { id: str(r.id, 64), title: str(r.title, 80) || 'Run', starts: nat(r.starts), tz: str(r.tz, 40) || 'UTC', cancelled: r.cancelled === true },
    checks: cs, rows: arr(v?.rows).filter((x) => okId(x?.seat)).map((x) => row(x, ids)),
  };
}

/** Required checks still red on a row (an override clears them). */
export const missing = (r, cs) => (r.override ? [] : cs.filter((c) => c.required && !r.checks[c.id]?.ok));
export function filter(rows, cs, f) {
  if (f === 'checks') return rows.filter((r) => missing(r, cs).length && !['cancelled', 'rain_checked'].includes(r.state));
  if (f === 'unpaid') return rows.filter((r) => r.paid.state === 'unpaid' || r.paid.state === 'partial');
  if (f === 'confirmed') return rows.filter((r) => r.state === 'confirmed');
  return rows;
}

export const SORTS = [{ value: 'booked', label: 'Booked' }, { value: 'name', label: 'Name' }, { value: 'status', label: 'Status' }, { value: 'balance', label: 'Balance' }];
const RANK = Object.keys(STATE);
export const owed = (r) => Math.max(0, r.paid.total - r.paid.cents);
/** Rows whose child or guardian name holds `q` (case-folded), sorted booked order (server), by name, status or most owed. */
export function view(rows, q = '', by = 'booked') {
  const t = String(q).trim().toLowerCase();
  const name = (a, b) => a.kid.localeCompare(b.kid) || a.guardian.localeCompare(b.guardian);
  const cmp = by === 'status' ? (a, b) => RANK.indexOf(a.state) - RANK.indexOf(b.state) || name(a, b)
    : by === 'balance' ? (a, b) => owed(b) - owed(a) || name(a, b) : by === 'name' ? name : () => 0;
  return rows.filter((r) => !t || `${r.kid} ${r.guardian}`.toLowerCase().includes(t)).sort(cmp);
}

/** CSV of the board; cells that a spreadsheet would run as a formula get a leading quote. */
export function csv(b, rows = b.rows) {
  const head = ['Child', 'Guardian', 'Status', 'Paid', 'Method', 'Paid cents', 'Total cents', ...b.checks.map((c) => c.label), 'Override'];
  const body = rows.map((r) => [r.kid, r.guardian, STATE[r.state], PAID[r.paid.state], r.paid.method, r.paid.cents, r.paid.total,
    ...b.checks.map((c) => (r.checks[c.id]?.ok ? `yes ${r.checks[c.id].by}` : 'no')), r.override?.reason || '']);
  return lines([head, ...body]);
}

export const loadBoard = async (api, run) => board(data(await api.get(`${BASE}/runs/${enc(run)}/board`)));
// The board answers kid + guardian ids; names come from the households list (household view
// perm: GET -> { rows: [{ id, guardian, kids: [{ id, name }] }] }). Without it (403, not installed) the ids stay, so the board still works.
export const HOUSEHOLDS = '/p/household/api/admin/households';
export async function loadNames(api) {
  const out = {};
  try {
    const v = await api.get(HOUSEHOLDS); // household answers bare { rows }, not { ok, data }
    for (const h of arr((v?.rows ? v : data(v))?.rows)) {
      if (okId(h?.id) && str(h.guardian, 80)) out[h.id] = str(h.guardian, 80);
      for (const k of arr(h?.kids)) if (okId(k?.id) && str(k.name, 60)) out[k.id] = str(k.name, 60);
    }
  } catch { /* names are a nicety */ }
  return out;
}
export const named = (r, n) => ({ ...r, kid: n[r.kid] || r.kid, guardian: n[r.guardian] || r.guardian });
export const setCheck = (api, seat, check, ok) => post(api, `${BASE}/seats/${enc(seat)}/checks/${enc(check)}`, { ok });
export const bulkCheck = (api, run, seats, check, ok) => post(api, `${BASE}/runs/${enc(run)}/board/bulk`, { seats, check, ok });
export const markSeatPaid = (api, seat, body) => post(api, `${BASE}/seats/${enc(seat)}/paid`, body);
export const override = (api, seat, reason) => post(api, `${BASE}/seats/${enc(seat)}/override`, { reason });
export const loadChecks = async (api) => checks(data(await api.get(`${BASE}/checks`)));
export const saveChecks = async (api, list) => checks(data(await api.put(`${BASE}/checks`, { checks: list })));
/** Normalize a rain-check answer (the plugin's RainOut). */
export const rainOut = (v) => ({ seats: nat(v?.seats), guardians: nat(v?.guardians), credit: nat(v?.credit_cents), notified: nat(v?.notified),
  next: arr(v?.next).filter((n) => okId(n?.id)).map((n) => ({ id: n.id, title: str(n.title, 80), starts: nat(n.starts), tz: str(n.tz, 40) || 'UTC' })) });
/** Who a rain check would affect; writes nothing. */
export const rainPreview = async (api, run) => rainOut(await post(api, `${BASE}/runs/${enc(run)}/rain-check`, { preview: true }));
export async function rainCheck(api, run, stepUp) {
  const go = async () => rainOut(await post(api, `${BASE}/runs/${enc(run)}/rain-check`, { preview: false, notify: true }));
  try { return await go(); } catch (e) { if (e?.status === 403 && e?.body?.error === 'step_up' && (await stepUp())) return go(); throw e; }
}

// Cancel/credit policy (DD-34): admin data, versioned; hidden from the public until published.
// NOT SERVED YET (test/routes.js MISSING): the core (policy.rs) has no web routes.
// GET  /p/runs/api/admin/policy -> { rules: { cutoff_hours, early, late, no_show, credit_months },
//      text, version, published, versions: [{ version, at, by, published }] }
// PUT  /p/runs/api/admin/policy { rules, text } -> same (a new unpublished version)
// POST /p/runs/api/admin/policy/publish { version } -> same           (step-up 403 -> retry once)
export const EARLY = [{ value: 'refund_or_credit', label: 'Refund or credit' }, { value: 'credit', label: 'Credit only' }, { value: 'refund', label: 'Refund only' }];
export const LATE = [{ value: 'credit', label: 'Credit only' }, { value: 'none', label: 'Nothing back' }];
export const NOSHOW = [{ value: 'none', label: 'Nothing back' }, { value: 'credit', label: 'Credit' }];
const pick = (v, opts, d) => (opts.some((o) => o.value === v) ? v : d);
export function policy(v) {
  const r = v?.rules || {};
  return {
    rules: { cutoff_hours: nat(r.cutoff_hours) || 48, early: pick(r.early, EARLY, 'refund_or_credit'), late: pick(r.late, LATE, 'credit'), no_show: pick(r.no_show, NOSHOW, 'none'), credit_months: nat(r.credit_months) || 12 },
    text: str(v?.text, 4000), version: nat(v?.version), published: v?.published === true,
    versions: arr(v?.versions).map((x) => ({ version: nat(x?.version), at: nat(x?.at), by: str(x?.by, 60), published: x?.published === true })).filter((x) => x.version),
  };
}
/** Policy form -> { body } or { err: { field: words } }. */
export function checkPolicy(f) {
  const err = {};
  const h = Number(f.cutoff_hours);
  if (!Number.isInteger(h) || h < 0 || h > 720) err.cutoff_hours = 'Hours is a whole number from 0 to 720.';
  const m = Number(f.credit_months);
  if (!Number.isInteger(m) || m < 1 || m > 60) err.credit_months = 'Months is a whole number from 1 to 60.';
  if (str(f.text, 4000).length < 20) err.text = 'Write the policy parents will see (at least a sentence).';
  if (Object.keys(err).length) return { err };
  return { body: { rules: { cutoff_hours: h, early: f.early, late: f.late, no_show: f.no_show, credit_months: m }, text: str(f.text, 4000) } };
}
export const loadPolicy = async (api) => policy(data(await api.get(`${BASE}/policy`)));
export const savePolicy = async (api, body) => policy(data(await api.put(`${BASE}/policy`, body)));
export async function publishPolicy(api, version, stepUp) {
  const go = () => post(api, `${BASE}/policy/publish`, { version });
  try { return policy(await go()); } catch (e) { if (e?.status === 403 && e?.body?.error === 'step_up' && (await stepUp())) return policy(await go()); throw e; }
}

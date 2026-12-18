// Crew admin (DD-11 over DD-10's contract; mocked in tests until the routes land). Members
// (optional user link), a tier (names are settings), certs with expiry, crew per run with a
// role. Expired (or expiring by the run day) = not assignable: the server refuses with 409.
// GET    {B}/roster                 -> { tiers: { adult, junior }, kinds: [{ kind, label }], roles: [r],
//                                       members: [{ id, name, tier, phone, certs: [{ id, kind, expires }] }] }
// POST   {B}/members { name, tier, phone }       -> member
// POST   {B}/members/{id}/certs { kind, expires } -> cert
// GET    {B}/runs                   -> { runs: [{ id, title, day, min_adults, fit_adults, crew: [{ member, role }] }] }
// POST   {B}/runs/{run}/crew { member, role }    -> { crew }   (409 { error: 'not_assignable', why })
// DELETE {B}/runs/{run}/crew/{member}            -> { crew, overbooked }   (seats over the new cap: flagged, never cancelled)
// Edit, archive/restore and rules (A2-07): src/edit.js.
export const BASE = '/p/crew/api';
const ID = /^[A-Za-z0-9_-]{1,64}$/;
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const str = (v, n = 80) => (typeof v === 'string' ? v.slice(0, n) : '');
const arr = (v) => (Array.isArray(v) ? v : []);
const ok = (v) => ID.test(str(v));
const bad = (msg) => Object.assign(new Error(msg), { kind: 'input' });
const enc = encodeURIComponent;

const cert = (c) => ({ id: String(c.id), kind: str(c.kind, 32), expires: DAY.test(str(c.expires)) ? c.expires : '' });
export const member = (m) => ({ id: String(m.id), name: str(m.name) || 'Unnamed', tier: m.tier === 'junior' ? 'junior' : 'adult', phone: str(m.phone, 32), archived: m.archived === true, certs: arr(m.certs).filter((c) => ok(c?.id)).map(cert) });
const crew = (v) => arr(v).filter((a) => ok(a?.member)).map((a) => ({ member: a.member, role: str(a.role, 32) || 'crew' }));
const count = (n, none) => (Number.isSafeInteger(n) && n >= 0 ? n : none);
// fit: adults whose certs hold on the run day, counted by the server (null = not sent).
export const run = (r) => ({ id: String(r.id), title: str(r.title) || 'Run', day: DAY.test(str(r.day)) ? r.day : '', min: count(r.min_adults, 0), fit: count(r.fit_adults, null), crew: crew(r.crew) });
const byName = (a, b) => a.name.localeCompare(b.name);

/** Roster, cleaned: members by name, tier labels and cert kinds with fallbacks. */
export function roster(v) {
  const t = v?.tiers ?? {};
  const kinds = arr(v?.kinds).filter((k) => /^[a-z0-9_-]{1,32}$/.test(str(k?.kind))).map((k) => ({ value: k.kind, label: str(k.label, 40) || k.kind }));
  const roles = arr(v?.roles).map((r) => str(r, 32)).filter(Boolean);
  return {
    tiers: { adult: str(t.adult, 24) || 'Adult', junior: str(t.junior, 24) || 'Junior' },
    kinds,
    roles: roles.length ? roles : ['lead', 'crew'],
    members: arr(v?.members).filter((m) => ok(m?.id)).map(member).sort(byName),
  };
}
export const runs = (v) => arr(v?.runs).filter((r) => ok(r?.id)).map(run).sort((a, b) => (a.day < b.day ? -1 : a.day > b.day ? 1 : 0));

export async function load(api) {
  const [r, u] = await Promise.all([api.get(`${BASE}/roster`), api.get(`${BASE}/runs`)]);
  return { ...roster(r), runs: runs(u) };
}

export async function addMember(api, { name, tier, phone }) {
  if (!str(name).trim()) throw bad('Give the member a name.');
  return member(await api.post(`${BASE}/members`, { name: name.trim(), tier: tier === 'junior' ? 'junior' : 'adult', phone: str(phone, 32).trim() }));
}
export async function addCert(api, id, { kind, expires }) {
  if (!kind) throw bad('Pick a certificate.');
  if (!DAY.test(str(expires))) throw bad('Pick the expiry day.');
  return cert(await api.post(`${BASE}/members/${enc(id)}/certs`, { kind, expires }));
}
export const assign = async (api, runId, memberId, role) => crew((await api.post(`${BASE}/runs/${enc(runId)}/crew`, { member: memberId, role }))?.crew);
export async function unassign(api, runId, memberId) {
  const v = await api.del(`${BASE}/runs/${enc(runId)}/crew/${enc(memberId)}`);
  return { crew: crew(v?.crew), overbooked: Number.isSafeInteger(v?.overbooked) && v.overbooked > 0 ? v.overbooked : 0 };
}

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 409) return str(e.body?.why, 200) || 'This member cannot be assigned to that run.';
  if (e?.status === 401 || e?.status === 403) return 'Your account cannot change the crew.';
  if (e?.status === 400) return 'The server refused that.';
  return e?.message || 'The request failed.';
}

// Crew edit + rules (BURN-DOUBLE-A2-07). Nothing is deleted: archive keeps the member, their
// certs and run rows, but the server stops counting or assigning them.
// POST {B}/members/{id} { name, tier, phone }  -> member
// POST {B}/members/{id}/archive | /restore      -> { member, trips: [{ id, title, day, cap, overbooked }] }
// GET  {B}/rules                                -> rules
// PUT  {B}/rules  rules                         -> rules (422 { error: 'invalid' } when refused; nothing written)
// rules = { ratio, junior_weight, min_adults, tier_adult, tier_junior, kinds: [{ kind, label }], required: [kind], roles: [r] }
import { BASE, member } from './api.js';

const enc = encodeURIComponent;
const bad = (msg) => Object.assign(new Error(msg), { kind: 'input' });
const str = (v, n = 80) => (typeof v === 'string' ? v.slice(0, n) : '');
const arr = (v) => (Array.isArray(v) ? v : []);
const int = (v) => (Number.isSafeInteger(v) ? v : 0);
const SLUG = /^[a-z0-9_-]{1,32}$/;
const LABEL = (s) => s.trim().length > 0 && s.trim().length <= 60 && !/[,:\n]/.test(s);
const trip = (t) => ({ id: String(t?.id), title: str(t?.title) || 'Run', day: str(t?.day, 10), cap: int(t?.cap), overbooked: int(t?.overbooked) });

export async function editMember(api, id, { name, tier, phone }) {
  if (!str(name).trim()) throw bad('Give the member a name.');
  return member(await api.post(`${BASE}/members/${enc(id)}`, { name: name.trim(), tier: tier === 'junior' ? 'junior' : 'adult', phone: str(phone, 32).trim() }));
}
/** Archive (`on`) or restore: the member and the upcoming trips they are still on. */
export async function archive(api, id, on) {
  const v = await api.post(`${BASE}/members/${enc(id)}/${on ? 'archive' : 'restore'}`, {});
  return { member: member(v?.member ?? {}), trips: arr(v?.trips).map(trip) };
}

/** Rules from the server, cleaned for the form (numbers as text for li-input). */
export function rules(v) {
  return {
    ratio: String(int(v?.ratio)),
    junior_weight: String(int(v?.junior_weight)),
    min_adults: String(int(v?.min_adults)),
    tier_adult: str(v?.tier_adult, 60),
    tier_junior: str(v?.tier_junior, 60),
    kinds: arr(v?.kinds).map((k) => ({ kind: str(k?.kind, 32), label: str(k?.label, 60), required: arr(v?.required).includes(k?.kind) })),
    roles: arr(v?.roles).map((r) => str(r, 32)).filter(Boolean).join(', '),
  };
}
export const getRules = async (api) => rules(await api.get(`${BASE}/rules`));

const num = (s, lo, hi) => (/^\d{1,3}$/.test(String(s).trim()) && +s >= lo && +s <= hi ? +s : null);
/** The form as the server's document, or the first problem in plain words (same rules as the server). */
export function check(f) {
  const out = { ratio: num(f.ratio, 1, 50), junior_weight: num(f.junior_weight, 0, 50), min_adults: num(f.min_adults, 1, 20) };
  if (out.ratio === null) return { error: 'Kids per adult must be a whole number from 1 to 50.' };
  if (out.junior_weight === null) return { error: 'Kids per junior must be a whole number from 0 to 50.' };
  if (out.min_adults === null) return { error: 'Minimum adults must be a whole number from 1 to 20.' };
  if (!LABEL(f.tier_adult) || !LABEL(f.tier_junior)) return { error: 'Give both tiers a name (no commas or colons).' };
  const kinds = f.kinds.map((k) => ({ kind: k.kind.trim(), label: k.label.trim() }));
  if (kinds.some((k) => !SLUG.test(k.kind))) return { error: 'Certificate codes use a-z, 0-9, - and _ only.' };
  if (kinds.some((k) => !LABEL(k.label))) return { error: 'Give each certificate a name (no commas or colons).' };
  if (new Set(kinds.map((k) => k.kind)).size !== kinds.length) return { error: 'Two certificates share a code.' };
  const roles = f.roles.split(',').map((r) => r.trim()).filter(Boolean);
  if (!roles.length || roles.some((r) => !SLUG.test(r)) || new Set(roles).size !== roles.length) return { error: 'List the roles, separated by commas (a-z, 0-9, - and _).' };
  const required = f.kinds.filter((k) => k.required).map((k) => k.kind.trim());
  return { doc: { ...out, tier_adult: f.tier_adult.trim(), tier_junior: f.tier_junior.trim(), kinds, required, roles } };
}
export async function saveRules(api, form) {
  const { doc, error } = check(form);
  if (error) throw bad(error);
  return rules(await api.put(`${BASE}/rules`, doc));
}

// Staff household endpoints (DD-03 over DD-02's contract; mocked in tests). Calls go through
// the shell's client `.api` (CSRF on POST). Lists carry flags only (perm household.view);
// sealed detail needs household.medical.view AND a typed reason, logged per read server-side.
// GET  /p/household/api/admin/households?q= -> { rows: [{ id, guardian, kids: [{ id, name,
//      birth_year, has_allergy, dietary: [tag], has_notes, has_photo }], contacts, pickups }] }
// POST /p/household/api/admin/dependents/{id}/medical { reason } -> { notes, logged_at }
export const BASE = '/p/household/api/admin';
const ID = /^[A-Za-z0-9_-]{1,64}$/;
const str = (v, n = 120) => (typeof v === 'string' ? v.slice(0, n) : '');
const n0 = (v) => (Number.isSafeInteger(v) && v > 0 ? v : 0);
const okId = (v) => ID.test(String(v ?? ''));
export const REASON_MIN = 8;

/** One kid, cleaned; `flags` is what a list may show. */
function kid(k) {
  const dietary = (Array.isArray(k.dietary) ? k.dietary : []).filter((t) => typeof t === 'string' && /^[a-z-]{2,24}$/.test(t));
  const flags = [...(k.has_allergy === true ? ['allergy'] : []), ...dietary, ...(k.has_notes === true ? ['notes'] : [])];
  return { id: String(k.id), name: str(k.name, 60) || 'Unnamed', year: n0(k.birth_year), allergy: k.has_allergy === true, notes: k.has_notes === true, photo: k.has_photo === true, dietary, flags };
}

/** Households, cleaned: junk dropped; `warn` lists what is missing for pickup day. */
export function households(v) {
  return (Array.isArray(v?.rows) ? v.rows : []).filter((r) => okId(r?.id)).map((r) => {
    const kids = (Array.isArray(r.kids) ? r.kids : []).filter((k) => okId(k?.id)).map(kid);
    const contacts = Number.isSafeInteger(r.contacts) ? r.contacts : 0;
    const pickups = Number.isSafeInteger(r.pickups) ? r.pickups : 0;
    const warn = [...(contacts ? [] : ['no emergency contact']), ...(pickups ? [] : ['no pickup person'])];
    return { id: String(r.id), guardian: str(r.guardian, 80) || 'Unnamed guardian', kids, contacts, pickups, warn };
  });
}

export const load = async (api, q = '') => households(await api.get(`${BASE}/households?q=${encodeURIComponent(str(q, 80).trim())}`));

/** Read one kid's sealed notes with a reason (logged by the server per read). */
export async function medical(api, id, reason) {
  const r = str(reason, 300).trim();
  if (r.length < REASON_MIN) throw Object.assign(new Error(`Give a reason of at least ${REASON_MIN} characters; it is logged with your name.`), { kind: 'input' });
  if (!okId(id)) throw Object.assign(new Error('Unknown kid.'), { kind: 'input' });
  const v = await api.post(`${BASE}/dependents/${encodeURIComponent(id)}/medical`, { reason: r });
  return { notes: str(v?.notes, 4000), at: str(v?.logged_at, 20) };
}

/** Why a call failed, in plain words. */
export function why(e, what = 'household') {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 401 || e?.status === 403) return what === 'medical' ? 'You need the medical view permission to read sealed notes.' : 'You need the household view permission for this.';
  if (e?.status === 404) return 'That kid is no longer on file.';
  if (e?.status === 429) return 'Too many reads. Wait a minute.';
  return e?.message || 'The request failed.';
}

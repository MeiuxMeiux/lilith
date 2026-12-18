// Household contract for the guardian portal (DD-03 over DD-02's /p/household/api; mocked in
// tests until the plugin lands). Lists carry flags only: sealed notes are write-only here.
// GET  me -> { dependents: [{ id, display_name, birth_year, has_allergy, dietary: [tag],
//        has_notes, photo: { consent_by, consent_at } | null }], contacts: [{ id, name, phone,
//        relation }], pickups: [{ id, name, relation, has_photo, active }] }
// POST dependents { display_name, birth_year, has_allergy, dietary } -> { id }
// PUT  dependents/<id>/notes { notes } -> { ok }               (sealed; replace, never read)
// POST dependents/<id>/photo?consent=1 (image body)  -> { ok }  (refused without consent)
// POST contacts { name, phone, relation } -> { id };  DELETE contacts/<id>
// POST pickups { name, relation } -> { id, code }  (code shown once; only its hash is kept)
// POST pickups/<id>/photo (image body) -> { ok };    POST pickups/<id>/revoke -> { ok }
import { csrf } from './csrf.js';
export const API = '/p/household/api/';
export const DIETARY = ['vegetarian', 'vegan', 'halal', 'kosher', 'gluten-free', 'dairy-free', 'nut-free'];
export const ERR = {
  sign_in: 'Sign in to manage your household.',
  not_guardian: 'This account cannot change that person.',
  consent_required: 'Tick the consent switch before adding a photo of your child.',
  too_large: 'That photo is too large. Pick one under 8 MB.',
  bad_type: 'That file is not a photo. Use a JPEG, PNG or WebP.',
  invalid: 'Something here is missing or too long. Check it and try again.',
};
const STATUS = { 401: ERR.sign_in, 403: ERR.not_guardian, 413: ERR.too_large, 415: ERR.bad_type, 422: ERR.invalid, 429: 'Too many tries. Wait a minute and try again.' };
const ID = /^[A-Za-z0-9_-]{1,64}$/;
const str = (v, n = 120) => (typeof v === 'string' ? v.trim().slice(0, n) : '');
const year = (v) => (Number.isInteger(v) && v >= 1900 && v <= 2100 ? v : 0);
const list = (v) => (Array.isArray(v) ? v : []).filter((x) => x && ID.test(String(x.id ?? '')));

/** Clean the GET answer; junk rows are dropped, unknown dietary tags ignored. */
export function spec(v) {
  return {
    kids: list(v?.dependents).map((d) => ({
      id: String(d.id), name: str(d.display_name, 60) || 'Unnamed', year: year(d.birth_year),
      allergy: d.has_allergy === true, notes: d.has_notes === true,
      dietary: (Array.isArray(d.dietary) ? d.dietary : []).filter((t) => DIETARY.includes(t)),
      photo: d.photo && typeof d.photo === 'object' ? { by: str(d.photo.consent_by, 80), at: str(d.photo.consent_at, 10) } : null,
    })),
    contacts: list(v?.contacts).map((c) => ({ id: String(c.id), name: str(c.name, 80), phone: str(c.phone, 32), relation: str(c.relation, 40) })),
    pickups: list(v?.pickups).filter((p) => p.active !== false).map((p) => ({ id: String(p.id), name: str(p.name, 80), relation: str(p.relation, 40), photo: p.has_photo === true })),
  };
}

/** Birth years offered: this year back to 18 years ago, newest first. */
export const years = (now = new Date()) => Array.from({ length: 19 }, (_, i) => now.getUTCFullYear() - i);

/** A loose phone check: digits, spaces, + ( ) - and 7..20 digits. */
export const phoneOk = (p) => /^[+()\d\s-]{7,32}$/.test(p) && (p.match(/\d/g) || []).length >= 7 && (p.match(/\d/g) || []).length <= 20;

/** One call; resolves { j } or { t: plain-words refusal }. Photos go as raw bytes. */
export async function call(el, method, path, body) {
  const blob = typeof Blob !== 'undefined' && body instanceof Blob;
  const headers = { accept: 'application/json', 'x-csrf-token': await csrf(el) };
  if (body !== undefined) headers['content-type'] = blob ? body.type || 'application/octet-stream' : 'application/json';
  try {
    const r = await fetch(API + path, { method, credentials: 'same-origin', headers, body: body === undefined ? undefined : blob ? body : JSON.stringify(body) });
    const j = await r.json().catch(() => ({}));
    return r.ok ? { j } : { t: ERR[j.error] || STATUS[r.status] || `Not saved (${r.status}). Try again.` };
  } catch {
    return { t: 'You seem to be offline: nothing was saved.' };
  }
}

/** Client-side photo check before upload (the server re-encodes and checks again). */
export function photoOk(f) {
  if (!f || !/^image\/(jpeg|png|webp)$/.test(f.type)) return ERR.bad_type;
  if (f.size > 8 * 1024 * 1024) return ERR.too_large;
  return '';
}

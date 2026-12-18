// Staff profile endpoints (DD-37 over DD-36's contract; mocked in tests until the routes land).
// Everything here is staff-only: parents never see notes, tags, the timeline or the audit.
// The server logs every profile view, change and file open (household_access_log).
// GET  {P}                          -> { id, kind, name, guardian?: {id, name}, consent_photo, tags: [t],
//                                      tag_options: [t], notes: [note], files: [file], timeline: [ev], viewers: [row] }
// POST {P}/notes { body, pinned }   -> note { id, body, author, at, pinned }
// PUT  {P}/notes/{nid} { pinned }   -> note
// PUT  {P}/tags { tags }            -> { tags }
// POST {P}/files multipart file+kind -> file { id, name, kind, size, at, by }   (kid photo: 409 without consent)
// POST {P}/files/{fid}/open {}      -> { url, logged_at }   (short-lived private URL; read logged)
// where {P} = /p/household/api/admin/profiles/{guardian|kid}/{id}
import { BASE } from './api.js';

const ID = /^[A-Za-z0-9_-]{1,64}$/;
const TAG = /^[a-z0-9][a-z0-9 -]{0,23}$/;
export const KINDS = ['guardian', 'kid'];
export const FILE_KINDS = ['photo', 'id', 'doc'];
export const EVENTS = ['booking', 'payment', 'check', 'message', 'note', 'checkin', 'checkout', 'incident'];
export const NOTE_MAX = 2000;
export const FILE_MAX = 8 * 1024 * 1024;
export const ACCEPT = '.jpg,.jpeg,.png,.webp,.pdf';
const str = (v, n = 120) => (typeof v === 'string' ? v.slice(0, n) : '');
const ok = (v) => ID.test(String(v ?? ''));
const arr = (v) => (Array.isArray(v) ? v : []);
const bad = (msg) => Object.assign(new Error(msg), { kind: 'input' });
const at = (v) => str(v, 25);
const byTime = (a, b) => (a.at < b.at ? 1 : a.at > b.at ? -1 : 0);

export const path = (kind, id) => {
  if (!KINDS.includes(kind) || !ok(id)) throw bad('Unknown profile.');
  return `${BASE}/profiles/${kind}/${encodeURIComponent(id)}`;
};
export const tag = (t) => (typeof t === 'string' ? t.trim().toLowerCase().replace(/\s+/g, ' ') : '');
const tags = (v) => [...new Set(arr(v).map(tag).filter((t) => TAG.test(t)))];

export const note = (n) => ({ id: String(n.id), body: str(n.body, NOTE_MAX), author: str(n.author, 60) || 'Staff', at: at(n.at), pinned: n.pinned === true });
/** Pinned first, then newest first. */
export const notes = (v) => arr(v).filter((n) => ok(n?.id)).map(note).sort((a, b) => (a.pinned === b.pinned ? byTime(a, b) : a.pinned ? -1 : 1));
export const file = (f) => ({ id: String(f.id), name: str(f.name, 80) || 'file', kind: FILE_KINDS.includes(f.kind) ? f.kind : 'doc', size: Number.isSafeInteger(f.size) && f.size > 0 ? f.size : 0, at: at(f.at), by: str(f.by, 60) });
const event = (e) => ({ type: e.type, text: str(e.text, 200), by: str(e.by, 60), at: at(e.at) });
const viewer = (r) => ({ who: str(r.who, 60) || 'Unknown', action: str(r.action, 40), change: r.change === true, what: str(r.what, 60), at: at(r.at) });

/** One profile, cleaned: junk rows dropped, lists newest first. */
export function profile(v) {
  if (!ok(v?.id) || !KINDS.includes(v?.kind)) throw bad('The profile came back malformed.');
  const g = ok(v.guardian?.id) ? { id: String(v.guardian.id), name: str(v.guardian.name, 80) || 'Guardian' } : null;
  return {
    id: String(v.id), kind: v.kind, name: str(v.name, 80) || 'Unnamed', guardian: g, consent: v.consent_photo === true,
    tags: tags(v.tags), tagOptions: tags([...arr(v.tag_options), ...arr(v.tags)]), notes: notes(v.notes),
    files: arr(v.files).filter((f) => ok(f?.id)).map(file).sort(byTime),
    timeline: arr(v.timeline).filter((e) => EVENTS.includes(e?.type)).map(event).sort(byTime),
    viewers: arr(v.viewers).filter((r) => r && typeof r === 'object').map(viewer).sort(byTime),
  };
}

export const load = async (api, kind, id) => profile(await api.get(path(kind, id)));

export async function addNote(api, kind, id, body, pinned = false) {
  const b = str(body, NOTE_MAX + 1).trim();
  if (!b) throw bad('Write the note first.');
  if (b.length > NOTE_MAX) throw bad(`Notes are at most ${NOTE_MAX} characters.`);
  return note(await api.post(`${path(kind, id)}/notes`, { body: b, pinned: pinned === true }));
}
export async function pin(api, kind, id, nid, pinned) {
  if (!ok(nid)) throw bad('Unknown note.');
  return note(await api.put(`${path(kind, id)}/notes/${encodeURIComponent(nid)}`, { pinned: pinned === true }));
}
export async function saveTags(api, kind, id, list) {
  return tags((await api.put(`${path(kind, id)}/tags`, { tags: tags(list) }))?.tags);
}

/** Upload one file; kid photos need the parent's consent on file (the server re-checks). */
export async function upload(api, p, f, kind) {
  if (!f || typeof f.size !== 'number') throw bad('Choose a file to upload.');
  if (!FILE_KINDS.includes(kind)) throw bad('Pick what the file is.');
  if (f.size > FILE_MAX) throw bad('Files are at most 8 MB.');
  if (p.kind === 'kid' && kind === 'photo' && !p.consent) throw bad('No parent consent for a kid photo on file.');
  const fd = new FormData();
  fd.append('kind', kind);
  fd.append('file', f, f.name);
  return file(await api.json(`${path(p.kind, p.id)}/files`, { method: 'POST', body: fd }));
}
export async function open(api, kind, id, fid) {
  if (!ok(fid)) throw bad('Unknown file.');
  const v = await api.post(`${path(kind, id)}/files/${encodeURIComponent(fid)}/open`, {});
  const url = str(v?.url, 400);
  if (!url.startsWith('/')) throw bad('The file link came back malformed.');
  return { url, at: at(v?.logged_at) };
}

export const size = (n) => (n >= 1048576 ? `${(n / 1048576).toFixed(1)} MB` : `${Math.max(1, Math.round(n / 1024))} KB`);
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 401 || e?.status === 403) return 'You need the household view permission for profiles.';
  if (e?.status === 404) return 'That profile is no longer on file.';
  if (e?.status === 409) return 'No parent consent for a kid photo on file.';
  if (e?.status === 413) return 'Files are at most 8 MB.';
  return e?.message || 'The request failed.';
}

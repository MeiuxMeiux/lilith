// Curtain admin endpoints (plugins/curtain routes.rs; mocked in tests). Every call goes
// through the shell's client `.api` (CSRF header on POST). Owner only (curtain.manage).
// GET  /p/curtain/admin                    -> { state: {on, teaser}, links: [Link] }
// POST /p/curtain/admin/switch {on}        -> { state }
// POST /p/curtain/admin/links {label,hours}-> { link, path }  (the token is in `path`, shown once)
// POST /p/curtain/admin/links/{id}/revoke  -> { revoked }
export const BASE = '/p/curtain/admin';
const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);

/** Link lengths offered (hours), within the server's 1 h .. 90 d clamp. */
export const SPANS = [
  { value: '24', label: '1 day' },
  { value: '168', label: '7 days' },
  { value: '720', label: '30 days' },
];

/** One link row, shape-checked (never a token: the server has none to give). */
export function shape(r) {
  return {
    id: str(r?.id),
    label: str(r?.label),
    created_at: int(r?.created_at),
    expires_at: int(r?.expires_at),
    revoked_at: Number.isSafeInteger(r?.revoked_at) ? r.revoked_at : null,
    uses: int(r?.uses),
  };
}

/** The switch and the links, newest first. */
export async function overview(api) {
  const v = await api.get(BASE);
  const links = (Array.isArray(v?.links) ? v.links : []).map(shape).filter((l) => l.id);
  return { on: v?.state?.on === true, teaser: str(v?.state?.teaser), links: links.reverse() };
}

/** Flip the curtain; resolves to the new on/off. */
export const flip = async (api, on) => (await api.post(`${BASE}/switch`, { on }))?.state?.on === true;

/** Mint a link; resolves to { link, url } with the full shareable URL. */
export async function mint(api, label, hours, origin) {
  const v = await api.post(`${BASE}/links`, { label, hours: Number(hours) });
  return { link: shape(v?.link), url: `${origin}${str(v?.path)}` };
}

/** Revoke one link (one literal route, for the ui_parity scan). */
export const revoke = (api, id) => api.post(`/p/curtain/admin/links/${encodeURIComponent(id)}/revoke`, {});

/** Plain-words state of a link at `now`. */
export function when(l, now) {
  if (l.revoked_at !== null) return 'revoked';
  if (l.expires_at <= now) return 'expired';
  const h = Math.floor((l.expires_at - now) / 3600_000);
  return h < 48 ? `expires in ${h} h` : `expires in ${Math.floor(h / 24)} days`;
}

const SOON = 48 * 3600_000;
/** The link lists, in order: works, ends within 48 hours, ended (revoked or expired). */
export const GROUPS = [
  { key: 'active', label: 'Active' },
  { key: 'soon', label: 'Expiring within 48 hours' },
  { key: 'ended', label: 'Ended' },
];
/** Which list a link sits in at `now` (the 48-hour edge itself counts as expiring). */
export function group(l, now) {
  if (l.revoked_at !== null || l.expires_at <= now) return 'ended';
  return l.expires_at - now <= SOON ? 'soon' : 'active';
}
/** The offered span closest to the link's own (expires - created), for Make a new one. */
export function spanOf(l) {
  const h = (l.expires_at - l.created_at) / 3600_000;
  if (!(h > 0)) return '168';
  return SPANS.reduce((a, b) => (Math.abs(Number(b.value) - h) < Math.abs(Number(a.value) - h) ? b : a)).value;
}

/** Why a call failed, from the HTTP status. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 403 || e?.status === 401) return 'Only the owner can change the curtain.';
  if (e?.status === 404) return 'That link no longer exists.';
  if (e?.status === 400) return 'The server refused that value.';
  return e?.message || 'The request failed.';
}

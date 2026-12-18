// Waivers admin endpoints (DD-04 contract; mocked in tests). Calls go through the shell's
// client `.api` (CSRF on POST). Perm waivers.manage; publish needs a fresh passkey: a 403
// step_up runs `stepUp()` and retries once. Versions are insert-only: edit = new draft.
// Matches plugins/waivers routes_admin.rs (DD-04); errors are { ok: false, error: word }.
// GET  /p/waivers/api/admin/docs -> { docs: [{ id, slug, title, require_latest, versions:
//      [{ n, sha256, body_md, published_at: RFC3339|null, valid_days|null,
//      season_end: YYYY-MM-DD|null }] }] }
// POST /p/waivers/api/admin/docs/{id}/versions { body_md, valid_days | season_end }
//      -> { ok, n }   (422 bad_expiry when neither or both)
// POST /p/waivers/api/admin/docs/{id}/versions/{n}/publish -> { ok }   (403 step_up, audited)
// GET  /p/waivers/api/admin/signatures?doc&q&expiry=all|soon|expired -> { rows: [{ id,
//      dependent, signer, version|null, signed_at, expires_at, revoked }] } (<=500, newest)
// GET  /p/waivers/api/admin/signatures/{id}/pdf  (stored once, never rewritten)
export const BASE = '/p/waivers/api/admin';
const DAY = /^\d{4}-\d{2}-\d{2}$/;
const str = (v) => (typeof v === 'string' ? v : '');
const n0 = (v) => (Number.isSafeInteger(v) && v > 0 ? v : 0);
const okId = (v) => (typeof v === 'string' && /^[A-Za-z0-9_-]{1,64}$/.test(v)) || n0(v) > 0;

/** Docs, cleaned: junk dropped, versions newest first. */
export function docs(v) {
  return (Array.isArray(v?.docs) ? v.docs : []).filter((d) => okId(d?.id)).map((d) => ({
    id: d.id,
    slug: str(d.slug),
    title: str(d.title) || str(d.slug) || 'Untitled',
    versions: (Array.isArray(d.versions) ? d.versions : []).filter((x) => n0(x?.n)).map((x) => ({
      n: x.n,
      sha: str(x.sha256).slice(0, 12),
      body: str(x.body_md),
      published: str(x.published_at),
      days: n0(x.valid_days),
      seasonEnd: DAY.test(str(x.season_end)) ? x.season_end : '',
    })).sort((a, b) => b.n - a.n),
  }));
}

/** The live version = the newest published one. */
export const live = (doc) => doc?.versions.find((x) => x.published) || null;

/** Expiry input check: `{ kind: 'days', days }` or `{ kind: 'season', end }` -> body part. */
export function expiry(e) {
  if (e?.kind === 'season') {
    if (!DAY.test(str(e.end))) throw Object.assign(new Error('Pick the season end day.'), { kind: 'input' });
    return { season_end: e.end };
  }
  const d = Number(e?.days);
  if (!Number.isInteger(d) || d < 1 || d > 3650) throw Object.assign(new Error('Valid days must be 1 to 3650.'), { kind: 'input' });
  return { valid_days: d };
}

export const load = async (api) => docs(await api.get(`${BASE}/docs`));

/** Save a new draft version; resolves to its number. */
export async function draft(api, doc, body, exp) {
  if (!str(body).trim()) throw Object.assign(new Error('The waiver text is empty.'), { kind: 'input' });
  const v = await api.post(`${BASE}/docs/${encodeURIComponent(doc)}/versions`, { body_md: body, ...expiry(exp) });
  return n0(v?.n);
}

export const needsStepUp = (e) => e?.status === 403 && e?.body?.error === 'step_up';

/** Publish version `n` (step-up once when asked). */
export async function publish(api, doc, n, stepUp) {
  const go = () => api.post(`${BASE}/docs/${encodeURIComponent(doc)}/versions/${n0(n)}/publish`, {});
  try {
    return await go();
  } catch (e) {
    if (!needsStepUp(e)) throw e;
    if (!(await stepUp())) throw Object.assign(new Error('Passkey confirmation was cancelled, so nothing was published.'), { kind: 'step_up_cancelled' });
    return go();
  }
}

export const EXPIRY = ['all', 'soon', 'expired'];
/** Signed rows for one doc, filtered by dependent name and expiry. */
export async function signed(api, doc, q = '', exp = 'all') {
  const e = EXPIRY.includes(exp) ? exp : 'all';
  const v = await api.get(`${BASE}/signatures?doc=${encodeURIComponent(doc)}&q=${encodeURIComponent(str(q).trim())}&expiry=${e}`);
  return (Array.isArray(v?.rows) ? v.rows : []).filter((r) => okId(r?.id)).map((r) => ({
    id: r.id, dependent: str(r.dependent), signer: str(r.signer), version: n0(r.version),
    signed: str(r.signed_at).slice(0, 10), expires: str(r.expires_at).slice(0, 10), revoked: !!r.revoked,
  }));
}
export const pdf = (id) => `${BASE}/signatures/${encodeURIComponent(id)}/pdf`;

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 401 || (e?.status === 403 && e?.body?.error !== 'step_up')) return 'You need the waivers permission for this.';
  if (e?.status === 409) return 'Someone else changed this waiver. Reload and try again.';
  if (e?.status === 404) return 'That waiver no longer exists. Reload the list.';
  if (e?.status === 400 || e?.status === 422) return 'The server refused that change.';
  return e?.message || 'The request failed.';
}

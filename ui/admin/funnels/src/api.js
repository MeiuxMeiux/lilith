// Funnel endpoints (plugins/funnels web/{admin,edit,index}.rs; mocked in tests). Every call
// goes through the shell's client `.api` (CSRF header on POST). Answers are { ok, data }.
// GET  /p/funnels/admin/index/list           -> { funnels, starters }   (funnels.view)
// POST /p/funnels/admin/index/new {starter, slug, title}               (funnels.edit)
// GET  /p/funnels/admin/{slug}/detail|stats|leads                      (view | view | leads)
// POST /p/funnels/admin/{slug}/live {live}   -> { live, changed }      (funnels.edit)
// POST /p/funnels/admin/variant/{id}/copy {headline, text, button, consent}  (funnels.edit)
// POST /p/funnels/admin/variant/{id}/duplicate -> { id }               (funnels.edit)
// POST /p/funnels/admin/lead/{id}/status {status}                      (funnels.leads)
// GET  /p/funnels/admin/{slug}/leads/export -> CSV (funnels.leads + a fresh passkey step-up)
export const BASE = '/p/funnels/admin';
const str = (v) => (typeof v === 'string' ? v : '');
const num = (v) => (Number.isFinite(v) ? v : 0);
const arr = (v) => (Array.isArray(v) ? v : []);
const data = (v) => (v && typeof v === 'object' && 'data' in v ? v.data : v);
const at = (slug) => `${BASE}/${encodeURIComponent(slug)}`;
const get = async (api, u) => data(await api.get(u));
const post = async (api, u, b = {}) => data(await api.post(u, b));

export const STATUSES = ['new', 'contacted', 'won', 'lost'];
export const KIND = { landing: 'Landing', capture: 'Sign-up', thank_you: 'Thank you', download: 'Download' };

export async function index(api) {
  const v = await get(api, `${BASE}/index/list`);
  const funnels = arr(v?.funnels).map((f) => ({ slug: str(f?.slug), title: str(f?.title), live: f?.live === true })).filter((f) => f.slug);
  return { funnels, starters: arr(v?.starters).filter((s) => typeof s === 'string') };
}

const variant = (x) => ({
  id: str(x?.id), label: str(x?.label), weight: num(x?.weight), state: x?.state === 'live' ? 'live' : 'draft',
  headline: str(x?.headline), text: str(x?.text), button: str(x?.button), consent: str(x?.consent),
});
export async function detail(api, slug) {
  const v = await get(api, `${at(slug)}/detail`);
  const steps = arr(v?.steps).map((s) => ({ id: str(s?.id), pos: num(s?.pos), kind: str(s?.kind), variants: arr(s?.variants).map(variant) }));
  return { slug: str(v?.slug), title: str(v?.title), steps };
}

/** Per-step numbers keyed by step id: { views, leads, rate, reach }; plus the totals. */
export async function stats(api, slug) {
  const v = await get(api, `${at(slug)}/stats`);
  const by = Object.fromEntries(arr(v?.steps).map((s) => [str(s?.id), { views: num(s?.views), leads: num(s?.leads), rate: num(s?.rate), reach: num(s?.reach) }]));
  return { by, leads: num(v?.leads), conversion: num(v?.conversion) };
}
export async function leads(api, slug) {
  const v = await get(api, `${at(slug)}/leads`);
  return arr(v?.leads).map((l) => ({ id: str(l?.id), email: str(l?.email), status: STATUSES.includes(l?.status) ? l.status : 'new' }));
}

export const create = (api, body) => post(api, `${BASE}/index/new`, body);
export const goLive = (api, slug, live) => post(api, `${at(slug)}/live`, { live });
export const saveCopy = (api, id, c) => post(api, `${BASE}/variant/${encodeURIComponent(id)}/copy`, c);
export const duplicate = (api, id) => post(api, `${BASE}/variant/${encodeURIComponent(id)}/duplicate`);
export const setStatus = (api, id, status) => post(api, `${BASE}/lead/${encodeURIComponent(id)}/status`, { status });

/** Every lead as CSV. On 401 step_up_required the shell client asks for a passkey, then retries once. */
export async function exportLeads(api, slug) {
  const res = await api.request(`${at(slug)}/leads/export`);
  return { name: `${slug}-leads.csv`, blob: await res.blob() };
}
/** Hand a Blob to the browser as one download; false when it cannot download. */
export function save(blob, name) {
  if (typeof URL.createObjectURL !== 'function') return false;
  const a = document.createElement('a');
  a.href = URL.createObjectURL(blob);
  a.download = name;
  a.click();
  URL.revokeObjectURL(a.href);
  return true;
}

/** A web address from a name: lowercase letters, digits and dashes, at most 64. */
export const slugify = (t) => String(t ?? '').toLowerCase().normalize('NFKD').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, 64).replace(/-+$/, '');

/** The new-funnel form as a request body; throws plain words when a field is off. */
export function request(d) {
  const title = String(d.title ?? '').trim();
  const slug = String(d.slug ?? '').trim() || slugify(title);
  if (!d.starter) throw new Error('Pick a starter.');
  if (!title) throw new Error('Give the funnel a name.');
  if (!/^[a-z0-9-]{1,64}$/.test(slug)) throw new Error('The address uses lowercase letters, digits and dashes.');
  return { starter: d.starter, slug, title };
}

/** A 0..1 ratio as a whole percent. */
export const pct = (r) => `${Math.round(num(r) * 100)}%`;

/** Why a call failed, in plain words. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  if (e?.status === 401 || e?.status === 403) return 'Your role cannot do that.';
  if (e?.status === 409) return 'That address is taken. Pick another.';
  if (e?.status === 404) return 'That was not found. It may have been removed.';
  if (e?.status === 422) return 'The server refused that value. Check the words and try again.';
  return e?.message || 'The request failed.';
}

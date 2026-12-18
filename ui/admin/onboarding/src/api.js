// First-run checklist endpoints (DS-64, lilithd owner API, signed in). Calls go through the
// shell's client `.api` (CSRF header on writes). The steps are product data (the product's
// onboarding settings); the server ticks each one from live state.
// GET  /admin/api/onboarding -> {dismissed, steps: [{id, label, hint, panel, done}]}
// POST /admin/api/onboarding/dismiss -> {dismissed: true}
export const BASE = '/admin/api/onboarding';
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const ID = /^[a-z0-9-]{1,48}$/;

export function need(api) {
  if (!api?.get || !api?.post) throw new Error('The admin connection is not ready, so the checklist cannot load.');
  return api;
}

const step = (s) => ({
  id: str(s?.id),
  label: str(s?.label),
  hint: str(s?.hint),
  panel: ID.test(str(s?.panel)) ? s.panel : '',
  done: s?.done === true,
});

export async function steps(api) {
  const d = await need(api).get(BASE);
  const steps = list(d?.steps).map(step).filter((s) => ID.test(s.id) && s.label);
  return { dismissed: d?.dismissed === true, steps };
}

export async function dismiss(api) {
  const d = await need(api).post(`${BASE}/dismiss`, {});
  return d?.dismissed === true;
}

/** The shell route for a panel id (same shape as shell/src/nav.js toHash). */
export const hashFor = (panel) => `#/p/${panel}`;

/** Plain words for a refusal. */
export function why(e) {
  const code = e?.body?.error;
  if (code === 'forbidden') return 'Your account cannot do that.';
  if (code === 'rate_limited') return 'That is a lot at once. Try again in a minute.';
  return e?.message || 'The request failed.';
}

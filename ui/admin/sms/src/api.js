// SMS setup wizard endpoints (W5-12b, plugin mounted at /p/sms; mocked in tests). Calls go
// through the shell's client `.api` (CSRF header on writes). These routes ask for a fresh
// passkey with 403 {"error":"step_up"} (not the client's 401 StepUp), so approve and run
// call the injected `stepUp()` themselves and retry exactly once.
// GET  /admin/setup          -> { plan_hash, approved, steps: [{step, state, label, actions,
//                               once_micros, month_micros, resource}], total: {once_micros, month_micros} }
// POST /admin/setup/approve  {plan_hash} -> ok; 409 sms.stale_plan when the plan moved on
// POST /admin/setup/apply    {} -> { ok, done, ran: [{step, adopted, resource}] }
//   409 {keeper_only, reason: not_wired|live}; 409 sms.not_approved; 402 {sms.budget, due_micros};
//   502 {sms.setup_failed, step, reason, ran}
// Resource ids arrive masked (`***` + last four); anything else is dropped, never shown.
export const BASE = '/p/sms/admin/setup';
export const STATES = ['pending', 'approved', 'applied', 'failed'];
const int = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);

/** A masked resource id exactly as the API returns it, or '' for any other shape. */
export const masked = (v) => (/^\*{3}[^*]{0,4}$/.test(str(v)) ? v : '');

/** The shell client, or a clear error when the panel is mounted without one. */
export function need(api) {
  if (!api?.get || !api?.post) throw new Error('The admin connection is not ready, so SMS setup cannot load.');
  return api;
}

const step = (s) => ({
  step: str(s?.step),
  state: STATES.includes(s?.state) ? s.state : 'pending',
  label: str(s?.label),
  actions: list(s?.actions).map(str).filter(Boolean),
  once: int(s?.once_micros),
  month: int(s?.month_micros),
  resource: masked(s?.resource),
});

export async function status(api) {
  const d = await need(api).get(BASE);
  const t = d?.total ?? {};
  return { hash: str(d?.plan_hash), approved: d?.approved === true, steps: list(d?.steps).map(step), total: { once: int(t.once_micros), month: int(t.month_micros) } };
}

/** True when the server refused for want of a fresh passkey step-up. */
export const needsStepUp = (e) => e?.status === 403 && e?.body?.error === 'step_up';

const cancelled = () => Object.assign(new Error('Passkey confirmation was cancelled, so nothing changed.'), { kind: 'step_up_cancelled' });

/** One write; a 403 step_up runs `stepUp()` and retries exactly once (a second 403 throws). */
async function stepped(go, stepUp) {
  try {
    return await go();
  } catch (e) {
    if (!needsStepUp(e)) throw e;
    if (!(await stepUp())) throw cancelled();
    return go();
  }
}

export const approve = (api, hash, stepUp) => stepped(() => need(api).post(`${BASE}/approve`, { plan_hash: hash }), stepUp);

export async function run(api, stepUp) {
  const d = await stepped(() => need(api).post(`${BASE}/apply`, {}), stepUp);
  return list(d?.ran).map((r) => ({ step: str(r?.step), adopted: r?.adopted === true, resource: masked(r?.resource) }));
}

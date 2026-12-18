// Mail admin endpoints (M8-05a, plugin mounted at /p/mail; mocked in tests). Every call
// goes through the shell's client `.api` (CSRF header on writes, StepUp 401 -> passkey
// prompt + one retry). Addresses arrive masked unless the caller may read them; this
// panel shows them exactly as returned and never unmasks.
// GET  /admin/inbox[?before=id]        -> { items: [{id, from, to, subject, received_ms}], next_before }
// GET  /admin/inbox/:id                -> { id, from, to, subject, text, html_text, received_ms }
// GET  /admin/outbox                   -> { items: [{id, stream, status, subject, to, last_error}] }
// GET  /admin/templates                -> { items: [{name, title, vars: [name]}] }  (404 = plain text only)
// POST /admin/preview  {template, vars, theme}            -> { subject, text }
// POST /admin/compose  {idem_key, to, template?, vars?, subject?, text?} -> { id, created, status, reason }
// POST /admin/broadcasts {list, subject, text}           -> { id, status: 'draft' }
// GET  /admin/broadcasts/:id/dry-run   -> { count, estimate_micros, cap_micros, spent_micros, over_cap, how_to_raise? }
// POST /admin/broadcasts/:id/send      -> { id, status: 'queued', queued }  (over cap: step-up, then refused)
// GET  /admin/deliverability           -> { domain, checks: [{id, title, record_type, host, value, state, how}], note }
export const BASE = '/p/mail/admin';
const int = (v) => (Number.isSafeInteger(v) && v >= 0 ? v : 0);
const str = (v) => (typeof v === 'string' ? v : '');
const list = (v) => (Array.isArray(v) ? v : []);
const id = (n) => {
  if (!Number.isSafeInteger(n) || n <= 0) throw new Error('That item id is not valid.');
  return n;
};

/** The shell client, or a clear error when the panel is mounted without one. */
export function need(api) {
  if (!api?.get || !api?.post) throw new Error('The admin connection is not ready, so mail cannot load.');
  return api;
}

const row = (r) => ({ id: int(r?.id), from: str(r?.from), to: str(r?.to), subject: str(r?.subject), at: int(r?.received_ms) });

export async function inbox(api, before = 0) {
  const d = await need(api).get(`${BASE}/inbox${before ? `?before=${id(before)}` : ''}`);
  return { items: list(d?.items).map(row), next: int(d?.next_before) };
}

/** One stored message: plain text only (text, else the stored text of its HTML part). */
export async function message(api, n) {
  const d = await need(api).get(`${BASE}/inbox/${id(n)}`);
  return { ...row(d), text: str(d?.text) || str(d?.html_text) };
}

export async function outbox(api) {
  const d = await need(api).get(`${BASE}/outbox`);
  return list(d?.items).map((r) => ({ id: int(r?.id), stream: str(r?.stream), status: str(r?.status), subject: str(r?.subject), to: str(r?.to), error: str(r?.last_error) }));
}

/** Templates the server offers; a server without the route means plain text only. */
export async function templates(api) {
  try {
    const d = await need(api).get(`${BASE}/templates`);
    return list(d?.items)
      .map((t) => ({ name: str(t?.name), title: str(t?.title) || str(t?.name), vars: list(t?.vars).map(str).filter(Boolean) }))
      .filter((t) => t.name);
  } catch (e) {
    if (e?.status === 404) return [];
    throw e;
  }
}

export async function preview(api, template, vars, theme = 'dark') {
  const d = await need(api).post(`${BASE}/preview`, { template, vars, theme });
  return { subject: str(d?.subject), text: str(d?.text) };
}

export async function compose(api, body) {
  const d = await need(api).post(`${BASE}/compose`, body);
  return { id: int(d?.id), status: str(d?.status), reason: str(d?.reason) };
}

export async function draft(api, b) {
  const d = await need(api).post(`${BASE}/broadcasts`, b);
  return id(d?.id);
}

export async function dryRun(api, n) {
  const d = await need(api).get(`${BASE}/broadcasts/${id(n)}/dry-run`);
  return { count: int(d?.count), estimate: int(d?.estimate_micros), cap: int(d?.cap_micros), spent: int(d?.spent_micros), over: d?.over_cap === true, raise: str(d?.how_to_raise) };
}

export async function send(api, n) {
  const d = await need(api).post(`${BASE}/broadcasts/${id(n)}/send`, {});
  return int(d?.queued);
}

export async function deliverability(api) {
  const d = await need(api).get(`${BASE}/deliverability`);
  const checks = list(d?.checks).map((c) => ({ id: str(c?.id), title: str(c?.title), type: str(c?.record_type), host: str(c?.host), value: str(c?.value), how: str(c?.how), state: str(c?.state) }));
  return { domain: str(d?.domain), checks, note: str(d?.note) };
}

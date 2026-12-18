// Commerce staff endpoints (W5-03c/W5-04a, plugin mounted at /p/commerce; mocked in tests).
// Every call goes through the shell client `.api` (CSRF header on POST). One literal route
// per get/post line, for the ui_parity scan. Money arrives as integer cents only.
// GET  /p/commerce/admin/orders?state=      -> { orders: [order] }  (fulfil or finance)
// GET  /p/commerce/admin/orders/{id}        -> order + events
// GET  /p/commerce/admin/finance            -> { payments: [order], refunds: [{order, at_ms, total_cents}] }
// GET  /p/commerce/catalog                  -> { currency, products: [{id, title, category, variants: [{id, sku, price_cents}]}] }
// POST /p/commerce/admin/orders/{id}/act    {action: pay | cancel}
// POST /p/commerce/admin/orders/{id}/fulfil {step: start | complete | tracking, text}
// POST /p/commerce/admin/orders/{id}/refund {reason}  (403 {"error":"step_up"} without a fresh step-up)
// POST /p/commerce/admin/variants/{id}/stock {receive, reason}
// order = { order, state, pay, created_ms, lines: [{sku, title, unit_cents, qty}], totals: {..._cents} }
const str = (v) => (typeof v === 'string' ? v : '');
const int = (v) => (Number.isSafeInteger(v) ? v : 0);
const enc = encodeURIComponent;

/** One order, shape-checked (cents stay integers; anything else becomes 0). */
export function shape(o) {
  const t = o?.totals && typeof o.totals === 'object' ? o.totals : {};
  return {
    id: str(o?.order),
    state: str(o?.state),
    pay: str(o?.pay),
    created_ms: int(o?.created_ms),
    lines: (Array.isArray(o?.lines) ? o.lines : []).map((l) => ({ sku: str(l?.sku), title: str(l?.title), unit_cents: int(l?.unit_cents), qty: int(l?.qty) })),
    total_cents: int(t.total_cents),
    events: (Array.isArray(o?.events) ? o.events : []).map((e) => ({ field: str(e?.field), from: str(e?.from), to: str(e?.to), at_ms: int(e?.at_ms) })),
  };
}

const orders = (v) => (Array.isArray(v?.orders) ? v.orders : []).map(shape).filter((o) => o.id);

/** Staff order list, newest first; `state` narrows it ('' = every state but draft). */
export async function list(api, state = '') {
  if (state) return orders(await api.get(`/p/commerce/admin/orders?state=${enc(state)}`));
  return orders(await api.get('/p/commerce/admin/orders'));
}

/** One order with its event trail. */
export async function one(api, id) {
  return shape(await api.get(`/p/commerce/admin/orders/${enc(id)}`));
}

/** Payments (orders with a payment) and refund events. */
export async function finance(api) {
  const v = await api.get('/p/commerce/admin/finance');
  const payments = (Array.isArray(v?.payments) ? v.payments : []).map(shape).filter((o) => o.id);
  const refunds = (Array.isArray(v?.refunds) ? v.refunds : []).map((r) => ({ order: str(r?.order), at_ms: int(r?.at_ms), total_cents: int(r?.total_cents) }));
  return { payments, refunds: refunds.filter((r) => r.order) };
}

/** Sellable products and their active variants. */
export async function catalog(api) {
  const v = await api.get('/p/commerce/catalog');
  return (Array.isArray(v?.products) ? v.products : []).map((p) => ({
    id: str(p?.id),
    title: str(p?.title),
    category: str(p?.category),
    variants: (Array.isArray(p?.variants) ? p.variants : []).map((x) => ({ id: str(x?.id), sku: str(x?.sku), price_cents: int(x?.price_cents) })),
  }));
}

export const act = (api, id, action) => api.post(`/p/commerce/admin/orders/${enc(id)}/act`, { action });
export const fulfil = (api, id, step, text = '') => api.post(`/p/commerce/admin/orders/${enc(id)}/fulfil`, { step, text });
export const receive = (api, id, n, reason) => api.post(`/p/commerce/admin/variants/${enc(id)}/stock`, { receive: n, reason });

/** True when the server refused for want of a fresh passkey step-up. */
export const needsStepUp = (e) => e?.status === 403 && e?.body?.error === 'step_up';

/**
 * Refund one order. A 403 step_up runs `stepUp()` (the shell's li-step-up prompt) and
 * retries exactly once; a cancelled prompt throws `{ kind: 'step_up_cancelled' }`.
 */
export async function refund(api, id, reason, stepUp) {
  const go = () => api.post(`/p/commerce/admin/orders/${enc(id)}/refund`, { reason });
  try {
    return await go();
  } catch (e) {
    if (!needsStepUp(e)) throw e;
    if (!(await stepUp())) throw Object.assign(new Error('Passkey confirmation was cancelled, so nothing was refunded.'), { kind: 'step_up_cancelled' });
    return go();
  }
}

/** Plain words for a failed action, from status and the server's code. */
export function why(e) {
  if (e?.kind && e.kind !== 'http') return e.message;
  const code = str(e?.body?.error);
  if (needsStepUp(e)) return 'Refunds need a fresh passkey confirmation, and it was not given.';
  if (e?.status === 403) return 'Your role cannot do this.';
  if (e?.status === 404) return 'This order no longer exists.';
  if (e?.status === 409 || code.startsWith('commerce.illegal')) return 'The order moved on since you loaded it. Refresh and try again.';
  if (e?.status === 422) return 'The server refused the input. Check it and try again.';
  return e?.message || 'The request failed.';
}

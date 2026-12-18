// Mock commerce staff server (fixture product "Nocturne"), shaped like W5-03c/W5-04a.
// Requests go through the shell's real admin client, so the CSRF header on POST is real.
import { client } from '../../shell/src/api.js';

export const NOW = Date.UTC(2026, 10, 21, 15, 0);
const H = 3600_000;
export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
const line = (title, unit_cents, qty) => ({ sku: `NOC-${title.slice(0, 3).toUpperCase()}`, title, unit_cents, qty });
const order = (id, state, pay, created_ms, total_cents, lines) => ({ order: id, state, pay, created_ms, lines, totals: { total_cents } });
export const ORDERS = [
  order('01F', 'placed', 'pending', NOW - 1 * H, 2500, [line('Nocturne mug', 2500, 1)]),
  order('01E', 'paid', 'captured', NOW - 2 * H, 123405, [line('Nocturne <b>lamp</b>', 61700, 2), line('Wick', 5, 1)]),
  order('01D', 'fulfilling', 'captured', NOW - 26 * H, 4000, [line('Nocturne tee', 2000, 2)]),
  order('01C', 'refund_pending', 'captured', NOW - 27 * H, 1999, [line('Night map', 1999, 1)]),
  order('01B', 'refunded', 'refunded', NOW - 50 * H, 1000, [line('Star chart', 1000, 1)]),
];
export const REFUNDS = [{ order: '01B', at_ms: NOW - 26 * H, total_cents: 1000 }];
export const CATALOG = { currency: 'USD', products: [{ id: 'P1', slug: 'mug', title: 'Nocturne mug', category: 'home', variants: [{ id: 'V1', sku: 'NOC-MUG', options: {}, price_cents: 2500 }] }] };

/** `status` answers every GET with that code; `post` answers POSTs; `stepped` is the step-up state. */
export function server({ orders = ORDERS, status = 200, post = 200, stepped = false } = {}) {
  const s = { calls: [], stepped, stepUps: 0 };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body: init.body ? JSON.parse(init.body) : null });
    if (method === 'GET' && status !== 200) return json({ error: 'forbidden' }, status);
    if (method === 'GET' && (u.startsWith('/p/commerce/admin/orders?') || u === '/p/commerce/admin/orders')) return json({ orders });
    if (method === 'GET' && u === '/p/commerce/admin/finance') return json({ payments: orders.filter((o) => o.pay), refunds: REFUNDS });
    if (method === 'GET' && u === '/p/commerce/catalog') return json(CATALOG);
    const one = /^\/p\/commerce\/admin\/orders\/([^/]+)$/.exec(u);
    if (method === 'GET' && one) return json({ ...orders.find((o) => o.order === one[1]), events: [{ field: 'state', from: 'draft', to: 'placed', at_ms: NOW }] });
    if (method === 'POST' && post !== 200) return json({ error: 'commerce.illegal' }, post);
    if (method === 'POST' && /\/refund$/.test(u) && !s.stepped) return json({ error: 'step_up' }, 403);
    if (method === 'POST') return json({ ok: true });
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}

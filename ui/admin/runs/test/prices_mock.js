// Mock prices routes (A1-08, plugins/runs/src/web_prices.rs + web_money.rs creates): the plugin's
// shapes, enveloped. Coupons come back without codes (the plugin keeps only a hash).
import { json, ok } from './mock.js';

export const PRICES = () => ({
  promos: [{ id: 'seed-launch', name: 'Launch special', kind: 'fixed', value: 10000, run: null, starts_ms: 0, ends_ms: null, active: true }],
  coupons: [{ id: 'c1', kind: 'pct', value: 10, max_uses: null, stacks: true, active: false }],
  addons: [{ id: 'a1', name: 'Snack', mode: 'zone', cents: 0, cap: 4, zones: [['A', 200], ['B', 300]], active: true }],
});

export function pricesServer() {
  const s = { p: PRICES(), n: 0 };
  return {
    s,
    fetch(p, method, body) {
      if (method === 'GET' && p === '/prices') return ok(s.p);
      const a = p.match(/^\/(promos|coupons|addons)\/([^/]+)\/active$/);
      if (method === 'PUT' && a) {
        const row = s.p[a[1]].find((x) => x.id === a[2]);
        if (!row) return json({ ok: false, error: 'not_found' }, 404);
        row.active = body.on === true;
        return ok(null);
      }
      const c = p.match(/^\/(promos|coupons|addons)$/);
      if (method === 'POST' && c) {
        const id = `n${++s.n}`;
        const { code, ...rest } = body;
        s.p[c[1]].push({ ...rest, id, active: true});
        return code !== undefined && !/^[A-Za-z0-9-]{4,64}$/.test(code) ? json({ ok: false, error: 'invalid' }, 422) : ok(id);
      }
      return null;
    },
  };
}

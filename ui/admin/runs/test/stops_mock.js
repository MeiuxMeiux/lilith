// Mock pickup stops (plugins/runs/src/stops.rs shapes): append-only rows, newest first, every
// PUT answers { runs, guardians } like the plugin. /admin/api/users names the fixture admin.
import { json, ok } from './mock.js';

const row = (id, run, s, by = 'u1') => ({ id, run, name: s?.name ?? '', address: s?.address ?? '', at_min: s?.at_min ?? 0, cleared: !s, by, at_ms: Date.UTC(2027, 0, 2, 15, id) });

export function stopsServer({ users = true } = {}) {
  const m = { rows: [row(1, null, { name: 'Nocturne lot', address: '1 Example Way', at_min: 30 }, 'u9')], puts: [] };
  m.fetch = (p, u, method, body) => {
    if (p === '/admin/api/users') return users ? json({ me: {}, roles: [], users: [{ id: 'u1', name: 'Nocturne Owner', role: 'owner' }] }) : json({ ok: false, error: 'forbidden' }, 403);
    const run = u.searchParams.get('run');
    if (method === 'GET' && p === '/stops') return ok(m.rows.filter((r) => r.run === (run || null)).sort((a, b) => b.id - a.id));
    const t = /^\/runs\/(r\d)\/stop$/.exec(p);
    if (method === 'PUT' && (p === '/stops' || t)) {
      m.puts.push({ run: t ? t[1] : null, body });
      m.rows.push(row(m.rows.length + 1, t ? t[1] : null, body));
      return ok(t ? { runs: [t[1]], guardians: ['g1', 'g2'] } : { runs: ['r1', 'r2'], guardians: ['g1', 'g2', 'g3'] });
    }
    return null;
  };
  return m;
}

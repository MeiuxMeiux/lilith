// The server is the contract: the runs plugin's real routes, read from its axum routers
// (plugins/runs/src/web*.rs), mounted at /p/runs. `served(method, path)` says whether a
// client call hits one of them. MISSING lists the client calls with no route yet (DD-34/08
// and the booking routes); a test fails when one lands so the list never goes stale.
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';

/** plugins/runs/src from the nearest ancestor of the test cwd that has it. */
function src(at = process.cwd()) {
  const p = join(at, 'plugins/runs/src/');
  return existsSync(p) || dirname(at) === at ? p : src(dirname(at));
}
const SRC = src();

/** [{ method, path, re }] from every `.route("/api/..", get(a).put(b))` line. */
export function routes() {
  const out = [];
  for (const f of readdirSync(SRC).filter((n) => /^web.*\.rs$/.test(n))) {
    for (const m of readFileSync(SRC + f, 'utf8').matchAll(/\.route\(\s*"([^"]+)",\s*([^\n]+)\)/g)) {
      const path = `/p/runs${m[1]}`;
      const re = new RegExp(`^${path.replace(/\./g, '\\.').replace(/\{[a-z]+\}/g, '[^/]+')}$`);
      for (const v of m[2].matchAll(/\b(get|post|put|patch|delete)\(/g)) out.push({ method: v[1].toUpperCase(), path, re });
    }
  }
  return out;
}

const ALL = routes();
/** True when the plugin serves `method path` (query string ignored). */
export const served = (method, url) => {
  const p = String(url).split('?')[0];
  return ALL.some((r) => r.method === method && r.re.test(p));
};

/** Client calls with no plugin route yet, as `METHOD path-pattern` (ids as {id}). */
export const MISSING = [
  // member booking flow (DD-08): dependents + credit, requirements, extras, promo, pay
  'GET /p/runs/api/me', 'GET /p/runs/api/bookings/{id}/requirements', 'PUT /p/runs/api/bookings/{id}/extras',
  'POST /p/runs/api/bookings/{id}/promo', 'POST /p/runs/api/bookings/{id}/pay',
];

/** True when `method url` is one of MISSING (ids match {id}). */
export const missing = (method, url) => {
  const p = String(url).split('?')[0];
  return MISSING.some((m) => {
    const [mm, pp] = m.split(' ');
    return mm === method && new RegExp(`^${pp.replace(/\{id\}/g, '[^/]+')}$`).test(p);
  });
};

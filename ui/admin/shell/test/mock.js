// Mock admin server for shell tests (fixture product "Nocturne"): a fetch stub that
// serves the nav fixture (mutable, so a test can flip a plugin's enabled flag) and
// records every request. `routes` maps "METHOD /path" to (req) => Response.
import fixture from './fixtures/nav.json';

export const navDoc = () => structuredClone(fixture);
export const json = (v, status = 200, headers = {}) =>
  new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
export const stepUpRequired = () => json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });

export function server(routes = {}) {
  const s = { nav: navDoc(), calls: [] };
  s.fetch = async (url, init = {}) => {
    const method = init.method ?? 'GET';
    const req = { url: String(url), method, headers: new Headers(init.headers), body: init.body ? JSON.parse(init.body) : null };
    s.calls.push(req);
    const r = routes[`${method} ${req.url}`];
    if (r) return r(req, s);
    if (method === 'GET' && req.url === '/admin/api/nav') return json(s.nav);
    return json({ error: 'not_found' }, 404);
  };
  return s;
}

/** A plugin panel element as a plugin bundle would register it. */
export function definePanel(tag) {
  if (!customElements.get(tag)) customElements.define(tag, class extends HTMLElement {
    connectedCallback() { this.textContent = `${tag} ready`; }
  });
}

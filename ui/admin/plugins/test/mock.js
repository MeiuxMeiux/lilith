// Mock kernel (fixture product "Nocturne") behind the shell's real API client and
// step-up prompt. Shapes follow P4-02 registry state + the lilith-sdk manifest; packs
// follow P4-05 (Reject variants in snake case, `ed25519:` fingerprints). Enabling a
// plugin and uploading a pack are installs: 401 + `WWW-Authenticate: StepUp` until the
// prompt's `run` marks `s.stepped`. Dependency order is enforced with 409.
import { client } from '../../shell/src/api.js';
import '../../shell/components/StepUp.svelte';

export const json = (v, status = 200, headers = {}) =>
  new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
const stepUp = () => json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });
export const FP = 'ed25519:00112233445566778899aabbccddeeff';

const PLUGINS = [
  { id: 'nocturne-events', name: 'Events', version: '1.2.0', kind: 'feature', enabled: true, requires: [], capabilities: ['store:own', 'http:routes', 'admin:panels'], egress: {}, secrets: [], budget: null },
  {
    id: 'nocturne-mail', name: 'Guest mail', version: '0.4.0', kind: 'integration', enabled: false, requires: ['nocturne-events'],
    capabilities: ['store:own', 'mail:send', 'storage:mail'], egress: { 'mail:send': ['api.mail.example'] },
    secrets: [{ name: 'mail_api_token', set: false }], budget: null,
  },
  {
    id: 'nocturne-posters', name: 'Poster art', version: '0.1.0', kind: 'integration', enabled: false, requires: ['nocturne-mail'],
    capabilities: ['art:generate', 'egress:art.example'], egress: {}, secrets: [{ name: 'art_api_key', set: true }],
    budget: { unit: 'usd', cap: 0, estimate: { cost: 0.04, per: 'generated poster' } },
  },
];

export function server() {
  const s = { calls: [], stepped: false, plugins: structuredClone(PLUGINS), packs: [], next: null };
  const by = (id) => s.plugins.find((p) => p.id === id);
  s.fetch = async (url, init = {}) => {
    const method = init.method ?? 'GET';
    const ct = new Headers(init.headers).get('content-type') ?? '';
    const req = { url: String(url), method, headers: new Headers(init.headers), body: ct.includes('json') && init.body ? JSON.parse(init.body) : init.body ?? null };
    s.calls.push(req);
    if (req.url === '/admin/api/plugins' && method === 'GET') return json({ plugins: s.plugins });
    if (req.url === '/admin/api/packs' && method === 'GET') return json({ packs: s.packs });
    const pm = /^\/admin\/api\/plugins\/([a-z0-9-]+)$/.exec(req.url);
    if (pm && method === 'PUT') {
      const p = by(pm[1]);
      const on = req.body.enabled;
      if (on && !s.stepped) return stepUp();
      if (on && p.requires.some((r) => !by(r)?.enabled)) return json({ error: 'dependency' }, 409);
      if (!on && s.plugins.some((x) => x.enabled && x.requires.includes(p.id))) return json({ error: 'dependency' }, 409);
      p.enabled = on;
      return json(p);
    }
    if (req.url === '/admin/api/packs' && method === 'POST') {
      if (!s.stepped) return stepUp();
      const r = s.next ?? { installed: { id: 'nocturne-dusk', version: '1.0.0', kind: 'skin', name: 'Dusk', signer: FP, trusted: true, state: 'active' } };
      if (r.installed) s.packs.push(r.installed);
      return json(r);
    }
    const km = /^\/admin\/api\/packs\/([a-z0-9-]+)$/.exec(req.url);
    if (km && method === 'DELETE') return (s.packs = s.packs.filter((x) => x.id !== km[1])), json({ restored: null });
    return json({ error: 'not_found' }, 404);
  };
  // The shell's step-up prompt; `run` stands in for the passkey assertion.
  s.prompt = document.createElement('li-step-up');
  s.prompt.run = async () => ((s.stepped = true), true);
  document.body.append(s.prompt);
  s.api = client({ fetch: s.fetch, csrf: () => 'tok-1', stepUp: () => s.prompt.ask() });
  return s;
}

// Mock releases admin API (fixture product "Nocturne"), shaped like BETA-REL-01b. Requests go
// through the shell's real admin client: writes answer 401 + `WWW-Authenticate: StepUp` until
// a step-up succeeds (`approve` false = the user cancels the prompt), so the client's own
// prompt-and-retry path runs. `off` = plugin disabled (404 releases_off).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200, headers = {}) =>
  new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
export const B = '/admin/api/releases';
export const SHA = 'a'.repeat(64);
export const CODE = 'NOCTURNE-BETA-0001-FAKE';

const art = (os, arch, size) => ({ os, arch, file_name: `nocturne-${os}-${arch}.bin`, size, sha256: SHA });
const rel = (id, version) => ({ id, channel: 'beta', version, notes: `Nocturne ${version}`, created_at: 1764000000000, artifacts: [art('linux', 'x86_64', 5 * 1048576), art('windows', 'x86_64', 2048)] });

export function server({ approve = true, off = false } = {}) {
  const s = { calls: [], stepUps: 0, steppedUp: false, beta: [rel(1, 'v0.1.0'), rel(2, 'v0.2.0')], head: 2, history: [[1, 'publish'], [2, 'publish']], codes: [] };
  const view = () => ({
    current: s.beta.find((r) => r.id === s.head) ?? null,
    releases: [...s.beta].reverse(),
    history: [...s.history].reverse().map(([id, why]) => ({ id, why, by: 'u-owner' })),
  });
  const move = (id, why) => ((s.head = id), s.history.push([id, why]), json({ id, version: s.beta.find((r) => r.id === id).version }));
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    const csrf = new Headers(init.headers).get('x-csrf-token');
    s.calls.push({ url: u, method, body, csrf });
    if (off) return json({ error: 'releases_off' }, 404);
    if (method === 'GET' && u === B) return json({ channels: { beta: view(), stable: { current: null, releases: [], history: [] } }, codes: s.codes });
    if (method !== 'POST') return json({ error: 'not_found' }, 404);
    if (csrf !== 'csrf-nocturne') return json({ error: 'csrf' }, 403);
    if (u.endsWith('/revoke')) return json({ revoked: 1 });
    if (!s.steppedUp) return json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });
    if (u === `${B}/point`) return move(body.id, 'point');
    if (u === `${B}/rollback`) return move(s.history.at(-2)[0], 'rollback');
    if (u === `${B}/codes`) {
      s.codes.unshift({ label: body.label, fingerprint: 'c0ffee01', created_at: 1, revoked: false });
      return json({ code: CODE, fingerprint: 'c0ffee01' });
    }
    if (u === `${B}/publish`) {
      if (!/^v\d+\.\d+\.\d+$/.test(body.version)) return json({ error: 'version' }, 422);
      if (body.targets.some((t) => !t.path)) return json({ error: 'path' }, 422);
      const id = s.beta.length + 1;
      s.beta.push(rel(id, body.version));
      return move(id, 'publish');
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne', stepUp: async () => ((s.stepUps += 1), (s.steppedUp = approve), approve) });
  s.posts = () => s.calls.filter((c) => c.method === 'POST').map((c) => c.url);
  return s;
}

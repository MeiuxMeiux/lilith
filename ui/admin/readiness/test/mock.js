// Mock readiness server (fixture product "Nocturne"), shaped like DD-14's routes. Requests
// go through the shell's real admin client: an override answers 401 StepUp until the
// passkey prompt (`stepUp`) succeeds, then the client retries once.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200, headers = {}) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
export const FIX = () => ({
  checks: [
    { id: 'waiver', label: 'Waiver text', ok: true },
    { id: 'runs', label: 'Nocturne runs', ok: false, reason: 'No run is open yet.', fix: '#/p/runs' },
    { id: 'crew', label: 'Crew + ratio', ok: false, reason: 'Run 1 has 1 of 2 adults.', fix: 'javascript:alert(1)' },
    { id: 'mail', label: 'Mail', ok: true },
    { id: 'Bad Id!', label: 'junk', ok: true },
  ],
  switches: [{ key: 'booking.enabled', label: 'Booking', on: false, needs: ['waiver', 'runs', 'crew'] }],
});

export function server({ data = FIX(), status = 200, owner = true } = {}) {
  const s = { calls: [], data, steppedUp: false, asked: 0 };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, method, body, headers: new Headers(init.headers) });
    if (status !== 200) return json({ error: 'nope' }, status);
    if (u.pathname === '/admin/api/readiness' && method === 'GET') return json(s.data);
    const m = /^\/admin\/api\/switches\/([a-z.]+)$/.exec(u.pathname);
    const sw = m && s.data.switches.find((x) => x.key === m[1]);
    if (!sw || method !== 'PUT') return json({}, 404);
    const red = sw.needs.filter((id) => !s.data.checks.find((c) => c.id === id)?.ok);
    if (body.on && red.length && !body.override) return json({ error: 'not_ready', red }, 409);
    if (body.override && !owner) return json({ error: 'forbidden' }, 403);
    if (body.override && !s.steppedUp) return json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp' });
    sw.on = body.on;
    sw.override = body.override ? { by: 'Owner', at: '2026-12-08T17:00:00Z', reason: body.reason } : undefined;
    return json({ key: sw.key, on: sw.on, override: sw.override });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne', stepUp: async () => (s.asked++, (s.steppedUp = s.allow !== false)) });
  return s;
}

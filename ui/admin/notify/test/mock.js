// Mock notify server (fixture product "Nocturne"), shaped like DD-15's /p/mail/api/notify/me.
// Requests go through the shell's real admin client (real CSRF header). pickup.change is
// locked while one of my Nocturne runs is affected: turning it off answers 409 locked.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const FIX = () => ({
  kinds: [
    { kind: 'payment', on: true },
    { kind: 'booking.new', on: true },
    { kind: 'pickup.change', on: true, locked: true, why: 'A Nocturne run you booked has a pickup change.' },
    { kind: 'digest.daily', on: true },
    { kind: 'progress.weekly', on: false },
    { kind: 'Bad Kind!', on: true },
  ],
  digest: { time: '18:00', tz: 'America/New_York' },
});

export function server({ data = FIX(), status = 200 } = {}) {
  const s = { calls: [], data };
  s.fetch = async (url, init = {}) => {
    const u = new URL(String(url), 'http://nocturne.example');
    const method = init.method ?? 'GET';
    const body = init.body ? JSON.parse(init.body) : null;
    s.calls.push({ path: u.pathname, method, body, headers: new Headers(init.headers) });
    if (status !== 200) return json({ error: 'nope' }, status);
    if (u.pathname === '/p/mail/api/notify/me' && method === 'GET') return json(s.data);
    if (u.pathname === '/p/mail/api/notify/me/digest' && method === 'PUT') return json({ time: body.time, tz: 'America/New_York' });
    const m = /^\/p\/mail\/api\/notify\/me\/kinds\/([a-z.]+)$/.exec(u.pathname);
    if (!m || method !== 'PUT') return json({}, 404);
    const k = s.data.kinds.find((r) => r.kind === m[1]);
    if (!k) return json({ error: 'unknown' }, 400);
    if (k.locked && !body.on) return json({ error: 'locked', why: k.why }, 409);
    k.on = body.on;
    return json({ kind: k.kind, on: k.on });
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  return s;
}

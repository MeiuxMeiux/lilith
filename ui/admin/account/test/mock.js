// Mock account server (fixture product "Nocturne") behind the shell's real API client
// and step-up prompt. Routes mirror lilith-auth refusals: 409 last_passkey, 401 + the
// `WWW-Authenticate: StepUp` hint when `s.stepped` is false on a step-up route.
import { client } from '../../shell/src/api.js';
import '../../shell/components/StepUp.svelte';
import { URLS } from '../src/account.js';

export const json = (v, status = 200, headers = {}) =>
  new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
const stepUp = () => json({ error: 'step_up_required' }, 401, { 'www-authenticate': 'StepUp max_age=300' });
const none = () => new Response(null, { status: 204 });
// The shape lilith-auth qr_svg.rs emits (xmlns, viewBox, one currentColor path), plus a
// hostile extra to prove only viewBox + d are used.
export const QR_SVG = '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 29 29" shape-rendering="crispEdges" role="img" aria-label="QR code">'
  + '<script>alert(1)</script><path fill="currentColor" d="M4 4h7v1h-7zM4 5h1v1h-1z"/></svg>';

const ROLES = [
  { name: 'owner', perms: ['users.manage', 'users.invite', 'content.edit', 'billing.manage'] },
  { name: 'admin', perms: ['users.manage', 'users.invite', 'content.edit'] },
  { name: 'editor', perms: ['content.edit'] },
  { name: 'member', perms: [] },
];

export function server() {
  const s = {
    calls: [],
    stepped: true,
    devices: [{ id: 'd1', label: 'Nocturne laptop', created_at: '2026-11-01T10:00:00Z', last_used_at: null, established_by: null }],
    sessions: [
      { id: 's1', label: 'Firefox on Linux', created_ms: 1, last_seen_ms: 2, current: true },
      { id: 's2', label: 'Phone', created_ms: 1, last_seen_ms: 2 },
    ],
    me: { id: 'u1', role: 'admin', perms: ROLES[1].perms },
    users: [{ id: 'u1', name: 'Ada', role: 'admin' }, { id: 'u2', name: 'Bo', role: 'editor' }, { id: 'u3', name: 'Cy', role: 'owner' }],
    owner: false,
    phrase: null,
    passOn: true,
    removals: {},
    origins: ['http://localhost:8080'],
  };
  // W3-02 Hecate: same health rule as lilith-auth WaysIn::health.
  const health = (k, p, r) => Math.min(100, [0, 40][k] ?? 60) + (r > 4 ? 30 : r > 0 ? 15 : 0) + (p && k ? 10 : 0);
  const ways = () => {
    const k = s.devices.length, p = s.phrase !== null;
    return { count: k + (p ? 1 : 0), passkeys: k, passphrase: p, recovery_left: 10, health: health(k, p, 10), policy: { available: true, on: s.passOn, min_len: 12 } };
  };
  const guarded = (f) => (req) => (s.stepped ? f(req) : stepUp());
  const routes = {
    [`GET ${URLS.devices}`]: () => json({ devices: s.devices }),
    [`POST ${URLS.link}`]: guarded(() => json({ id: 'l1', link: `${location.origin}/admin/add-device#link-token-abc`, svg: QR_SVG, expires_ms: Date.now() + 600000 })),
    [`POST ${URLS.addBegin}`]: guarded(() => json({ ceremony: 'c9', options: { publicKey: { challenge: 'AQID', user: { id: 'BAU', name: 'ada' } } } })),
    [`POST ${URLS.addFinish}`]: (req) => (s.devices.push({ id: 'd2', label: req.body.label, created_at: '2026-11-19T00:00:00Z' }), json({ id: 'd2' })),
    [`GET ${URLS.sessions}`]: () => json({ sessions: s.sessions }),
    [`GET ${URLS.people}`]: () => json({ me: s.me, roles: ROLES, users: s.users }),
    [`POST ${URLS.invites}`]: (req) => {
      if (req.body.role !== 'owner') return json({ id: 'i1', token: `invite-${req.body.role}-tok`, expires_ms: 999 });
      if (s.me.role !== 'owner') return json({ error: 'owner_invite' }, 403);
      return s.stepped ? json({ id: 'i2', token: 'invite-owner-tok', expires_ms: 999 }) : stepUp();
    },
    [`GET ${URLS.waysIn}`]: () => json(ways()),
    [`PUT ${URLS.passphrase}`]: guarded((req) => {
      if (!s.passOn) return json({ error: 'passphrase_off' }, 403);
      if ([...req.body.passphrase].length < 12) return json({ error: 'too_short', min: 12 }, 400);
      return (s.phrase = req.body.passphrase), json({ ok: true });
    }),
    [`DELETE ${URLS.passphrase}`]: guarded(() => (s.devices.length ? ((s.phrase = null), json({ ok: true })) : json({ error: 'last_way_in' }, 409))),
    [`GET ${URLS.passSwitch}`]: () => (s.owner ? json({ passphrase: s.passOn }) : json({ error: 'forbidden' }, 403)),
    [`PUT ${URLS.passSwitch}`]: guarded((req) => ((s.passOn = req.body.passphrase), json({ ok: true, rev: 2, passphrase: s.passOn }))),
    [`GET ${URLS.origins}`]: () => (s.owner ? json({ primary: s.origins[0], origins: s.origins }) : json({ error: 'owner_only' }, 403)),
    [`POST ${URLS.origins}`]: guarded(({ body: { origin: o } }) => (/trycloudflare\.com$/.test(o) ? json({ error: 'ephemeral_origin' }, 400) : !/^https:\/\/[a-z0-9.-]+$/.test(o) ? json({ error: 'bad_origin' }, 400)
      : (s.origins.push(o), json({ origin: o, link: `${o}/admin/add-device#origin-token`, svg: QR_SVG, expires_ms: Date.now() + 600000 })))),
    [`POST ${URLS.recovery}`]: guarded(() => json({ set: 'r1', codes: Array.from({ length: 10 }, (_, i) => `code-${i}-xyzw`) })),
  };
  s.fetch = async (url, init = {}) => {
    const method = init.method ?? 'GET';
    const req = { url: String(url), method, headers: new Headers(init.headers), body: init.body ? JSON.parse(init.body) : null };
    s.calls.push(req);
    const r = routes[`${method} ${req.url}`];
    if (r) return r(req);
    const dev = /^\/admin\/api\/account\/devices\/(d\d)$/.exec(req.url);
    if (dev && method === 'DELETE') {
      if (!s.stepped) return stepUp();
      if (s.devices.length === 1) return json({ error: 'last_passkey' }, 409);
      s.devices = s.devices.filter((d) => d.id !== dev[1]);
      return none();
    }
    if (dev && method === 'PUT') return (s.devices.find((d) => d.id === dev[1]).label = req.body.label), none();
    const ses = /^\/admin\/api\/account\/sessions\/(s\d)$/.exec(req.url);
    if (ses && method === 'DELETE') return (s.sessions = s.sessions.filter((x) => x.id !== ses[1])), none();
    const rm = /^\/admin\/api\/users\/(u\d)\/owner-removal$/.exec(req.url);
    if (rm && method === 'GET') return json({ pending: s.removals[rm[1]] ?? null });
    if (rm && method === 'DELETE') return delete s.removals[rm[1]], json({ ok: true });
    if (rm && !s.stepped) return stepUp();
    if (rm) return (s.removals[rm[1]] = { id: 'r1', by: s.me.id, to_role: req.body.to_role, due_ms: 86400000 }), json({ pending: s.removals[rm[1]] }, 202);
    const gone = /^\/admin\/api\/users\/(u\d)$/.exec(req.url);
    if (gone && method === 'DELETE') return s.stepped ? ((s.users = s.users.filter((u) => u.id !== gone[1])), json({ ok: true })) : stepUp();
    const role = /^\/admin\/api\/users\/(u\d)\/role$/.exec(req.url);
    if (role) return (s.users.find((u) => u.id === role[1]).role = req.body.role), none();
    return json({ error: 'not_found' }, 404);
  };
  // The shell's step-up prompt; `run` stands in for the passkey assertion and marks the
  // session stepped up, exactly like a successful step-up/finish.
  s.prompt = document.createElement('li-step-up');
  s.prompt.run = async () => ((s.stepped = true), true);
  document.body.append(s.prompt);
  s.api = client({ fetch: s.fetch, csrf: () => 'tok-1', stepUp: () => s.prompt.ask() });
  return s;
}

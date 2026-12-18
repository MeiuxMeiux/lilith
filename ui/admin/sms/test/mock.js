// Mock SMS setup server (fixture product "Nocturne"), shaped like W5-12b. Requests go
// through the shell's real admin client (CSRF header real). Writes answer 403 step_up
// until a step-up succeeds (`sticky` = the step-up never takes, to prove one retry only).
// `creds`: the key status answer (500 = a failed load). `apply`: ok | live | not_wired | budget | failed; `stale` = the first approve finds the
// plan moved on (hash h2 from then on).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/p/sms/admin/setup';
export const C = '/p/sms/admin/credentials';
export const OFF = { mode: 'off', ready: false, missing: ['texting is off'], sender: '', key: null, cap_micros: 0 };
const NAMES = ['subaccount', 'brand', 'campaign', 'service', 'number', 'webhooks'];
const PRICE = { brand: [4_000_000, 0], campaign: [15_000_000, 10_000_000], number: [0, 1_150_000] };

export function server({ creds = OFF, apply = 'ok', stale = false, fresh = false, sticky = false, approve = true } = {}) {
  const s = { calls: [], stepUps: 0, steppedUp: fresh, hash: 'h1', approved: false, applied: new Set(), failed: '' };
  const steps = () =>
    NAMES.map((n) => {
      const [once, month] = PRICE[n] ?? [0, 0];
      const done = s.applied.has(n);
      const state = done ? 'applied' : s.failed === n ? 'failed' : s.approved ? 'approved' : 'pending';
      return { step: n, state, label: `lilith:nocturne:${n}`, actions: [`create ${n}`], once_micros: once, month_micros: month, resource: done ? '***4821' : null };
    });
  const view = () => ({ plan_hash: s.hash, approved: s.approved, steps: steps(), total: { once_micros: 19_000_000, month_micros: 11_150_000 } });
  const gate = () => (!s.steppedUp || sticky ? json({ error: 'step_up' }, 403) : null);
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (method === 'GET' && u === B) return json(view());
    if (method === 'GET' && u === C) return creds === 500 ? json({ error: 'sms.failed' }, 500) : json(creds);
    if (method === 'POST' && u === `${B}/approve`) {
      const g = gate();
      if (g) return g;
      if (stale && s.hash === 'h1') return (s.hash = 'h2'), json({ error: 'sms.stale_plan' }, 409);
      if (body?.plan_hash !== s.hash) return json({ error: 'sms.stale_plan' }, 409);
      s.approved = true;
      return json({ ok: true });
    }
    if (method === 'POST' && u === `${B}/apply`) {
      const g = gate();
      if (g) return g;
      if (apply === 'live' || apply === 'not_wired') return json({ error: 'keeper_only', reason: apply }, 409);
      if (!s.approved) return json({ error: 'sms.not_approved' }, 409);
      if (apply === 'budget') return json({ error: 'sms.budget', due_micros: 30_150_000 }, 402);
      const ran = [];
      for (const n of NAMES) {
        if (apply === 'failed' && n === 'campaign') return (s.failed = n), json({ error: 'sms.setup_failed', step: n, reason: 'failed', ran }, 502);
        s.applied.add(n);
        ran.push({ step: n, adopted: false, resource: '***4821' });
      }
      return json({ ok: true, done: true, ran });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.stepUp = async () => ((s.stepUps += 1), (s.steppedUp = approve), approve);
  /** The calls as `METHOD url` lines, for exact-list assertions. */
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  return s;
}

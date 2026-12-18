// Mock mail admin server (fixture product "Nocturne"), shaped like M8-05a. Requests go
// through the shell's real admin client, so the CSRF header and the StepUp 401 -> prompt
// -> one retry path are real. Over the cap, send answers StepUp until a passkey step-up
// succeeds, then refuses with 403 cap_exceeded (nothing queued), like the server.
import { client } from '../../shell/src/api.js';
import fx from './fixtures/mail.json';

export const json = (v, status = 200, headers = {}) =>
  new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json', ...headers } });
const RAISE = 'Only the owner can raise the mail:broadcast budget cap: sign in as the owner, confirm with a passkey (step-up), then set a monthly cap for mail:broadcast under Admin > Costs. This API never changes caps.';
const B = '/p/mail/admin';

/** `count` confirmed recipients at 1250 micros each against `cap`/`spent` (micros). */
export function server({ count = 3, cap = 5_000_000, spent = 0, templates = true, approve = true } = {}) {
  const s = { calls: [], queued: [], stepUps: 0, steppedUp: false, drafts: new Map() };
  const facts = () => {
    const estimate = count * 1250;
    const over = spent + estimate > cap;
    return { count, estimate_micros: estimate, cap_micros: cap, spent_micros: spent, over_cap: over, ...(over || cap === 0 ? { how_to_raise: RAISE } : {}) };
  };
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, headers: new Headers(init.headers), body });
    if (method === 'GET' && u === `${B}/inbox`) return json({ items: fx.inbox, next_before: 11 });
    if (method === 'GET' && u === `${B}/inbox?before=11`) return json({ items: fx.older, next_before: null });
    if (method === 'GET' && u === `${B}/inbox/12`) return json(fx.message);
    if (method === 'GET' && u === `${B}/outbox`) return json({ items: fx.outbox });
    if (method === 'GET' && u === `${B}/deliverability`) return json(fx.deliverability);
    if (method === 'GET' && u === `${B}/templates`) return templates ? json({ items: fx.templates }) : json({ error: 'not_found' }, 404);
    if (method === 'POST' && u === `${B}/preview`) {
      return json({ subject: `Welcome to Nocturne, ${body.vars.name ?? ''}`, text: `Hi ${body.vars.name ?? ''}, you are on the ${body.vars.plan ?? ''} plan. <i>not html</i>` });
    }
    if (method === 'POST' && u === `${B}/compose`) return json({ id: 31, created: true, status: body.to.startsWith('blocked') ? 'held' : 'queued', reason: body.to.startsWith('blocked') ? 'suppressed' : null });
    if (method === 'POST' && u === `${B}/broadcasts`) {
      const id = s.drafts.size + 1;
      s.drafts.set(id, body);
      return json({ id, status: 'draft' });
    }
    const m = /^\/p\/mail\/admin\/broadcasts\/(\d+)\/(dry-run|send)$/.exec(u);
    if (m && method === 'GET' && m[2] === 'dry-run') return json(facts());
    if (m && method === 'POST' && m[2] === 'send') {
      if (facts().over_cap && !s.steppedUp) return json({ error: 'step_up_required', ...facts() }, 401, { 'www-authenticate': 'StepUp max_age=300' });
      if (facts().over_cap) return json({ error: 'cap_exceeded', ...facts() }, 403);
      s.queued.push(Number(m[1]));
      return json({ id: Number(m[1]), status: 'queued', queued: count });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({
    fetch: s.fetch,
    csrf: () => 'csrf-nocturne',
    stepUp: async () => {
      s.stepUps += 1;
      s.steppedUp = approve;
      return approve;
    },
  });
  return s;
}

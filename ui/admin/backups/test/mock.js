// Mock backups server (fixture product "Nocturne"), shaped like BETA-E2E-02a. Requests go
// through the shell's real admin client. Writes answer 403 step_up until a step-up succeeds
// (`approve` false = the user cancels the prompt).
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/p/backups';
export const LIVE = '/srv/nocturne/data/db/lilith.sqlite';
export const NEW = '/srv/nocturne/data/backups/drills/01D/restored';

export function server({ approve = true } = {}) {
  const s = { calls: [], stepUps: 0, steppedUp: false, key: null, target: { kind: 'bucket', path: '' }, runs: [], drills: [] };
  const gate = () => (!s.steppedUp ? json({ error: 'step_up' }, 403) : null);
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    const body = typeof init.body === 'string' && init.body ? JSON.parse(init.body) : null;
    s.calls.push({ url: u, method, body });
    if (method === 'GET' && u === `${B}/status`) return json({ key: s.key, live: LIVE, target: s.target, runs: s.runs, drills: s.drills });
    const g = method === 'POST' ? gate() : null;
    if (g) return g;
    if (u === `${B}/key`) {
      if (!String(body?.identity).startsWith('AGE-SECRET-KEY-1')) return json({ error: 'not_an_age_identity' }, 400);
      s.key = { recipient: 'age1nocturne', last4: body.identity.slice(-4) };
      return json(s.key);
    }
    if (u === `${B}/target`) {
      if (body?.folder === null) return json((s.target = { kind: 'bucket', path: '' }));
      if (!String(body?.folder).startsWith('/')) return json({ error: 'bad_folder', detail: 'folder must be an absolute path' }, 400);
      return json((s.target = { kind: 'folder', path: `${body.folder}/lilith-backups` }));
    }
    if (u === `${B}/run`) {
      if (!s.key) return json({ error: 'no_key' }, 409);
      s.runs.unshift({ id: '01R', status: 'ok', size: 4096, error: null });
      return json({ id: '01R', object_key: 'db/01R.zst.age', size: 4096, sha256: 'ab' });
    }
    if (u === `${B}/drill`) {
      s.drills.unshift({ id: '01D', status: 'drill_ok', path: NEW, error: null });
      return json({ id: '01D', ok: true, run_id: '01R', path: NEW, error: null, live: LIVE });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.stepUp = async () => ((s.stepUps += 1), (s.steppedUp = approve), approve);
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  return s;
}

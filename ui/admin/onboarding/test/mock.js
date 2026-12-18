// Mock first-run checklist (fixture product "Nocturne"), shaped like the DS-64 lilithd API.
// Requests go through the shell's real admin client.
import { client } from '../../shell/src/api.js';

export const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
export const B = '/admin/api/onboarding';

export function server({ done = [], dismissed = false, refuse = '' } = {}) {
  const s = { calls: [], dismissed };
  s.steps = [
    { id: 'passkey', label: 'Sign in with a passkey', hint: '', panel: 'account' },
    { id: 'page', label: 'Edit a page', hint: 'Change a line on Home.', panel: 'pages' },
    { id: 'event', label: 'Add a Nocturne night', hint: '', panel: 'events' },
    { id: 'bad', label: 'Odd panel id', hint: '', panel: '../x' },
  ].map((x) => ({ ...x, done: done.includes(x.id) }));
  s.fetch = async (url, init = {}) => {
    const u = String(url);
    const method = init.method ?? 'GET';
    s.calls.push({ method, url: u });
    if (method === 'GET' && u === B) return json({ dismissed: s.dismissed, steps: s.steps });
    if (method === 'POST' && u === `${B}/dismiss`) {
      if (refuse) return json({ error: refuse }, 403);
      return json({ dismissed: (s.dismissed = true) });
    }
    return json({ error: 'not_found' }, 404);
  };
  s.api = client({ fetch: s.fetch, csrf: () => 'csrf-nocturne' });
  s.lines = () => s.calls.map((c) => `${c.method} ${c.url}`);
  return s;
}

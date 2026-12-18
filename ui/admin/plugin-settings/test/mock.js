// Mock admin API for settings tests (fixture product "Nocturne"): `request(url, init)`
// like the shell client, serving two plugins whose schemas differ in every way the
// form cares about. Stored values include a secret the server must never send; the
// form drops it anyway. Every call is recorded in `calls`.
import events from './fixtures/events.schema.json';
import guests from './fixtures/guests.schema.json';

const res = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });

export function mockApi() {
  const db = {
    'nocturne-events': { schema: structuredClone(events), values: { venue: 'Nocturne Hall', capacity: 200, ticketing_key: 'LEAKED-VALUE' } },
    'nocturne-guests': { schema: structuredClone(guests), values: { greeting: 'Hello', mail: { smtp_password: 'LEAKED-VALUE' } } },
  };
  const api = { db, calls: [] };
  api.request = async (url, init = {}) => {
    const method = init.method ?? 'GET';
    api.calls.push({ url, method, body: init.body ? JSON.parse(init.body) : null });
    if (url === '/admin/api/plugins/settings') return res({ plugins: [{ id: 'nocturne-events', label: 'Events' }, { id: 'nocturne-guests', label: 'Guest list' }] });
    const m = /^\/admin\/api\/plugins\/([a-z0-9-]+)\/settings$/.exec(url);
    const p = m && db[m[1]];
    if (!p) throw Object.assign(new Error('Request failed (404).'), { status: 404 });
    if (method === 'PUT') return (p.values = JSON.parse(init.body).settings), new Response(null, { status: 204 });
    return res({ schema: p.schema, values: p.values });
  };
  return api;
}

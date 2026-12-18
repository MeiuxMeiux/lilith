// Mock admin API for cost tests (fixture product "Nocturne"): `get(url)` like the shell
// client, serving the ledger fixture. Any write is a failure: the dashboard is read only.
import fx from './fixtures/costs.json';

export function mockApi(doc = fx) {
  const api = { calls: [] };
  api.get = async (url) => {
    api.calls.push({ url, method: 'GET' });
    if (url !== '/admin/api/costs') throw Object.assign(new Error('Request failed (404).'), { status: 404 });
    return structuredClone(doc);
  };
  for (const m of ['post', 'put', 'del', 'request']) api[m] = async (url) => (api.calls.push({ url, method: m }), null);
  return api;
}

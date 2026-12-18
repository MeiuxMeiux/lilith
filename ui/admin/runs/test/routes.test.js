// Every admin client call hits a real runs plugin route (read from plugins/runs/src/web*.rs),
// or is listed in MISSING; a MISSING entry that the plugin now serves fails, so the list
// stays honest. Answers are unwrapped from the plugin's { ok, data } envelope.
import { describe, expect, it } from 'vitest';
import * as A from '../src/api.js';
import * as B from '../src/board_api.js';
import * as S from '../src/stops_api.js';
import * as G from '../src/settings_api.js';
import * as P from '../src/prices_api.js';
import { MISSING, missing, routes, served } from './routes.js';

/** A shell-client stand-in that records calls and answers { ok: true, data: <tag> }. */
function recorder(answer = (m, u) => ({ ok: true, data: `${m} ${u}` })) {
  const calls = [];
  const go = (method) => async (url, v) => (calls.push({ method, url, body: v }), answer(method, url));
  return { calls, api: { get: go('GET'), post: go('POST'), put: go('PUT'), del: go('DELETE') } };
}
const T = { title: 'Nocturne', days: [0], start: '16:00', minutes: 180, from: '2027-01-01', to: '2027-01-14', skips: [], on: true };

async function everyCall() {
  const { calls, api } = recorder();
  const up = async () => true;
  await Promise.allSettled([
    A.load(api, '2027-01-01', '2027-01-31'), A.loadTemplates(api), A.patch(api, 'r1', { open: true }),
    A.move(api, 'r1', { date: '2027-01-10', start: '11:00', minutes: 240, preview: true }),
    A.bulk(api, 't1', { date: '2027-01-10', start: '11:00', minutes: 240, preview: true }),
    A.saveTemplate(api, '', T), A.saveTemplate(api, 't1', T),
    B.loadBoard(api, 'r1'), B.setCheck(api, 's1', 'waiver', true), B.bulkCheck(api, 'r1', ['s1'], 'waiver', true),
    B.markSeatPaid(api, 's1', { method: 'cash' }), B.override(api, 's1', 'Known family, paper waiver'),
    B.loadChecks(api), B.saveChecks(api, []), B.rainPreview(api, 'r1'), B.rainCheck(api, 'r1', up),
    B.loadPolicy(api), B.savePolicy(api, {}), B.publishPolicy(api, 1, up),
    S.loadStops(api), S.loadStops(api, 'r1'), S.saveDefault(api, {}), S.saveRunStop(api, 'r1', null),
    G.loadSettings(api), G.saveSettings(api, { seats: '12' }, {}),
    P.loadPrices(api), P.setActive(api, 'promos', 'p1', false), P.setActive(api, 'coupons', 'c1', true), P.setActive(api, 'addons', 'a1', true),
    P.create(api, 'promos', {}), P.create(api, 'coupons', {}), P.create(api, 'addons', {}),
  ]);
  return calls;
}

describe('admin runs clients vs plugin routes', () => {
  it('reads the plugin routers', () => {
    const r = routes().map((x) => `${x.method} ${x.path}`);
    expect(r).toContain('GET /p/runs/api/admin/runs/{id}/board');
    expect(r).toContain('PUT /p/runs/api/admin/checks');
    expect(r).toContain('PUT /p/runs/api/admin/runs/{id}');
  });
  it('every call is a served route or listed missing', async () => {
    const calls = await everyCall();
    expect(calls.length).toBeGreaterThan(17);
    const bad = calls.filter((c) => !served(c.method, c.url) && !missing(c.method, c.url)).map((c) => `${c.method} ${c.url}`);
    expect(bad).toEqual([]);
  });
  it('MISSING holds only routes the plugin does not serve', () => {
    const live = MISSING.filter((m) => { const [mm, p] = m.split(' '); return served(mm, p.replace(/\{id\}/g, 'x1')); });
    expect(live).toEqual([]);
  });
  it('the rain-check preview says preview, the confirm says so too (a bodyless post cancels)', async () => {
    const { calls, api } = recorder();
    await B.rainPreview(api, 'r1');
    await B.rainCheck(api, 'r1', async () => true);
    expect(calls.map((c) => c.body)).toEqual([{ preview: true }, { preview: false, notify: true }]);
  });
  it('unwraps { ok, data }', async () => {
    const { api } = recorder((m, u) => ({ ok: true, data: u.endsWith('/checks') ? { checks: [{ id: 'waiver', label: 'Waiver', required: true, on: true }] } : 't9' }));
    expect(await B.loadChecks(api)).toEqual([{ id: 'waiver', label: 'Waiver', required: true, on: true }]);
    const { api: a2, calls } = recorder((m, u) => ({ ok: true, data: u.endsWith('/generate') ? ['r5', 'r6'] : 't9' }));
    expect(await A.saveTemplate(a2, '', T)).toEqual({ id: 't9', runs: 2 });
    expect(calls[0].body).toMatchObject({ name: 'Nocturne', weekdays: [0], start_min: 960, block_min: 180, from_day: '2027-01-01', to_day: '2027-01-14', active: true });
    expect(calls[1].url).toBe('/p/runs/api/admin/templates/t9/generate');
  });
  it('mark-paid methods are the plugin whitelist', () => {
    for (const m of A.METHODS) expect(['stripe', 'cash', 'cashapp', 'comp', 'credit']).toContain(m.value);
  });
});

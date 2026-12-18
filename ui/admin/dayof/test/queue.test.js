import { describe, expect, it } from 'vitest';
import { idbStore, memStore, queue } from '../src/queue.js';
import { fakeIdb } from './fakeidb.js';
import { server } from './mock.js';

describe('day-of offline queue', () => {
  it('stores writes in IndexedDB with an idempotency key + client id; survives a reload', async () => {
    const idb = fakeIdb();
    const s = server({ offline: true });
    const q1 = await queue(await idbStore(idb), s.api);
    const a = await q1.add({ path: '/p/runs/api/day/runs/r1/checks', body: { dependent: 'k1', leg: 'l1', dir: 'in' } });
    await q1.add({ path: '/p/runs/api/day/runs/r1/legs/l1/count', body: { counted: 4 } });
    expect(a.body).toEqual({ dependent: 'k1', leg: 'l1', dir: 'in', key: a.key, client: q1.client });
    expect(await q1.flush()).toEqual({ sent: 0, failed: [], left: 2 });
    const q2 = await queue(await idbStore(idb), s.api);
    expect(q2.client).toBe(q1.client);
    expect(await q2.size()).toBe(2);
    s.offline = false;
    expect(await q2.flush()).toEqual({ sent: 2, failed: [], left: 0 });
    expect(s.calls.filter((c) => c.method === 'POST').map((c) => c.path).slice(-2)).toEqual(['/p/runs/api/day/runs/r1/checks', '/p/runs/api/day/runs/r1/legs/l1/count']);
  });
  it('a lost reply replays the same key; the server answers 409 and it counts once', async () => {
    const s = server({ lose: 1 });
    const q = await queue(memStore(), s.api);
    await q.add({ path: '/p/runs/api/day/runs/r1/checks', body: { dependent: 'k1', leg: 'l1', dir: 'in' } });
    expect((await q.flush()).left).toBe(1);
    expect(await q.flush()).toEqual({ sent: 1, failed: [], left: 0 });
    expect(s.applied).toBe(1);
    const keys = s.calls.filter((c) => c.method === 'POST').map((c) => c.body.key);
    expect(keys[0]).toBe(keys[1]);
  });
  it('a refusal (not on this trip) is dropped and reported', async () => {
    const s = server();
    const q = await queue(memStore(), s.api);
    await q.add({ path: '/p/runs/api/day/runs/r9/checks', body: { dependent: 'k1', leg: 'l1', dir: 'in' } });
    const r = await q.flush();
    expect(r.failed.map((f) => f.status)).toEqual([403]);
    expect(r.left).toBe(0);
  });
  it('a 5xx keeps the item and stops so order holds', async () => {
    const s = server({ status: 503 });
    const q = await queue(memStore(), s.api);
    await q.add({ path: '/p/runs/api/day/runs/r1/checks', body: {} });
    expect((await q.flush()).left).toBe(1);
  });
  it('no IndexedDB falls back to memory', async () => {
    const q = await queue(await idbStore(null), server().api);
    expect(q.client).toMatch(/\w/);
  });
});


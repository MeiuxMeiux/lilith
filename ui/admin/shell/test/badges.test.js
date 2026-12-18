// DD-42 live nav badges: a plugin entry naming a badge source gets a count from the plugin.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { counts, label, poller, sources, withCounts } from '../src/badges.js';
import { normalize } from '../src/registry.js';
import { model } from '../src/nav.js';

const E = [
  { id: 'booking', plugin: 'intake', badge: 'new' },
  { id: 'pages', plugin: '', badge: 'new' }, // core: no plugin route
  { id: 'crew', plugin: 'crew' }, // no source
  { id: 'evil', plugin: '../x', badge: 'new' }, // unsafe plugin id
];

describe('live badges', () => {
  afterEach(() => vi.useRealTimers());

  it('asks only plugin entries with a safe source', () => {
    expect(sources(E)).toEqual([{ id: 'booking', url: '/p/intake/admin/badge/new' }]);
  });

  it('reads the plugin from a real nav model, and plugin:source for core panels', () => {
    const doc = { panels: [
      { id: 'booking', label: 'Booking', tag: 'li-booking', plugin: 'intake', badge: 'new', enabled: true },
      { id: 'runs', label: 'Trips', tag: 'li-admin-runs', plugin: '', badge: 'runs:todo', enabled: true },
      { id: 'odd', label: 'Odd', tag: 'li-admin-odd', plugin: '', badge: '../x:new', enabled: true },
    ] };
    expect(sources(model(doc).entries)).toEqual([
      { id: 'booking', url: '/p/intake/admin/badge/new' },
      { id: 'runs', url: '/p/runs/admin/badge/todo' },
    ]);
  });

  it('keeps whole non-negative counts, drops failures', async () => {
    const get = vi.fn(async (u) => (u.includes('intake') ? { count: 3 } : Promise.reject(new Error('x'))));
    expect(await counts(get, [...E, { id: 'runs', plugin: 'runs', badge: 'unpaid' }])).toEqual({ booking: 3 });
    expect(await counts(async () => ({ count: -1 }), E)).toEqual({});
    expect(await counts(async () => ({ count: '7' }), E)).toEqual({});
  });

  it('merges counts and the registry keeps them (0 = no badge)', () => {
    const [b, p] = withCounts(E, { booking: 4 });
    expect(normalize({ ...b, label: 'Booking', tag: 'li-booking' }).count).toBe(4);
    expect(normalize({ ...p, label: 'Pages', tag: 'li-pages' }).count).toBe(0);
    expect([label(0), label(5), label(120)]).toEqual(['', '5', '99+']);
  });

  it('polls on run and every minute, stops cleanly', async () => {
    vi.useFakeTimers();
    const got = [];
    const get = vi.fn(async () => ({ count: 2 }));
    const live = poller(get, (c) => got.push(c));
    live.run(E);
    await vi.advanceTimersByTimeAsync(0);
    await vi.advanceTimersByTimeAsync(60_000);
    expect(get).toHaveBeenCalledTimes(2);
    expect(got.at(-1)).toEqual({ booking: 2 });
    live.stop();
    await vi.advanceTimersByTimeAsync(120_000);
    expect(get).toHaveBeenCalledTimes(2);
  });
});

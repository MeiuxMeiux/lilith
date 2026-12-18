import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { mount, pick, posts, q, qa, tap, wait } from './helpers.js';
import { CODE } from './mock.js';

afterEach(() => cleanup());

describe('li-admin-dayof supervisor', () => {
  it("loads today's assigned trip: one tile per leg from data, in time order", async () => {
    const { el, s } = await mount({ legs: 5 });
    expect(s.calls[0].q).toEqual({ date: '2027-01-10' });
    expect(qa(el, '[data-leg]').map((t) => t.dataset.leg)).toEqual(['l1', 'l2', 'l3', 'l4', 'l5']);
    expect(q(el, '[data-leg=l1] [data-count]').textContent).toBe('0 of 3');
    expect(q(el, '[data-leg=l1] [data-in]').textContent).toBe('1 checked in');
    expect(q(el, '[data-leg=l2]').textContent).toMatch(/Arrive 11:30\sAM/);
  });
  it('reads the {ok, data} envelope: a bare body is not a trip (fixture 12-17: empty Day of)', async () => {
    const { el, s } = await mount({ bare: true });
    expect(qa(el, '[data-leg]')).toEqual([]);
    expect(s.calls.some((c) => c.path.endsWith('/manifest'))).toBe(false);
  });
  it('kid chips: allergy, paid state and unmet checks', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-kid]').map((k) => k.dataset.kid)).toEqual(['k3', 'k1', 'k2']);
    expect(q(el, '[data-kid=k2] [data-allergy]').textContent).toBe('Allergy: Peanut');
    expect(q(el, '[data-kid=k2] [data-paid]').textContent).toBe('Part paid');
    expect(q(el, '[data-kid=k2] [data-unmet]').textContent).toBe('Needs: Waiver');
    expect(q(el, '[data-kid=k1] [data-unmet]')).toBeNull();
    expect(q(el, '[data-kid=k3] [data-paid]').textContent).toBe('Credit');
  });
  it('headcount +/- and tap-to-check go out with key + client; undo sends clear', async () => {
    const { el, s } = await mount();
    await tap(el, '[data-leg=l1] [data-act=plus]');
    expect(q(el, '[data-leg=l1] [data-count]').textContent).toBe('1 of 3');
    await tap(el, '[data-kid=k2] [data-act=check]');
    expect(q(el, '[data-leg=l1] [data-in]').textContent).toBe('2 checked in');
    await tap(el, '[data-kid=k2] [data-act=check]');
    const p = posts(s);
    expect(p.map((c) => [c.path, c.body.counted ?? c.body.dir])).toEqual([['/p/runs/api/day/runs/r1/legs/l1/count', 1], ['/p/runs/api/day/runs/r1/checks', 'in'], ['/p/runs/api/day/runs/r1/checks', 'clear']]);
    expect(new Set(p.map((c) => c.body.key)).size).toBe(3);
    expect(p[0].body.client).toMatch(/\w/);
    expect(p[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-sync]').textContent).toBe('All saved');
  });
  it('offline: writes wait in the queue with a visible count, then sync on reconnect', async () => {
    const { el, s } = await mount();
    s.offline = true;
    await tap(el, '[data-leg=l2] [data-act=leg]');
    await tap(el, '[data-kid=k3] [data-act=check]');
    await tap(el, '[data-leg=l2] [data-act=plus]');
    expect(q(el, '[data-sync]').textContent).toMatch(/^2 waiting to sync/);
    s.offline = false;
    window.dispatchEvent(new Event('online'));
    await wait();
    expect(q(el, '[data-sync]').textContent).toBe('All saved');
    expect(s.applied).toBe(2);
  });
  it('check-out: listed pickup + code from the pad; wrong code refused, code never kept', async () => {
    const { el, s } = await mount();
    await tap(el, '[data-kid=k1] [data-act=checkout]');
    expect(q(el, '[data-sheet] [data-act=release]').textContent).toBe('Release to Kit Rowe');
    for (const d of '1234') await tap(el, `[data-sheet] [data-key="${d}"]`);
    expect(q(el, '[data-code]').textContent).toBe('••••');
    await tap(el, '[data-sheet] [data-act=release]');
    expect(q(el, '[data-sheet] [role=alert]').textContent).toMatch(/does not match/);
    expect(q(el, '[data-code]').textContent).toBe('Type the pickup code');
    for (const d of CODE) await tap(el, `[data-sheet] [data-key="${d}"]`);
    await tap(el, '[data-sheet] [data-act=release]');
    expect(posts(s).at(-1).body).toMatchObject({ dependent: 'k1', leg: 'l1', pickup: 'p3', code: CODE });
    expect(q(el, '[data-sheet]')).toBeNull();
    expect(q(el, '[data-kid=k1]').textContent).toMatch(/gone home/);
    expect(q(el, '[data-note]').textContent).toBe('Sol Rowe went home with Kit Rowe.');
  });
  it('check-out with two pickups needs a pick; no pickup on file says call the office', async () => {
    const { el } = await mount();
    await tap(el, '[data-kid=k2] [data-act=check]');
    await tap(el, '[data-kid=k2] [data-act=checkout]');
    await tap(el, '[data-sheet] [data-act=release]');
    expect(q(el, '[data-sheet] [role=alert]').textContent).toBe('Pick who is collecting.');
    q(el, '[data-sheet]').dispatchEvent(new CustomEvent('close'));
    await wait();
    expect(q(el, '[data-sheet]')).toBeNull();
    await tap(el, '[data-kid=k3] [data-act=check]');
    await tap(el, '[data-kid=k3] [data-act=checkout]');
    expect(q(el, '[data-sheet] [role=alert]').textContent).toMatch(/No pickup person on file/);
  });
  it('red incident button: kind + words required, then queued with the leg and time', async () => {
    const { el, s } = await mount();
    await tap(el, '[data-act=incident]');
    await tap(el, '[data-incident] [data-act=send-incident]');
    expect(q(el, '[data-incident] [role=alert]').textContent).toBe('Pick what happened.');
    await pick(q(el, '[data-incident] li-segmented[data-field=kind]'), 'injury');
    await tap(el, '[data-incident] [data-who=k2]');
    await pick(q(el, '[data-incident] li-input[data-field=note]'), 'Scraped knee on the ramp');
    await tap(el, '[data-incident] [data-act=send-incident]');
    expect(posts(s).at(-1)).toMatchObject({ path: '/p/runs/api/day/runs/r1/incidents', body: { kind: 'injury', dependent: 'k2', leg: 'l1', note: 'Scraped knee on the ramp' } });
    expect(posts(s).at(-1).body.at).toBeGreaterThan(0);
    expect(q(el, '[data-incident]')).toBeNull();
  });
});

describe('li-admin-dayof helper', () => {
  it('names + headcount only: no badges, no check-in, no incident, even if the server overshares', async () => {
    const { el } = await mount({ role: 'helper' });
    expect(qa(el, '[data-leg]').length).toBe(3);
    expect(q(el, '[data-kid=k2]').textContent.trim()).toBe('Wren Vale');
    expect(q(el, '[data-allergy], [data-paid], [data-act=check], [data-act=incident], [data-in]')).toBeNull();
  });
  it('sun mode is remembered on this device', async () => {
    const { el, store } = await mount({ role: 'helper' });
    await tap(el, 'li-toggle[data-act=sun]');
    expect(q(el, '.day').classList.contains('sun')).toBe(true);
    expect(await store.meta('sun')).toBe(true);
  });
});

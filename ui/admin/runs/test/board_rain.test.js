// "Rain-check this trip" (BURN-DOUBLE-A1-02): the sheet shows the server's preview before the
// confirm exists, one confirm cancels once, a repeat reports the same totals.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/board.js';
import { cleanup } from '../../../kit/test/helpers.js';
import { rainCheck, rainOut } from '../src/board_api.js';
import { act, q, wait } from './helpers.js';
import { boardServer } from './board_mock.js';

afterEach(() => cleanup());
async function mount() {
  const s = boardServer();
  const el = document.createElement('li-runs-board');
  s.asked = 0;
  Object.assign(el, { run: 'r1', api: s.api, stepUp: async () => (s.asked++, (s.steppedUp = true)) });
  document.body.append(el);
  await wait();
  return { el, s };
}

describe('li-runs-board rain check', () => {
  it('rain-check previews real numbers first, then one confirm cancels', async () => {
    const { el, s } = await mount();
    const posts = () => s.calls.filter((c) => c.path.endsWith('/rain-check')).map((c) => c.body.preview);
    await act(el, 'rain');
    expect(q(el, '[data-preview]').textContent.replace(/\s+/g, ' ')).toMatch(/4 children from 3 families, issues \$250 in credit/);
    expect(q(el, '[data-next]').textContent).toMatch(/Nocturne late, Sun, Jan 17/);
    await act(el, 'rain-cancel');
    expect([q(el, '[data-rain]'), s.cancelled, posts()]).toEqual([null, false, [true]]);
    await act(el, 'rain');
    const go = q(el, '[data-act=rain-go]');
    go.click(); go.click();
    await wait();
    expect([s.rained, s.asked, q(el, '[data-rain]')]).toEqual([1, 1, null]);
    expect(posts()).toEqual([true, true, false, false]); // the 403 step_up, then its one retry
    expect(q(el, '[role=status]').textContent).toBe('Rain-checked: 4 seats, $250 in credit, 3 parents notified.');
    expect(q(el, '[data-cancelled]')).not.toBeNull();
  });
  it('rain-check on an empty trip says nobody is booked; a failed preview offers no confirm', async () => {
    const { el, s } = await mount();
    s.rows = [];
    await act(el, 'rain');
    expect(q(el, '[data-preview]').textContent).toMatch(/^Nobody is booked/);
    await act(el, 'rain-cancel');
    el.api = { ...s.api, post: async () => { throw Object.assign(new Error('x'), { status: 403, body: { error: 'forbidden' } }); } };
    await wait();
    await act(el, 'rain');
    expect([q(el, '[data-rain] [role=alert]') !== null, q(el, '[data-act=rain-go]')]).toEqual([true, null]);
  });
  it('rainCheck retries once after step-up; a repeat reports the same totals', async () => {
    const s = boardServer();
    let asked = 0;
    const go = () => rainCheck(s.api, 'r1', async () => { asked++; s.steppedUp = true; return true; });
    const v = await go();
    expect(v).toMatchObject({ seats: 4, guardians: 3, credit: 25000, notified: 3 });
    expect([await go(), asked, s.rained]).toEqual([v, 1, 1]);
    expect(rainOut({ next: [{ id: 'r7', title: 'Nocturne', starts: 5, tz: 'UTC' }, { id: 'bad id!' }] }).next).toHaveLength(1);
  });
});

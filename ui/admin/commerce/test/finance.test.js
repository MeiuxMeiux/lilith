import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, posts, q, qa, type } from './helpers.js';

afterEach(() => cleanup());
const P = '[data-order="01C"]';
const URL = '/p/commerce/admin/orders/01C/refund';

/** Refund 01C; `stepUp(s)` builds the prompt stand-in over the mock server. */
async function refund(stepUp) {
  const m = await mount('li-commerce-finance');
  m.asked = 0;
  m.el.stepUp = async () => ((m.asked += 1), stepUp(m.s));
  await act(m.el, P, 'refund');
  await type(m.el, 'text', 'damaged in post', P);
  await act(m.el, P, 'confirm');
  return m;
}

describe('li-commerce-finance', () => {
  it('totals by UTC day from integer cents, refunds netted, newest day first', async () => {
    const { el } = await mount('li-commerce-finance');
    const rows = qa(el, '[data-day]').map((r) => [...r.children].map((c) => c.textContent));
    expect(rows).toEqual([
      ['2026-11-21', '1', '$1,234.05', '$0.00', '$1,234.05'],
      ['2026-11-20', '2', '$59.99', '$10.00', '$49.99'],
      ['2026-11-19', '1', '$10.00', '$0.00', '$10.00'],
    ]);
  });

  it('refund without a fresh step-up: 403 step_up opens the prompt, then retries once', async () => {
    const { el, s, ...m } = await refund((srv) => ((srv.stepped = true), true));
    expect(m.asked).toBe(1);
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([
      [URL, { reason: 'damaged in post' }],
      [URL, { reason: 'damaged in post' }],
    ]);
    expect(q(el, '[role=status]').textContent).toBe('Refunded.');
  });

  it('cancelled step-up refunds nothing and says why', async () => {
    const { el, s, ...m } = await refund(() => false);
    expect(m.asked).toBe(1);
    expect(posts(s).map((c) => c.url)).toEqual([URL]);
    expect(q(el, `${P} li-input[data-field="text"]`).error).toMatch(/cancelled/);
  });

  it('a fresh step-up refunds on the first post, no prompt', async () => {
    const m = await mount('li-commerce-finance', { stepped: true });
    let asked = 0;
    m.el.stepUp = async () => ((asked += 1), true);
    await act(m.el, P, 'refund');
    await type(m.el, 'text', 'late', P);
    await act(m.el, P, 'confirm');
    expect([asked, posts(m.s).length]).toEqual([0, 1]);
  });

  it('403 shows No access', async () => {
    const { el } = await mount('li-commerce-finance', { status: 403 });
    expect(q(el, '[data-state="denied"]').textContent).toMatch(/No access/);
  });
});

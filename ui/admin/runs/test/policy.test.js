import { afterEach, describe, expect, it } from 'vitest';
import '../src/board.js';
import { cleanup } from '../../../kit/test/helpers.js';
import { checkPolicy, policy } from '../src/board_api.js';
import { act, pick, q, qa, wait } from './helpers.js';
import { boardServer } from './board_mock.js';

afterEach(() => cleanup());
async function mount(step = true) {
  const s = boardServer();
  const el = document.createElement('li-runs-policy');
  s.asked = 0;
  Object.assign(el, { api: s.api, stepUp: async () => (s.asked++, (s.steppedUp = step), step) });
  document.body.append(el);
  await wait();
  return { el, s };
}

describe('policy contract', () => {
  it('defaults are the placeholder rules; junk falls back', () => {
    expect(policy({ rules: { early: 'nope' } }).rules).toEqual({ cutoff_hours: 48, early: 'refund_or_credit', late: 'credit', no_show: 'none', credit_months: 12 });
    expect(checkPolicy({ cutoff_hours: 'x', credit_months: '0', text: 'short' }).err).toEqual({ cutoff_hours: expect.any(String), credit_months: expect.any(String), text: expect.any(String) });
  });
});

describe('li-runs-policy', () => {
  it('shows the draft as hidden from parents', async () => {
    const { el } = await mount();
    expect(q(el, '[data-live]').textContent).toBe('Version 1: draft, hidden from parents.');
    expect(q(el, 'li-segmented[data-field=early]').value).toBe('refund_or_credit');
    expect(q(el, 'li-input[data-field=credit_months]').value).toBe('12');
    expect(qa(el, '[data-versions] li')).toHaveLength(1);
  });
  it('rejects bad numbers in words, then saves a new unpublished version', async () => {
    const { el, s } = await mount();
    await pick(q(el, 'li-input[data-field=cutoff_hours]'), 'two days');
    await act(el, 'save-policy');
    expect(q(el, 'li-input[data-field=cutoff_hours]').error).toContain('whole number');
    expect(s.calls.some((c) => c.method === 'PUT')).toBe(false);
    await pick(q(el, 'li-input[data-field=cutoff_hours]'), '72');
    await pick(q(el, 'li-segmented[data-field=late]'), 'none');
    await act(el, 'save-policy');
    expect(s.calls.find((c) => c.method === 'PUT').body.rules).toEqual({ cutoff_hours: 72, early: 'refund_or_credit', late: 'none', no_show: 'none', credit_months: 12 });
    expect(q(el, '[data-live]').textContent).toBe('Version 2: draft, hidden from parents.');
  });
  it('publish asks for step-up, then the version is live', async () => {
    const { el, s } = await mount();
    await act(el, 'publish');
    expect(s.asked).toBe(1);
    expect(s.calls.at(-1).body).toEqual({ version: 1 });
    expect(q(el, '[data-live]').textContent).toBe('Version 1: live at checkout.');
    expect(q(el, 'li-button[data-act=publish]')).toBeNull();
  });
  it('refused step-up does not publish', async () => {
    const { el, s } = await mount(false);
    await act(el, 'publish');
    expect(s.policy.published).toBe(false);
    expect(q(el, '[role=alert]')).not.toBeNull();
  });
});

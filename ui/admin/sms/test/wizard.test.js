// The wizard against the mock W5-12b server: exact fetch calls per action, step-up retry
// once only, stale plan refresh, keeper-only and not-wired words, cap refusal without a
// raise control, focus on the result, masked ids only.
import { afterEach, describe, expect, it } from 'vitest';
import { act, mount, q, qa, text } from './helpers.js';
import { B, C, server } from './mock.js';
import { KEEPER_LIVE, NOT_WIRED, STALE } from '../src/words.js';

const GET = `GET ${B}`;
const APPROVE = `POST ${B}/approve`;
const APPLY = `POST ${B}/apply`;
const focused = (el) => el.shadowRoot.activeElement === q(el, '[data-result]');
afterEach(() => document.body.replaceChildren());

describe('load', () => {
  it('one GET; six steps with chips, per-step cost and totals', async () => {
    const s = server();
    const el = document.createElement('li-sms-setup');
    el.api = s.api;
    document.body.append(el);
    const { wait } = await import('./helpers.js');
    await wait();
    expect(s.lines().sort()).toEqual([GET, `GET ${C}`].sort());
    expect(qa(el, '[data-step]').map((li) => li.dataset.step)).toEqual(['subaccount', 'brand', 'campaign', 'service', 'number', 'webhooks']);
    expect(qa(el, '.chip').map((c) => c.dataset.state)).toEqual(Array(6).fill('pending'));
    expect(text(el, '[data-step="campaign"] [data-cost]')).toBe('$15.00 once + $10.00 a month');
    expect(text(el, '[data-step="subaccount"] [data-cost]')).toBe('no charge');
    expect(text(el, '[data-total-once]')).toBe('$19.00');
    expect(text(el, '[data-total-month]')).toBe('$11.15');
  });
});

describe('approve', () => {
  it('fresh session: approve then reload, plan_hash sent, CSRF on, focus to result', async () => {
    const { el, s } = await mount({ fresh: true });
    await act(el, 'approve');
    expect(s.lines()).toEqual([APPROVE, GET]);
    expect(s.calls[0].body).toEqual({ plan_hash: 'h1' });
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(s.stepUps).toBe(0);
    expect(qa(el, '.chip').map((c) => c.dataset.state)).toEqual(Array(6).fill('approved'));
    expect(text(el, '[data-result]')).toMatch(/Plan approved/);
    expect(focused(el)).toBe(true);
  });

  it('403 step_up: one passkey prompt, one retry', async () => {
    const { el, s } = await mount();
    await act(el, 'approve');
    expect(s.lines()).toEqual([APPROVE, APPROVE, GET]);
    expect(s.stepUps).toBe(1);
  });

  it('step-up that does not take: retries once only, then says so', async () => {
    const { el, s } = await mount({ sticky: true });
    await act(el, 'approve');
    expect(s.lines()).toEqual([APPROVE, APPROVE]);
    expect(s.stepUps).toBe(1);
    expect(text(el, '[data-result]')).toMatch(/fresh passkey confirmation/);
  });

  it('cancelled step-up: no retry', async () => {
    const { el, s } = await mount({ approve: false });
    await act(el, 'approve');
    expect(s.lines()).toEqual([APPROVE]);
    expect(text(el, '[data-result]')).toMatch(/cancelled/);
  });

  it('stale hash 409 refreshes the plan; the next approve sends the new hash', async () => {
    const { el, s } = await mount({ fresh: true, stale: true });
    await act(el, 'approve');
    expect(s.lines()).toEqual([APPROVE, GET]);
    expect(text(el, '[data-result]')).toBe(STALE);
    expect(focused(el)).toBe(true);
    s.calls.length = 0;
    await act(el, 'approve');
    expect(s.lines()).toEqual([APPROVE, GET]);
    expect(s.calls[0].body).toEqual({ plan_hash: 'h2' });
  });
});

describe('run', () => {
  const approved = async (o) => {
    const m = await mount({ fresh: true, ...o });
    await act(m.el, 'approve');
    m.s.calls.length = 0;
    return m;
  };

  it('fake provider: apply then reload; applied chips with masked ids only', async () => {
    const { el, s } = await approved();
    await act(el, 'run');
    expect(s.lines()).toEqual([APPLY, GET]);
    expect(s.calls[0].body).toEqual({});
    expect(qa(el, '.chip').map((c) => c.dataset.state)).toEqual(Array(6).fill('applied'));
    expect(qa(el, '[data-resource]').map((r) => r.textContent)).toEqual(Array(6).fill('***4821'));
    expect(text(el, '[data-result]')).toBe('Setup complete: 6 steps ran.');
    expect(focused(el)).toBe(true);
  });

  it('409 keeper_only live vs not_wired: distinct words, no reload', async () => {
    for (const [apply, words] of [['live', KEEPER_LIVE], ['not_wired', NOT_WIRED]]) {
      const { el, s } = await approved({ apply });
      await act(el, 'run');
      expect(s.lines()).toEqual([APPLY]);
      expect(text(el, '[data-result]')).toBe(words);
      expect(focused(el)).toBe(true);
      document.body.replaceChildren();
    }
    expect(KEEPER_LIVE).toMatch(/^Live setup is keeper-only/);
    expect(NOT_WIRED).toMatch(/not wired/);
  });

  it('402 cap refusal: cap and cost due shown, no raise control', async () => {
    const { el, s } = await approved({ apply: 'budget' });
    await act(el, 'run');
    expect(s.lines()).toEqual([APPLY]);
    expect(text(el, '[data-result]')).toMatch(/sms:setup spending cap refused this run: \$30\.15/);
    expect(text(el, '[data-cap]')).toMatch(/sms:setup/);
    expect(text(el, '[data-due]')).toBe('$30.15');
    expect(qa(el, 'li-button').map((b) => b.dataset.act)).toEqual(['approve', 'run', 'help']);
    expect(el.shadowRoot.innerHTML).not.toMatch(/raise/i);
  });

  it('502 step failure: reloads, failed chip, resume words', async () => {
    const { el, s } = await approved({ apply: 'failed' });
    await act(el, 'run');
    expect(s.lines()).toEqual([APPLY, GET]);
    expect(q(el, '[data-step="campaign"] .chip').dataset.state).toBe('failed');
    expect(text(el, '[data-result]')).toMatch(/Step "campaign" failed .* 2 steps before it applied/);
  });

  it('unapproved run: 409 not_approved in plain words', async () => {
    const { el, s } = await mount({ fresh: true });
    await act(el, 'run');
    expect(s.lines()).toEqual([APPLY]);
    expect(text(el, '[data-result]')).toMatch(/Approve the current plan/);
  });
});

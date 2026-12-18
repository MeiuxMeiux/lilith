import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, q, type } from './helpers.js';

afterEach(cleanup);
const B = 'li-mail-broadcasts';
async function drafted(opts) {
  const m = await mount(B, opts);
  await type(m.el, '[data-field="subject"]', 'Nocturne monthly');
  await type(m.el, '[data-field="text"]', 'New night themes are out.');
  return m;
}

describe('li-mail-broadcasts', () => {
  it('shows the dry-run count and cost before any send control exists', async () => {
    const { el, s } = await drafted({ count: 3 });
    expect(q(el, 'li-button[data-act="send"]')).toBeNull();
    await act(el, 'dry-run');
    expect(s.calls.map((c) => `${c.method} ${c.url}`)).toEqual(['POST /p/mail/admin/broadcasts', 'GET /p/mail/admin/broadcasts/1/dry-run']);
    expect(s.calls[0].body).toEqual({ list: 'newsletter', subject: 'Nocturne monthly', text: 'New night themes are out.' });
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-count]').textContent).toBe('3');
    expect(q(el, '[data-estimate]').textContent).toBe('$0.0038');
    expect(q(el, '[data-cap]').textContent).toBe('$5.00');
    expect(el.shadowRoot.activeElement).toBe(q(el, '#plan-h'));
    expect(q(el, 'li-button[data-act="send"]').textContent.trim()).toBe('Send to 3');
    await act(el, 'send');
    expect(s.queued).toEqual([1]);
    expect(s.stepUps).toBe(0);
    expect(q(el, '[role=status]').textContent).toBe('Queued 3 mails.');
    expect(q(el, '[data-plan]')).toBeNull();
  });

  it('editing after a dry run drops the count, so the next send is re-counted', async () => {
    const { el } = await drafted();
    await act(el, 'dry-run');
    await type(el, '[data-field="subject"]', 'Nocturne monthly (fixed)');
    expect(q(el, '[data-plan]')).toBeNull();
    expect(q(el, 'li-button[data-act="send"]')).toBeNull();
  });

  it('over the cap: send triggers step-up via the shell client, then the refusal is explained', async () => {
    const { el, s } = await drafted({ count: 4000, cap: 2_000_000, spent: 0 });
    await act(el, 'dry-run');
    expect(q(el, '[data-over]').textContent).toMatch(/pass the cap.*passkey.*Only the owner can raise/s);
    expect(q(el, 'li-button[data-act="send"]').textContent.trim()).toBe('Confirm with passkey and send');
    await act(el, 'send');
    expect(s.stepUps).toBe(1);
    expect(s.calls.filter((c) => c.url.endsWith('/send'))).toHaveLength(2);
    expect(s.queued).toEqual([]);
    expect(q(el, '[role=status]').textContent).toBe('Not sent: this broadcast is over the mail budget cap.');
  });

  it('a cancelled step-up sends nothing and says so', async () => {
    const { el, s } = await drafted({ count: 4000, cap: 2_000_000, approve: false });
    await act(el, 'dry-run');
    await act(el, 'send');
    expect(s.stepUps).toBe(1);
    expect(s.queued).toEqual([]);
    expect(q(el, '[role=status]').textContent).toMatch(/cancelled, so nothing was sent/);
  });

  it('cap 0 explains how the owner raises it; there is no raise control', async () => {
    const { el } = await drafted({ count: 2, cap: 0 });
    await act(el, 'dry-run');
    const why = q(el, '[data-cap-zero]').textContent;
    expect(why).toMatch(/cap is \$0, so no broadcast can be sent yet/);
    expect(why).toMatch(/Only the owner can raise the mail:broadcast budget cap/);
    const labels = [...el.shadowRoot.querySelectorAll('li-button')].map((b) => b.textContent.toLowerCase());
    expect(labels.some((t) => /raise|cap|budget/.test(t))).toBe(false);
    expect(el.shadowRoot.querySelector('a[href]')).toBeNull();
  });

  it('missing fields are refused before any request', async () => {
    const { el, s } = await mount(B);
    await act(el, 'dry-run');
    expect(s.calls).toEqual([]);
    expect(q(el, '[role=status]').textContent).toMatch(/Fill in the list, subject and message/);
  });
});

import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, q, qa, type } from './helpers.js';
import { sanction } from '../src/api.js';
import { server } from './mock.js';

afterEach(() => cleanup());
const C2 = '[data-item="c2"]';
const MEM = '[data-part="members"]';
const sent = (s) => s.writes().map((c) => [c.method, c.url, c.body, c.headers.get('x-csrf-token')]);

describe('li-admin-community queue', () => {
  it('lists entries: excerpt text, held, flag count, reasons, author', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-item]').map((n) => n.dataset.item)).toEqual(['c1', 'c2']);
    expect(q(el, '[data-item="c1"] [data-excerpt]').textContent).toBe('First night at Nocturne.');
    expect(q(el, '[data-item="c1"] [data-held]')).not.toBeNull();
    expect(q(el, `${C2} [data-flags]`).textContent).toBe('2 flags');
    expect(qa(el, `${C2} [data-reason]`).map((n) => n.textContent)).toEqual(['Abuse', 'Spam']);
    expect(q(el, `${C2} [data-author]`).textContent).toBe('m-ivy');
  });

  it('excerpts are escaped text, never markup', async () => {
    const { el } = await mount();
    const p = q(el, `${C2} [data-excerpt]`);
    expect(p.textContent).toBe('<img src=x onerror=alert(1)><b>bold</b>');
    expect(el.shadowRoot.querySelector('img, b')).toBeNull();
  });

  it('empty queue says so', async () => {
    const { el } = await mount({ items: [] });
    expect(q(el, '[data-state="empty"]').textContent).toMatch(/Nothing waiting/);
  });

  it('approve asks for a reason, then POSTs it with CSRF and drops the entry', async () => {
    const { el, s } = await mount();
    await act(el, 'approve', C2);
    expect(q(el, `${C2} [role=group]`).dataset.confirm).toBe('approve');
    await type(el, 'reason', ' fine on review ', C2);
    await act(el, 'confirm', C2);
    expect(sent(s)).toEqual([['POST', '/p/community/mod/comments/c2/approve', { reason: 'fine on review' }, 'csrf-nocturne']]);
    expect(q(el, C2)).toBeNull();
    expect(q(el, '[role=status]').textContent).toMatch(/Approved/);
  });

  it('hide POSTs to hide; cancel sends nothing', async () => {
    const { el, s } = await mount();
    await act(el, 'hide', C2);
    await act(el, 'cancel', C2);
    expect(s.writes()).toEqual([]);
    await act(el, 'hide', C2);
    await type(el, 'reason', 'abusive', C2);
    await act(el, 'confirm', C2);
    expect(sent(s)).toEqual([['POST', '/p/community/mod/comments/c2/hide', { reason: 'abusive' }, 'csrf-nocturne']]);
  });

  it('a blank reason is blocked inline and sends nothing', async () => {
    const { el, s } = await mount();
    await act(el, 'hide', C2);
    await type(el, 'reason', '   ', C2);
    await act(el, 'confirm', C2);
    expect(s.writes()).toEqual([]);
    expect(q(el, `${C2} li-input[data-field="reason"]`).error).toMatch(/Give a reason/);
  });

  it('a server 422 lands inline in the confirm', async () => {
    const { el } = await mount({ write: 422 });
    await act(el, 'approve', C2);
    await type(el, 'reason', 'ok', C2);
    await act(el, 'confirm', C2);
    expect(q(el, `${C2} li-input[data-field="reason"]`).error).toMatch(/refused/);
    expect(q(el, C2)).not.toBeNull();
  });

  it('a 403 on a write turns the panel read-only', async () => {
    const { el } = await mount({ write: 403 });
    await act(el, 'approve', C2);
    await type(el, 'reason', 'ok', C2);
    await act(el, 'confirm', C2);
    expect(q(el, '[data-state="readonly"]').textContent).toMatch(/Read-only/);
    expect(q(el, '[data-item="c1"] li-button[data-act="approve"]')).toBeNull();
  });

  it('403 on the queue shows No access; 401 a sign-in prompt; 404 Community off', async () => {
    expect(q((await mount({ queue: 403 })).el, '[data-state="denied"]').textContent).toMatch(/No access/);
    cleanup();
    expect(q((await mount({ queue: 401 })).el, '[data-state="signin"]').textContent).toMatch(/Sign in again/);
    cleanup();
    expect(q((await mount({ queue: 404 })).el, '[data-state="off"]')).not.toBeNull();
  });
});

describe('li-admin-community members and rules', () => {
  it('ban from a queue author, with an expiry, POSTs reason + until', async () => {
    const { el, s } = await mount();
    await act(el, 'author', C2);
    expect(q(el, `${MEM} li-input[data-field="member"]`).value).toBe('m-ivy');
    await act(el, 'ban', MEM);
    await type(el, 'reason', 'repeat spam', MEM);
    await type(el, 'days', '7', MEM);
    const t0 = Date.now();
    await act(el, 'confirm', MEM);
    const [w] = s.writes();
    expect([w.method, w.url, w.body.reason, w.headers.get('x-csrf-token')]).toEqual(['POST', '/p/community/mod/members/m-ivy/ban', 'repeat spam', 'csrf-nocturne']);
    expect(Math.abs(w.body.until - (t0 + 7 * 86_400_000))).toBeLessThan(60_000);
    expect(q(el, `${MEM} [data-done]`).textContent).toMatch(/Ban: done for m-ivy/);
  });

  it('unban / shadow / unshadow hit their routes; no expiry means no until', async () => {
    const s = server();
    await sanction(s.api, 'm-ash', 'unban', 'appeal ok');
    await sanction(s.api, 'm-ash', 'shadow', 'brigading');
    await sanction(s.api, 'm-ash', 'unshadow', 'calmer', 3);
    expect(sent(s).map((c) => [c[1], c[2]])).toEqual([
      ['/p/community/mod/members/m-ash/unban', { reason: 'appeal ok' }],
      ['/p/community/mod/members/m-ash/shadow', { reason: 'brigading' }],
      ['/p/community/mod/members/m-ash/unshadow', { reason: 'calmer' }],
    ]);
  });

  it('a member action needs an id first', async () => {
    const { el, s } = await mount();
    await act(el, 'shadow', MEM);
    expect(q(el, `${MEM} li-input[data-field="member"]`).error).toMatch(/member id/);
    expect(q(el, `${MEM} [role=group]`)).toBeNull();
    expect(s.writes()).toEqual([]);
  });

  it('rules stay hidden for moderators (no community.rules) and on a 403 GET', async () => {
    const { el, s } = await mount();
    expect(q(el, '[data-part="rules"]')).toBeNull();
    expect(s.calls.some((c) => c.url === '/p/community/mod/rules')).toBe(false);
    cleanup();
    expect(q((await mount({ perms: ['*'], rules: 403 })).el, '[data-part="rules"]')).toBeNull();
  });

  it('admins see the rules and save them with CSRF', async () => {
    const { el, s } = await mount({ perms: ['community.*'] });
    expect(q(el, 'li-input[data-field="new_days"]').value).toBe('3');
    await type(el, 'new_days', '400');
    await act(el, 'save-rules');
    expect(s.writes()).toEqual([]);
    await type(el, 'new_days', '7');
    q(el, 'li-switch[data-field="links"]').shadowRoot.querySelector('[role=switch]').click();
    await act(el, 'save-rules');
    expect(sent(s)).toEqual([['PUT', '/p/community/mod/rules', { new_days: 7, links: false, max_mentions: 5 }, 'csrf-nocturne']]);
    expect(q(el, '[data-saved]').textContent).toBe('Hold rules saved.');
  });
});

import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, click, mount, opened, q, qa, type } from './helpers.js';
import { draftUrl, moves } from '../src/api.js';
import { STORY } from './mock.js';

afterEach(() => cleanup());
const sent = (s) => s.writes().map((c) => [c.method, c.url, c.body, c.headers.get('x-csrf-token')]);
const moveNames = (el) => qa(el, 'li-button[data-move]').map((b) => b.dataset.move);

describe('li-admin-desk list and pitch', () => {
  it('lists stories: headline text, status, assignee, lock holder', async () => {
    const { el, s } = await mount({ story: { ...STORY, lock: { holder: 'm-ivy', expires_at: 1 } } });
    expect(s.calls.some((c) => c.url === '/p/desk/stories?state=pending')).toBe(true);
    expect(qa(el, '[data-story]').map((n) => n.dataset.story)).toEqual(['s1']);
    expect(q(el, '[data-story="s1"] [data-status]').textContent).toBe('pending');
    expect(q(el, '[data-story="s1"] [data-assignee]').textContent).toBe('m-ash');
    expect(q(el, '[data-story="s1"] [data-lock]').textContent).toBe('Locked by m-ivy');
  });

  it('a status chip refetches that status', async () => {
    const { el, s } = await mount();
    q(el, 'li-button[data-state-chip="draft"]').click();
    await act(el, 'refresh');
    expect(s.calls.some((c) => c.url === '/p/desk/stories?state=draft')).toBe(true);
  });

  it('pitch POSTs kind + headline with CSRF; a blank headline sends nothing', async () => {
    const { el, s } = await mount();
    await act(el, 'pitch');
    expect(s.writes()).toEqual([]);
    expect(q(el, 'li-input[data-field="headline"]').error).toMatch(/headline/);
    await type(el, 'headline', ' Night market returns ');
    await act(el, 'pitch');
    expect(sent(s)).toEqual([['POST', '/p/desk/stories', { kind: 'news', headline: 'Night market returns' }, 'csrf-nocturne']]);
    expect(q(el, '[role=status]').textContent).toMatch(/Pitched/);
  });

  it('401 shows a sign-in prompt; 403 No access; 404 desk off', async () => {
    expect(q((await mount({ stories: 401 })).el, '[data-state="signin"]').textContent).toMatch(/Sign in again/);
    cleanup();
    expect(q((await mount({ stories: 403 })).el, '[data-state="denied"]').textContent).toMatch(/No access/);
    cleanup();
    expect(q((await mount({ stories: 404 })).el, '[data-state="off"]')).not.toBeNull();
  });
});

describe('li-admin-desk story', () => {
  it('moves come from the flow and live perms: illegal ones are absent', async () => {
    expect(moves('pitch', ['desk.pitch'])).toEqual([]);
    const { el } = await opened({ perms: ['desk.review', 'desk.write'] });
    expect(moveNames(el)).toEqual(['return']);
    cleanup();
    const all = await opened();
    expect(moveNames(all.el)).toEqual(['return', 'publish', 'reject']);
    expect(q(all.el, 'li-button[data-move="accept"]')).toBeNull();
  });

  it('the checklist explains blocked items and disables publish', async () => {
    const { el, s } = await opened();
    expect(q(el, '[data-check="words"] [data-why]').textContent).toBe('Blocks publish: 7 of 300 words');
    expect(q(el, '[data-check="momus"] [data-why]').textContent).toBe('Advice: verdict heavy');
    expect(q(el, 'li-button[data-move="publish"]').disabled).toBe(true);
    expect(q(el, '[data-publish-blocked]')).not.toBeNull();
    await click(el, 'li-button[data-move="publish"]');
    expect(s.writes()).toEqual([]);
  });

  it('a passing checklist lets publish POST with CSRF', async () => {
    const { el, s } = await opened({ checks: [{ id: 'headline', ok: true, blocking: true, detail: '' }] });
    await click(el, 'li-button[data-move="publish"]');
    expect(sent(s)).toEqual([['POST', '/p/desk/stories/s1/act/publish', { note: '' }, 'csrf-nocturne']]);
  });

  it('a 403 on a move shows a notice inline', async () => {
    const { el } = await opened({ act: 403 });
    await click(el, 'li-button[data-move="return"]');
    expect(q(el, '[data-error]').textContent).toMatch(/role cannot/);
  });

  it('a lock conflict (409) names the holder inline', async () => {
    const { el, s } = await opened({ lock: 409 });
    await act(el, 'lock', '[data-part="lock"]');
    expect(sent(s)).toEqual([['POST', '/p/desk/stories/s1/lock', {}, 'csrf-nocturne']]);
    expect(q(el, '[data-lock-error]').textContent).toMatch(/^Locked by m-ivy until/);
  });

  it('a lock held by someone else reads "Locked by X" and offers no take button', async () => {
    const { el } = await opened({ story: { ...STORY, lock: { holder: 'm-ivy', expires_at: 1 } } });
    expect(q(el, '[data-lock-state="theirs"]').textContent).toMatch(/Locked by m-ivy/);
    expect(q(el, 'li-button[data-act="lock"]')).toBeNull();
    expect(q(el, 'li-button[data-act="save"]')).toBeNull();
  });

  it('draft links: mint, rotate and revoke hit their URLs with CSRF', async () => {
    const { el, s } = await opened();
    await act(el, 'mint', '[data-part="links"]');
    expect(q(el, '[data-link="l1"] li-share').url).toBe(draftUrl('tok-1'));
    expect(q(el, '[data-link="l1"] [data-url]').textContent).toBe(draftUrl('tok-1'));
    await act(el, 'rotate', '[data-link="l1"]');
    expect(q(el, '[data-link="l1"]')).toBeNull();
    expect(q(el, '[data-link="l2"] li-share').url).toBe(draftUrl('tok-2'));
    await act(el, 'revoke', '[data-link="l2"]');
    expect(q(el, '[data-link]')).toBeNull();
    expect(sent(s).map((c) => [c[1], c[3]])).toEqual([
      ['/p/desk/stories/s1/links', 'csrf-nocturne'],
      ['/p/desk/links/l1/rotate', 'csrf-nocturne'],
      ['/p/desk/links/l2/revoke', 'csrf-nocturne'],
    ]);
  });
});

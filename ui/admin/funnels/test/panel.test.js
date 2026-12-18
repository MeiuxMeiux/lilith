import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { request, slugify } from '../src/api.js';
import { act, choose, mount, q, qa, said, type, view, words } from './helpers.js';

afterEach(() => cleanup());

describe('li-admin-funnels', () => {
  it('lists funnels with their state, and an empty state names the starters', async () => {
    const { el } = await mount();
    expect(q(el, '[data-funnel="wait"] .chip').textContent).toBe('Draft');
    const empty = await mount({ funnels: [] });
    expect(q(empty.el, '[data-empty]').textContent).toMatch(/waitlist, a free download, a newsletter or a launch/);
  });

  it('a starter becomes a draft funnel and goes live after a confirm, in under 10 clicks', async () => {
    const { el, s } = await mount({ funnels: [] });
    await act(el, 'new');
    await choose(el, 'li-select[data-field="starter"]', 'launch');
    await type(el, 'title', 'Nocturne Launch');
    await act(el, 'create');
    const made = s.calls.find((c) => c.url.endsWith('/index/new'));
    expect(made.body).toEqual({ starter: 'launch', slug: 'nocturne-launch', title: 'Nocturne Launch' });
    expect([...made.headers.values()]).toContain('csrf-nocturne');
    const v = view(el);
    expect(qa(v, '[data-step]').length).toBe(3);
    await act(v, 'live');
    expect(s.calls.some((c) => c.url.endsWith('/live'))).toBe(false); // nothing until confirmed
    await act(v, 'confirm');
    expect(s.calls.find((c) => c.url.endsWith('/live')).body).toEqual({ live: true });
    expect(said(v)).toMatch(/is live at \/p\/funnels\/nocturne-launch/);
    expect(q(v, '[data-act="offline"]')).not.toBeNull();
  });

  it('shows per-step numbers, edits words, and duplicates a variant as B', async () => {
    const { el, s } = await mount();
    await act(el, 'open', '[data-funnel="wait"]');
    const v = view(el);
    expect(q(v, '[data-step="1"] .num').textContent).toMatch(/4 views, 40% reach, 50% sign up/);
    expect(q(v, '[data-total]').textContent).toMatch(/2 leads in 30 days, 20% of visitors/);
    await act(v, 'edit', '[data-step="1"]');
    await type(words(el), 'consent', '');
    await act(words(el), 'save');
    expect(q(words(el), '[role="alert"]').textContent).toMatch(/consent line/);
    await type(words(el), 'consent', 'I agree to letters.');
    await type(words(el), 'headline', 'Hold my seat');
    await act(words(el), 'save');
    expect(s.calls.find((c) => c.url.endsWith('/variant/v1/copy')).body.headline).toBe('Hold my seat');
    await act(v, 'twin', '[data-step="1"]');
    expect(q(v, '[data-step="1"] [data-variant="B"]').textContent).toMatch(/Hold my seat/);
  });

  it('moves a lead, and hides leads from a role without funnels.leads', async () => {
    const { el, s } = await mount();
    await act(el, 'open');
    await choose(view(el), '[data-lead="l1"] li-select', 'won');
    expect(s.calls.at(-1).body).toEqual({ status: 'won' });
    expect(said(view(el))).toMatch(/is won/);
    const other = await mount({ leads: false });
    await act(other.el, 'open');
    expect(q(view(other.el), '[data-leads]')).toBeNull();
    await act(view(other.el), 'back');
    expect(view(other.el)).toBeNull();
    expect(q(other.el, '[data-funnel="wait"]')).not.toBeNull();
  });

  it('error states: denied list, failed list with retry, taken address', async () => {
    expect(q((await mount({ status: 403 })).el, '[data-mode="denied"]')).not.toBeNull();
    const f = await mount({ status: 500 });
    expect(q(f.el, '[data-act="retry"]')).not.toBeNull();
    f.s.status = 200;
    await act(f.el, 'retry');
    expect(q(f.el, '[data-funnel="wait"]')).not.toBeNull();
    const { el } = await mount();
    await act(el, 'new');
    await type(el, 'title', 'Wait');
    await act(el, 'create');
    expect(said(el)).toMatch(/address is taken/);
  });

  it('request and slugify check the form in plain words', () => {
    expect(slugify('  Nocturne: Spring Launch! ')).toBe('nocturne-spring-launch');
    expect(() => request({ starter: 'waitlist', title: '' })).toThrow(/name/);
    expect(() => request({ starter: '', title: 'x' })).toThrow(/starter/);
    expect(() => request({ starter: 'waitlist', title: 'x', slug: 'Bad Slug' })).toThrow(/lowercase/);
  });
});

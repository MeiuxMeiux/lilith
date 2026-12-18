// Preview links at a glance: three counted groups on a fixed clock (the 48-hour edge
// counts as expiring), revoked against expired both ended, Unused on 0 uses, and Make a
// new one that only refills the form (no call).
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, q, qa } from './helpers.js';
import { NOW } from './mock.js';
import { group, shape, spanOf, when } from '../src/api.js';

afterEach(() => cleanup());
const H = 3600_000;
const L = (id, o) => ({ id, label: id, created_at: NOW - 24 * H, expires_at: NOW + 72 * H, revoked_at: null, last_used_at: null, uses: 1, ...o });
const LINKS = [
  L('edge', { expires_at: NOW + 48 * H }),
  L('past', { expires_at: NOW + 48 * H + 1, uses: 0 }),
  L('rev', { revoked_at: NOW - H, expires_at: NOW + 200 * H, created_at: NOW - 520 * H }),
  L('exp', { expires_at: NOW, created_at: NOW - 24 * H, label: 'Venue <i>A</i>', uses: 0 }),
];
const ids = (el, g) => qa(el, `[data-group="${g}"] [data-link]`).map((r) => r.dataset.link);
const count = (el, g) => q(el, `[data-group-h="${g}"] [data-count]`).textContent;

describe('preview link groups', () => {
  it('fixed clock: 48 h exactly is expiring, 1 ms more is active; revoked and expired are both ended', () => {
    const [edge, past, rev, exp] = LINKS.map(shape);
    expect([edge, past, rev, exp].map((l) => group(l, NOW))).toEqual(['soon', 'active', 'ended', 'ended']);
    expect([when(rev, NOW), when(exp, NOW)]).toEqual(['revoked', 'expired']);
    expect([spanOf(rev), spanOf(exp), spanOf(L('x', { created_at: 0, expires_at: 0 }))]).toEqual(['720', '24', '168']);
  });
  it('panel: counted groups, Unused marks, revoke only on live links', async () => {
    const { el } = await mount({ links: LINKS });
    expect([ids(el, 'active'), ids(el, 'soon'), ids(el, 'ended')]).toEqual([['past'], ['edge'], ['exp', 'rev']]);
    expect([count(el, 'active'), count(el, 'soon'), count(el, 'ended')]).toEqual(['(1)', '(1)', '(2)']);
    expect(qa(el, '[data-unused]').map((u) => u.closest('[data-link]').dataset.link).sort()).toEqual(['exp', 'past']);
    expect(qa(el, 'li-button[data-act="revoke"]').map((b) => b.closest('[data-link]').dataset.link).sort()).toEqual(['edge', 'past']);
    expect(qa(el, 'li-button[data-act="refill"]').length).toBe(2);
  });
  it('an empty group says None; no links at all keeps the one empty line', async () => {
    const { el } = await mount({ links: [LINKS[0]] });
    expect(q(el, '[data-none="active"]').textContent).toBe('None.');
    cleanup();
    const b = await mount({ links: [] });
    expect(q(b.el, '[data-empty]')).not.toBeNull();
    expect(q(b.el, '[data-group-h]')).toBeNull();
  });
  it('Make a new one refills name and span and makes no API call', async () => {
    const { el, s } = await mount({ links: LINKS });
    const before = s.calls.length;
    await act(el, 'refill', '[data-link="exp"]');
    expect(s.calls.length).toBe(before);
    expect(q(el, 'li-input[data-field="label"]').value).toBe('Venue <i>A</i>');
    expect(q(el, 'li-segmented[data-field="span"]').value).toBe('24');
    expect(q(el, '[role=status]').textContent).toMatch(/Create link/);
    expect(q(el, 'i')).toBeNull();
    await act(el, 'refill', '[data-link="rev"]');
    expect(q(el, 'li-segmented[data-field="span"]').value).toBe('720');
    expect(s.calls.length).toBe(before);
  });
});

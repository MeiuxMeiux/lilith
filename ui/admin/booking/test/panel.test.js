import { afterEach, describe, expect, it } from 'vitest';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { B } from './mock.js';

afterEach(() => document.body.replaceChildren());

const card = (el, id) => `[data-request="${id}"]`;
const view = (el, v) => change(q(el, 'li-segmented[data-view]'), { value: v });

describe('li-booking requests', () => {
  it('loads open requests (new + held) with the date, place and message up front; badge = new', async () => {
    let seen = null;
    const on = (e) => (seen = e.detail);
    globalThis.addEventListener('li-nav-badge', on);
    const { el } = await mount();
    globalThis.removeEventListener('li-nav-badge', on);
    expect(qa(el, '[data-request]').map((n) => n.dataset.request)).toEqual(['r1', 'r2']);
    expect(text(el, `${card(el, 'r1')} .note`)).toContain('The Vault, Leeds');
    expect(text(el, `${card(el, 'r1')} [data-message]`)).toBe('Wedding, 120 guests.');
    expect(el.dataset.badge).toBe('1');
    expect(seen).toEqual({ id: 'booking', badge: '1' });
    expect(q(el, 'li-segmented[data-view]').options[0].label).toBe('Requests (1)');
  });

  it('Accept previews the mail, then moves and sends it from the booking address', async () => {
    const { el, s } = await mount();
    await act(el, 'accept', card(el, 'r1'));
    expect(text(el, '[data-preview]')).toContain('To ada@nocturne.test');
    expect(q(el, 'li-input[data-field="subject"]').value).toMatch(/^Confirmed: /);
    expect(q(el, 'textarea[data-field="text"]').value).toMatch(/^Hi Ada,/);
    await type(el, 'subject', 'Booked!');
    await act(el, 'confirm');
    expect(s.last(`${B}/r1/accept`)).toEqual({});
    expect(s.sent).toHaveLength(1);
    expect(s.sent[0]).toMatchObject({ address_id: 9, to: 'ada@nocturne.test', subject: 'Booked!' });
    expect(text(el, '[data-done]')).toBe('Accepted Ada Lane. Mail held, not sent (test mode).');
    expect(el.dataset.badge).toBe('');
    expect(q(el, '[data-action]')).toBeNull();
  });

  it('Hold sends hold_days and the mail follows the days until edited', async () => {
    const { el, s } = await mount();
    await act(el, 'hold', card(el, 'r1'));
    await type(el, 'hold-days', '9');
    expect(q(el, 'textarea[data-field="text"]').value).toContain('for 9 days');
    await act(el, 'confirm');
    expect(s.last(`${B}/r1/hold`)).toEqual({ hold_days: 9 });
    expect(q(el, `${card(el, 'r1')} [data-chip]`).dataset.chip).toBe('held');
  });

  it('Decline with the mail switched off sends no mail', async () => {
    const { el, s } = await mount();
    await act(el, 'decline', card(el, 'r2'));
    await change(q(el, 'li-switch[data-field="send"]'), { checked: false });
    expect(q(el, '[data-preview]')).toBeNull();
    await act(el, 'confirm');
    expect(s.last(`${B}/r2/decline`)).toEqual({});
    expect(s.sent).toHaveLength(0);
    expect(text(el, '[data-done]')).toBe('Declined Bo Reed.');
  });

  it('a double booking is refused until the owner switches the override on', async () => {
    const { el, s } = await mount({ clash: true });
    await act(el, 'accept', card(el, 'r1'));
    await act(el, 'confirm');
    expect(text(el, '[data-action-err]')).toContain('already booked');
    const ov = q(el, 'li-switch[data-field="override"]');
    expect(q(el, 'li-button[data-act="confirm"]').disabled).toBe(true);
    await change(ov, { checked: true });
    await act(el, 'confirm');
    expect(s.last(`${B}/r1/accept`)).toEqual({ override: true });
    expect(text(el, '[data-done]')).toMatch(/^Accepted Ada Lane/);
  });

  it('a short request on a booked day asks two questions; one yes never answers the other', async () => {
    const { el, s } = await mount({ clash: true, short: true });
    await act(el, 'accept', card(el, 'r1'));
    await act(el, 'confirm');
    await change(q(el, 'li-switch[data-field="override"]'), { checked: true });
    expect(q(el, 'li-switch[data-field="override-short"]')).toBeNull();
    await act(el, 'confirm');
    expect(text(el, '[data-action-err]')).toContain('shorter than your shortest');
    expect(q(el, 'li-button[data-act="confirm"]').disabled).toBe(true);
    await change(q(el, 'li-switch[data-field="override-short"]'), { checked: true });
    await act(el, 'confirm');
    expect(s.last(`${B}/r1/accept`)).toEqual({ override: true, override_short: true });
  });

  it('Reply only sends mail; Add note sends the note and no mail', async () => {
    const { el, s } = await mount();
    await act(el, 'reply', card(el, 'r1'));
    await act(el, 'confirm');
    expect(s.sent).toHaveLength(1);
    expect(s.calls.some((c) => c.url.startsWith(`${B}/r1/`))).toBe(false);
    await act(el, 'note', card(el, 'r1'));
    expect(q(el, '[data-preview]')).toBeNull();
    await type(el, 'note', 'Called back');
    await act(el, 'confirm');
    expect(s.last(`${B}/r1/note`)).toEqual({ note: 'Called back' });
    expect(s.sent).toHaveLength(1);
  });

  it('no mailbox: the action stands and says no mail went', async () => {
    const { el } = await mount({ noMail: true });
    await act(el, 'accept', card(el, 'r1'));
    await act(el, 'confirm');
    expect(text(el, '[data-done]')).toBe('Accepted Ada Lane. No mailbox is set up, so no mail went.');
  });

  it('403 on load is No access; 403 on an action names intake.manage', async () => {
    const { el } = await mount({ denied: true });
    expect(text(el, '[data-denied]')).toContain('intake.read');
    const ro = await mount({ readOnly: true });
    await act(ro.el, 'decline', card(ro.el, 'r1'));
    await act(ro.el, 'confirm');
    expect(text(ro.el, '[data-action-err]')).toContain('intake.manage');
  });

  it('filters by status', async () => {
    const { el } = await mount();
    await change(q(el, 'li-segmented[data-filter]'), { value: 'accepted' });
    expect(qa(el, '[data-request]').map((n) => n.dataset.request)).toEqual(['r3']);
    expect(q(el, `${card(el, 'r3')} li-button[data-act="cancel"]`)).not.toBeNull();
    await view(el, 'calendar');
    expect(q(el, '[data-calendar]')).not.toBeNull();
  });
});

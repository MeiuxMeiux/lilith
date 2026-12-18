// BK-09 Setup view: one sentence, 2-4 one-tap alternatives, undo, venue vs viewer zone.
import { afterEach, describe, expect, it } from 'vitest';
import { setupView, viewerZone, zoneLine } from '../src/setup.js';
import { act, change, mount, q, qa, text, wait } from './helpers.js';
import { SETUP } from './mock.js';

afterEach(() => document.body.replaceChildren());

const open = async (opts) => {
  const m = await mount(opts);
  await change(q(m.el, 'li-segmented[data-view]'), { value: 'setup' });
  return m;
};
const tapAlt = async (el, id) => (q(el, `[data-alt="${id}"] li-button[data-act="switch"]`).click(), await wait());

describe('li-booking setup', () => {
  it('shows the current sentence and the alternatives as one-tap cards', async () => {
    const { el, s } = await open();
    expect(s.calls.at(-1)).toMatchObject({ url: SETUP, method: 'GET' });
    expect(q(el, '[data-current]').dataset.current).toBe('request-confirm');
    expect(text(el, '[data-sentence]')).toBe('People ask for a date and you say yes, no, or hold it for them.');
    expect(qa(el, '[data-alt]').map((n) => n.dataset.alt)).toEqual(['charter-hourly', 'group-party']);
    expect(text(el, '[data-alt="group-party"] .note')).toBe('Why group-party');
    expect(q(el, 'li-button[data-act="undo-setup"]')).toBeNull();
    expect(qa(el, 'select, input[type="checkbox"], input[type="radio"]')).toEqual([]);
  });

  it('one tap switches, the view reloads, and undo puts the previous setup back', async () => {
    const { el, s } = await open();
    await tapAlt(el, 'charter-hourly');
    expect(s.last(SETUP)).toEqual({ to: 'charter-hourly' });
    expect(text(el, '[data-setup] [data-done]')).toBe('Switched to Whole charter by the hour. Undo puts it back.');
    expect(q(el, '[data-current]').dataset.current).toBe('charter-hourly');
    expect(text(el, '[data-last]')).toBe('Last: Whole charter by the hour by nocturne-admin');
    await act(el, 'undo-setup');
    expect(s.last(`${SETUP}/undo`)).toEqual({});
    expect(text(el, '[data-setup] [data-done]')).toBe('Back to Requests you confirm.');
    expect(q(el, '[data-current]').dataset.current).toBe('request-confirm');
  });

  it('a read-only role is told why, and nothing moves', async () => {
    const { el, s } = await open({ readOnly: true });
    await tapAlt(el, 'group-party');
    expect(text(el, '[data-setup] [data-err]')).toBe('Your role cannot change how bookings are taken (needs intake.manage).');
    expect(s.trail).toEqual([]);
  });

  it('the venue zone shows next to the viewer zone only when they differ', async () => {
    const same = await open({ zone: viewerZone() });
    expect(text(same.el, '[data-zones]')).toBe('');
    document.body.replaceChildren();
    const away = viewerZone() === 'Pacific/Kiritimati' ? 'Pacific/Pago_Pago' : 'Pacific/Kiritimati';
    const far = await open({ zone: away });
    expect(text(far.el, '[data-zones]')).toContain(`Times are the venue's (${away})`);
  });

  it('zoneLine reads both wall times; setupView keeps at most 4 alternatives', () => {
    const t = Date.UTC(2026, 11, 15, 17, 0);
    expect(zoneLine('UTC', 'UTC', t)).toBe('');
    expect(zoneLine('America/New_York', 'Europe/London', t)).toBe("Times are the venue's (America/New_York): Tue 12:00 there is Tue 17:00 where you are (Europe/London).");
    const v = setupView({ alternatives: Array.from({ length: 6 }, (_, i) => ({ id: `p${i}` })), history: [{ kind: 'weird' }] });
    expect(v.alternatives).toHaveLength(4);
    expect([v.zone, v.history[0].kind, v.can_undo]).toEqual(['UTC', 'switch', false]);
  });
});

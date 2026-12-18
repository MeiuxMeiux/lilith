import { afterEach, describe, expect, it } from 'vitest';
import { ago, busyWhy, health, line } from '../src/busy.js';
import { act, change, mount, q, text, type } from './helpers.js';
import { IMP } from './mock.js';

afterEach(() => document.body.replaceChildren());

const URL = 'https://calendar.google.com/calendar/ical/ada%40nocturne.test/private-s3cr3t/basic.ics';
const calendar = async (opts) => {
  const m = await mount(opts);
  await change(q(m.el, 'li-segmented[data-view]'), { value: 'calendar' });
  return m;
};
const writes = (s) => s.calls.filter((c) => c.url === IMP && c.method !== 'GET');

describe('li-booking busy times from his own calendar', () => {
  it('says only busy times are read; save sends the address once and never shows it again', async () => {
    const { el, s } = await calendar();
    expect(text(el, '[data-busy]')).toContain('Only busy times are read');
    expect(text(el, '[data-busy-line]')).toContain('No calendar connected');
    expect(text(el, '[data-busy-hosts]')).toContain('calendar.google.com');
    await type(el, 'busy-url', `  ${URL} `);
    await act(el, 'busy-save');
    expect(writes(s)).toEqual([{ url: IMP, method: 'PUT', body: { url: URL } }]);
    expect(text(el, '[data-busy-line]')).toBe('Last synced 5 minutes ago: 3 busy times close those days.');
    expect(text(el, '[data-busy-done]')).toContain('not shown again');
    expect(el.shadowRoot.innerHTML).not.toContain('s3cr3t');
    expect(q(el, 'li-input[data-field="busy-url"]')).toBeNull();
  });

  it('Remove clears it and the days reopen', async () => {
    const { el, s } = await calendar();
    await type(el, 'busy-url', URL);
    await act(el, 'busy-save');
    await act(el, 'busy-remove');
    expect(writes(s).map((c) => c.method)).toEqual(['PUT', 'DELETE']);
    expect(text(el, '[data-busy-line]')).toContain('No calendar connected');
    expect(text(el, '[data-busy-done]')).toContain('no longer close any day');
  });

  it('a bad address reads as plain words and nothing is saved', async () => {
    const { el } = await calendar();
    await type(el, 'busy-url', 'http://169.254.169.254/latest');
    await act(el, 'busy-save');
    expect(text(el, '[data-busy-err]')).toBe('That address will not work: the address must start with https://.');
    expect(text(el, '[data-busy-line]')).toContain('No calendar connected');
  });

  it('403 says which permission; 404 hides the card', async () => {
    const no = await calendar({ imp: 403 });
    expect(text(no.el, '[data-busy-err]')).toContain('calendar.manage');
    document.body.replaceChildren();
    const off = await calendar({ imp: 404 });
    expect(q(off.el, '[data-busy]')).toBeNull();
    expect(q(off.el, '[data-busy-err]')).toBeNull();
  });

  it('sync lines: never synced, failing, stale; a cancelled passkey keeps its words', () => {
    const now = 1_000_000_000_000;
    expect(line(health({ set: true, state: 'failing', last_try_ms: 0 }), now)).toContain('first sync runs within 10 minutes');
    expect(line(health({ set: true, state: 'failing', last_try_ms: now - 1 }), now)).toContain('could not be read yet');
    expect(line(health({ set: true, state: 'stale', last_good_ms: now - 2 * 864e5, count: 1 }), now)).toBe('Last good sync 2 days ago. Still using its 1 busy time until a sync works again.');
    expect(line(health({ state: 'weird' }), now)).toContain('No calendar connected');
    expect([ago(now, now), ago(now - 6e4, now), ago(now - 3 * 36e5, now)]).toEqual(['just now', '1 minute ago', '3 hours ago']);
    const cancelled = { kind: 'step_up_cancelled', message: 'Passkey confirmation was cancelled, so the action was not performed.' };
    expect(busyWhy(cancelled, () => 'x')).toBe(cancelled.message);
  });
});

// li-admin-onboarding: steps from the server ticked from live state, Open jumps to the
// panel, Hide dismisses for good, all-done reads one line; refusals in plain words.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
const q = (el, sel) => el.shadowRoot.querySelector(sel);
const all = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';

async function mount(opts) {
  const s = server(opts);
  const el = document.createElement('li-admin-onboarding');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

afterEach(() => {
  document.body.replaceChildren();
  history.replaceState(null, '', '/');
});

describe('li-admin-onboarding', () => {
  it('lists the steps with live ticks and a count; no native controls', async () => {
    const { el } = await mount({ done: ['passkey'] });
    expect(all(el, '[data-step]').map((n) => n.dataset.step)).toEqual(['passkey', 'page', 'event', 'bad']);
    expect(q(el, '[data-step="passkey"]').dataset.done).toBe('true');
    expect(text(el, '[data-step="passkey"] .name')).toContain('(done)');
    expect(text(el, '[data-count]')).toBe('1 of 4 done');
    expect(q(el, '[data-step="passkey"] [data-act="open"]')).toBeNull();
    expect(el.shadowRoot.querySelector('input, select, button, a')).toBeNull();
  });

  it('Open jumps to the step panel; an unsafe panel id gets no Open', async () => {
    const { el } = await mount();
    q(el, '[data-step="event"] [data-act="open"]').click();
    expect(location.hash).toBe('#/p/events');
    expect(q(el, '[data-step="bad"] [data-act="open"]')).toBeNull();
  });

  it('Hide posts the dismissal and the list goes away', async () => {
    const { el, s } = await mount();
    q(el, '[data-act="hide"]').click();
    await wait();
    expect(s.lines()).toContain('POST /admin/api/onboarding/dismiss');
    expect(q(el, '[data-onboarding]')).toBeNull();
  });

  it('dismissed before: nothing renders', async () => {
    const { el } = await mount({ dismissed: true });
    expect(q(el, '[data-onboarding]')).toBeNull();
  });

  it('every step done: one all-set line, still hideable', async () => {
    const { el } = await mount({ done: ['passkey', 'page', 'event', 'bad'] });
    expect(text(el, '[data-all]')).toContain('All set');
    expect(q(el, '[data-act="hide"]')).not.toBeNull();
  });

  it('a refused dismissal reads in plain words and keeps the list', async () => {
    const { el } = await mount({ refuse: 'forbidden' });
    q(el, '[data-act="hide"]').click();
    await wait();
    expect(text(el, '[data-result]')).toBe('Your account cannot do that.');
    expect(q(el, '[data-onboarding]')).not.toBeNull();
  });
});

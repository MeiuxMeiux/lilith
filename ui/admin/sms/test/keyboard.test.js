// Keyboard reach: both actions are li-buttons (native <button> inside), in reading order,
// nothing pulled out of the Tab sequence; Enter on the inner button acts; results take focus.
import { afterEach, describe, expect, it } from 'vitest';
import { mount, q, qa, wait } from './helpers.js';

afterEach(() => document.body.replaceChildren());

describe('keyboard', () => {
  it('approve then run, each a native button, result message takes focus', async () => {
    const { el, s } = await mount({ fresh: true });
    const stops = qa(el, 'li-button, button, a[href], [tabindex]').filter((n) => n.getAttribute('tabindex') !== '-1');
    expect(stops.map((n) => n.dataset.act)).toEqual(['keys', 'approve', 'run', 'help']); // keys = the key status card's link (L1-06)
    for (const n of qa(el, '[tabindex]')) expect(Number(n.getAttribute('tabindex'))).toBeLessThanOrEqual(0);
    for (const b of qa(el, 'li-button')) {
      const inner = b.shadowRoot.querySelector('button');
      expect(inner).not.toBeNull();
      expect(inner.hasAttribute('tabindex')).toBe(false);
    }
    q(el, 'li-button[data-act="approve"]').shadowRoot.querySelector('button').click();
    await wait();
    expect(s.calls.map((c) => c.method)).toEqual(['POST', 'GET']);
    expect(el.shadowRoot.activeElement).toBe(q(el, '[data-result]'));
  });
});

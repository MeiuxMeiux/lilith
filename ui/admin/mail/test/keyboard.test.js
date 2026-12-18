// Keyboard reach: every action is a native control (li-button wraps <button>, li-input and
// li-select are focusable, textarea is native), in reading order, with no positive or
// negative tabindex removing anything from the Tab sequence.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, choose, mount, qa, type } from './helpers.js';

afterEach(cleanup);
const STOPS = 'li-button, li-input, li-select, textarea, button, a[href], [tabindex]';
const order = (el) =>
  qa(el, STOPS)
    .filter((n) => n.getAttribute('tabindex') !== '-1')
    .map((n) => n.dataset.act ?? n.dataset.field ?? n.dataset.var ?? n.localName);

function reachable(el) {
  for (const n of qa(el, '[tabindex]')) expect(Number(n.getAttribute('tabindex'))).toBeLessThanOrEqual(0);
  for (const b of qa(el, 'li-button')) {
    const inner = b.shadowRoot.querySelector('button');
    expect(inner, b.textContent).not.toBeNull();
    expect(inner.hasAttribute('tabindex')).toBe(false);
  }
}

describe('keyboard', () => {
  it('compose: to, template, fields, then preview and send', async () => {
    const { el } = await mount('li-mail-compose');
    expect(order(el)).toEqual(['to', 'template', 'subject', 'text', 'send']);
    await choose(el, '[data-field="template"]', 'welcome');
    expect(order(el)).toEqual(['to', 'template', 'name', 'plan', 'preview', 'send']);
    reachable(el);
  });

  it('broadcast: fields, dry run, then focus lands on the count and send follows it', async () => {
    const { el } = await mount('li-mail-broadcasts');
    expect(order(el)).toEqual(['list', 'subject', 'text', 'dry-run']);
    await type(el, '[data-field="subject"]', 'Nocturne monthly');
    await type(el, '[data-field="text"]', 'New night themes are out.');
    await act(el, 'dry-run');
    expect(el.shadowRoot.activeElement.id).toBe('plan-h');
    expect(order(el)).toEqual(['list', 'subject', 'text', 'dry-run', 'send']);
    reachable(el);
  });

  it('deliverability: one copy button per host and value', async () => {
    const { el } = await mount('li-mail-deliver');
    expect(order(el).filter((a) => a.startsWith('copy'))).toHaveLength(8);
    reachable(el);
  });
});

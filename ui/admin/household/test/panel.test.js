import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa } from './helpers.js';
import { households, medical } from '../src/api.js';

afterEach(() => cleanup());

describe('li-admin-household', () => {
  it('lists households with flags only; junk dropped; missing contact/pickup warned', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-house]').map((r) => r.dataset.house)).toEqual(['g1', 'g2']);
    expect(qa(el, '[data-kid="k1"] [data-flag]').map((c) => c.textContent)).toEqual(['allergy', 'vegan', 'notes on file']);
    expect(q(el, '[data-kid="k2"]').textContent).toMatch(/Ash <b>x<\/b>/);
    expect(qa(el, '[data-house="g2"] [data-warn]').map((c) => c.textContent)).toEqual(['no emergency contact', 'no pickup person']);
    expect(q(el, '[data-kid="k2"] [data-act="medical"]')).toBeNull();
    expect(el.shadowRoot.textContent).not.toMatch(/epipen/);
  });

  it('search refetches with q', async () => {
    const { el, s } = await mount();
    await pick(q(el, 'li-input[data-field="q"]'), 'rook');
    expect(s.calls.at(-1).q).toEqual({ q: 'rook' });
    expect(qa(el, '[data-house]').map((r) => r.dataset.house)).toEqual(['g2']);
  });

  it('view medical asks a reason first, then shows the notes once, logged', async () => {
    const { el, s } = await mount();
    await act(el, 'medical', '[data-kid="k1"]');
    expect(q(el, 'li-modal').label).toBe('Medical notes: Wren');
    expect(q(el, '[data-act="read"]').hasAttribute('disabled')).toBe(true);
    await pick(q(el, 'li-input[data-field="reason"]'), 'Pickup day allergy check');
    await act(el, 'read');
    expect(s.reads).toEqual([{ id: 'k1', reason: 'Pickup day allergy check' }]);
    expect(s.calls.at(-1).headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-notes]').textContent).toMatch(/epipen/);
    expect(q(el, '[data-logged]').textContent).toMatch(/2026-12-08T15:00:00Z/);
    await act(el, 'done');
    expect(q(el, 'li-modal')).toBeNull();
    expect(el.shadowRoot.textContent).not.toMatch(/epipen/);
  });

  it('no medical perm: plain words in the dialog, nothing shown', async () => {
    const { el } = await mount({ medical: false });
    await act(el, 'medical', '[data-kid="k1"]');
    await pick(q(el, 'li-input[data-field="reason"]'), 'Pickup day allergy check');
    await act(el, 'read');
    expect(q(el, '[data-medical-err]').textContent).toBe('You need the medical view permission to read sealed notes.');
    expect(q(el, '[data-notes]')).toBeNull();
  });

  it('denied list says so; the api refuses a short reason without a call', async () => {
    const { el, s } = await mount({ status: 403 });
    expect(q(el, '[data-state="denied"]').textContent).toBe('You need the household view permission for this.');
    await expect(medical(s.api, 'k1', 'short')).rejects.toThrow(/at least 8/);
    expect(s.calls.filter((c) => c.method === 'POST')).toEqual([]);
    expect(households({ rows: [{ id: 'g', kids: [{ id: 'k', has_allergy: 'yes' }] }] })[0].kids[0].flags).toEqual([]);
  });
});

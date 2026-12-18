// BURN-DOUBLE-A2-01: the household list opens li-admin-profile for a guardian or a kid; Back
// returns to the list with the search kept; no medical text reaches the list or the profile.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, pick, q, qa, wait } from './helpers.js';
import { server } from './mock.js';
import { KID, profileServer } from './profile_mock.js';
import { client } from '../../shell/src/api.js';

afterEach(() => cleanup());

async function mount(data = KID()) {
  const h = server();
  const p = profileServer({ data });
  const fetch = (url, init) => (/\/profiles\//.test(String(url)) ? p.fetch(url, init) : h.fetch(url, init));
  const el = Object.assign(document.createElement('li-admin-household'), { api: client({ fetch, csrf: () => 'csrf-nocturne' }) });
  document.body.append(el);
  await wait();
  return { el, h, p };
}
const prof = (el) => q(el, 'li-admin-profile');
const inner = (el, sel) => prof(el)?.shadowRoot?.querySelector(sel);

describe('household -> profile', () => {
  it('every guardian and kid row has a labelled Profile button', async () => {
    const { el } = await mount();
    const names = qa(el, 'li-button[data-act="profile"]').map((b) => b.textContent.trim());
    expect(names).toEqual(['Profile of Morgan Vale', 'Profile of Wren', 'Profile of Ash <b>x</b>', 'Profile of Rook Lane', 'Profile of Lark']);
  });

  it('a kid row opens its profile (the server logs the view); Back keeps the search', async () => {
    const { el, h, p } = await mount();
    await pick(q(el, 'li-input[data-field="q"]'), 'morgan');
    await act(el, 'profile', '[data-kid="k1"]');
    await wait();
    expect(prof(el).dataset.profile).toBe('kid:k1');
    expect(p.calls[0].path).toBe('/p/household/api/admin/profiles/kid/k1');
    expect(p.log).toEqual(['view']);
    expect(inner(el, 'h2').textContent).toBe('Wren');
    expect(q(el, '[data-house]')).toBeNull();
    expect(q(el, '[data-act="back"]').textContent).toMatch(/morgan/);
    const before = h.calls.length;
    await act(el, 'back');
    expect(prof(el)).toBeNull();
    expect(q(el, 'li-input[data-field="q"]').value).toBe('morgan');
    expect(qa(el, '[data-house]').map((r) => r.dataset.house)).toEqual(['g1']);
    expect(h.calls.length).toBe(before);
  });

  it('a guardian row opens the guardian profile', async () => {
    const g = { ...KID(), id: 'g1', kind: 'guardian', name: 'Morgan Vale', guardian: null };
    const { el } = await mount(g);
    await act(el, 'profile', '[data-house="g1"] .head');
    await wait();
    expect(prof(el).dataset.profile).toBe('guardian:g1');
    expect(inner(el, 'h2').textContent).toBe('Morgan Vale');
  });

  it('medical stays behind the typed reason: never in the list or the profile', async () => {
    const { el, h } = await mount();
    expect(el.shadowRoot.innerHTML).not.toMatch(/epipen/i);
    await act(el, 'profile', '[data-kid="k1"]');
    await wait();
    expect(prof(el).shadowRoot.innerHTML).not.toMatch(/epipen|medical/i);
    expect(h.reads).toEqual([]);
  });
});

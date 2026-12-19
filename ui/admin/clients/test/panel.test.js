import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { request } from '../src/api.js';
import { act, card, channel, form, mount, q, qa, type } from './helpers.js';

afterEach(() => cleanup());
const posts = (s) => s.calls.filter((c) => c.method === 'POST');

describe('li-admin-clients', () => {
  it('lists clients with plan, channel and licence state; names as text', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-client]').map((c) => c.dataset.licence)).toEqual(['active', 'none']);
    expect(card(el, 'cl_a').querySelector('.label').textContent).toBe('<b>Night</b> owl');
    expect(q(el, 'b')).toBeNull();
    expect(card(el, 'cl_a').textContent).toMatch(/studio plan, skin nocturne\. Stable updates/);
    expect(card(el, 'cl_a').textContent).toMatch(/Licence active \(a1b2c3d4e5f60718\)\. Keys slot nocturne-mail/);
    expect(card(el, 'cl_b').textContent).toMatch(/Beta updates/);
    expect(card(el, 'cl_b').textContent).toMatch(/No licence linked/);
  });

  it('adds a client with the CSRF header and the channel from li-segmented', async () => {
    const { el, s } = await mount();
    await act(el, 'new');
    for (const [k, v] of [['name', ' Nocturne East '], ['plan', 'agency'], ['keys_slot', 'east-mail']]) await type(form(el), k, v);
    await channel(form(el), 'beta');
    await act(form(el), 'save');
    const p = posts(s)[0];
    expect(p.url).toBe('/p/licensing/admin/clients');
    expect(p.headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(p.body).toEqual({ name: 'Nocturne East', plan: 'agency', skin: '', brand: '', keys_slot: 'east-mail', channel: 'beta', licence: '' });
    expect(form(el)).toBeNull();
    expect(card(el, 'cl_new').textContent).toMatch(/Nocturne East/);
    expect(q(el, '[role="status"]').textContent).toBe('Client added.');
  });

  it('edits with the whole form prefilled and shows the activity timeline', async () => {
    const { el, s } = await mount();
    await act(el, 'edit', '[data-client="cl_b"]');
    expect(q(form(el), 'li-input[data-field="name"]').value).toBe('Nocturne Studio');
    await type(form(el), 'plan', 'agency');
    await act(form(el), 'save');
    expect(posts(s)[0].url).toBe('/p/licensing/admin/clients/cl_b');
    expect(posts(s)[0].body).toMatchObject({ name: 'Nocturne Studio', plan: 'agency', channel: 'beta' });
    expect(card(el, 'cl_b').textContent).toMatch(/agency plan/);
    await act(el, 'activity', '[data-client="cl_b"]');
    const lines = qa(el, '[data-client="cl_b"] [data-activity] li').map((l) => l.textContent);
    expect(lines).toEqual(['2026-09-22: Changed plan, keys slot by owner', '2026-09-21: Added by owner']);
  });

  it('refuses bad forms in plain words and never posts a key as a slot', async () => {
    const { el, s } = await mount({ fail: [400, 'unknown_licence'] });
    expect(() => request({ name: '', plan: 'studio' })).toThrow(/name/);
    expect(() => request({ name: 'N', plan: 'Studio Plan' })).toThrow(/Plan/);
    expect(() => request({ name: 'N', plan: 'studio', keys_slot: 'aaaaa-bbbbb-ccccc-ddddd-eeee5' })).toThrow(/never a key/);
    await act(el, 'new');
    await act(form(el), 'save');
    expect(posts(s)).toHaveLength(0);
    expect(q(form(el), '[role="status"]').textContent).toMatch(/Enter a name/);
    await type(form(el), 'name', 'N');
    await type(form(el), 'plan', 'studio');
    await type(form(el), 'licence', 'ffff0000ffff0000');
    await act(form(el), 'save');
    expect(q(form(el), '[role="status"]').textContent).toBe('No licence has that key id.');
  });

  it('shows no access to a role without the view permission', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-mode="denied"]')).not.toBeNull();
    expect(q(el, '[data-client]')).toBeNull();
  });
});

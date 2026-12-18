import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, flip, mount, q, qa, type } from './helpers.js';

afterEach(() => cleanup());
const posts = (s) => s.calls.filter((c) => c.method === 'POST');
const card = (el, slug) => q(el, `[data-coin="${slug}"]`);

describe('li-admin-coin', () => {
  it('lists coins with show state, link and destination; labels as text', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-coin]').map((c) => c.dataset.coin)).toEqual(['brass', 'key']);
    expect(card(el, 'brass').querySelector('.label').textContent).toBe('<b>Brass</b>');
    expect(q(el, 'b')).toBeNull();
    expect(card(el, 'brass').querySelector('li-switch').checked).toBe(true);
    expect(card(el, 'key').querySelector('li-switch').checked).toBe(false);
    expect(card(el, 'key').textContent).toMatch(/Show-only/);
    expect(card(el, 'brass').querySelector('li-input').value).toBe('https://nocturne.example/listen');
  });

  it('hiding a coin steps up, then saves the full settings with shown false and CSRF', async () => {
    const { el, s } = await mount();
    await flip(card(el, 'brass').querySelector('li-switch'), false);
    expect(s.asked).toBe(1);
    const p = posts(s);
    expect(p.length).toBe(2);
    expect(p[1].url).toBe('/p/coin/admin/coins');
    expect(p[1].body).toMatchObject({ slug: 'brass', shown: false, key_id: 7, key_slug: 'noct', token: 'coin_token' });
    expect(p[1].body).not.toHaveProperty('has_token');
    expect(p[1].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[role=status]').textContent).toMatch(/hidden/);
  });

  it('a coin with a token repoints; a show-only coin saves its address', async () => {
    const { el, s } = await mount({ stepped: true });
    await type(el, '[data-coin="brass"] li-input', 'https://nocturne.example/tonight');
    await act(el, 'point', '[data-coin="brass"]');
    expect(posts(s).map((c) => [c.url, c.body])).toEqual([['/p/coin/admin/coins/brass/repoint', { destination: 'https://nocturne.example/tonight' }]]);
    await type(el, '[data-coin="key"] li-input', 'https://nocturne.example/door');
    await act(el, 'point', '[data-coin="key"]');
    expect(posts(s)[1]).toMatchObject({ url: '/p/coin/admin/coins', body: { slug: 'key', destination: 'https://nocturne.example/door', shown: false } });
    expect(q(el, '[role=status]').textContent).toMatch(/now goes to/);
  });

  it('a cancelled passkey changes nothing and says so', async () => {
    const { el, s } = await mount({}, false);
    await flip(card(el, 'brass').querySelector('li-switch'), false);
    expect(posts(s).length).toBe(1);
    expect(q(el, '.err').textContent).toMatch(/cancelled/);
  });

  it('a provider failure is shown in plain words', async () => {
    const { el } = await mount({ fail: 502 });
    await act(el, 'point', '[data-coin="brass"]');
    expect(q(el, '.err').textContent).toMatch(/could not be reached/);
  });

  it('adds a show-only coin after checking the fields', async () => {
    const { el, s } = await mount({ coins: [], stepped: true });
    expect(q(el, '[data-empty]')).not.toBeNull();
    await act(el, 'new');
    await act(el, 'add');
    expect(posts(s)).toEqual([]);
    expect(q(el, '.err').textContent).toMatch(/every field/);
    const vals = { label: 'Pin', slug: 'pin', provider: 'https://coins.nocturne.example', key_id: '9', key_slug: 'pin9', destination: 'https://nocturne.example/' };
    for (const [k, v] of Object.entries(vals)) await type(el, `[data-new] li-input[data-field="${k}"]`, v);
    await act(el, 'add');
    expect(posts(s)[0].body).toEqual({ ...vals, key_id: 9, token: null, front: null, back: null, shown: true });
    expect(card(el, 'pin').textContent).toMatch(/pin9/);
  });

  it('a 403 overview shows no access', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-mode="denied"]')).not.toBeNull();
  });
});

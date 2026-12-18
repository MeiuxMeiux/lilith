import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, q, type } from './helpers.js';
import { contactOk } from '../src/api.js';
import { KEY } from './mock.js';

afterEach(() => cleanup());
const writes = (s) => s.calls.filter((c) => c.method !== 'GET');
const err = (el) => q(el, 'li-input[data-field="contact"]').error;

describe('li-admin-site', () => {
  it('shows the contact, the switch and the public key with its URL', async () => {
    const { el } = await mount();
    expect(q(el, 'li-input[data-field="contact"]')).not.toBeNull();
    expect(q(el, 'li-switch[data-field="indexnow"]').checked).toBe(false);
    expect(q(el, '[data-key]').textContent).toBe(KEY);
    expect(q(el, '[data-key-url]').textContent).toBe(`https://nocturne.example/${KEY}.txt`);
  });

  it('no key yet says so', async () => {
    const { el } = await mount({ key: '' });
    expect(q(el, '[data-state="nokey"]').textContent).toMatch(/No key yet/);
  });

  it('save PUTs contact + switch with the CSRF header', async () => {
    const { el, s } = await mount();
    await type(el, ' mailto:security@nocturne.example ');
    q(el, 'li-switch[data-field="indexnow"]').shadowRoot.querySelector('[role=switch]').click();
    await act(el, 'save');
    expect(writes(s).map((c) => [c.method, c.url])).toEqual([['PUT', '/admin/api/site/settings']]);
    expect(writes(s)[0].body).toEqual({ security_contact: 'mailto:security@nocturne.example', indexnow: true });
    expect(writes(s)[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[role=status]').textContent).toBe('Saved.');
  });

  it('a bad contact errors inline and sends nothing', async () => {
    const { el, s } = await mount();
    await type(el, 'http://nocturne.example');
    await act(el, 'save');
    expect(writes(s)).toEqual([]);
    expect(err(el)).toMatch(/mailto:/);
    await type(el, 'mailto:a@nocturne.example');
    expect(err(el)).toBe('');
  });

  it('a server 422 lands inline on the field', async () => {
    const { el } = await mount({ write: 422 });
    await type(el, 'https://nocturne.example/security');
    await act(el, 'save');
    expect(err(el)).toMatch(/https:\/\//);
  });

  it('rotate asks first, posts once, shows the new key; cancel posts nothing', async () => {
    const { el, s } = await mount();
    await act(el, 'rotate');
    await act(el, 'cancel');
    expect(writes(s)).toEqual([]);
    await act(el, 'rotate');
    expect(q(el, '[role=group]').textContent).toMatch(/stops answering/);
    await act(el, 'confirm');
    expect(writes(s).map((c) => [c.method, c.url])).toEqual([['POST', '/admin/api/site/settings/indexnow/rotate']]);
    expect(q(el, '[data-key]').textContent).not.toBe(KEY);
    expect(q(el, '[data-key-url]').textContent).toMatch(/feedface\.txt$/);
    expect(q(el, '[role=group]')).toBeNull();
  });

  it('403 shows the No access state', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-state="denied"]').textContent).toMatch(/No access/);
    expect(q(el, 'li-input')).toBeNull();
  });

  it('contactOk mirrors the server rule', () => {
    const good = ['mailto:security@nocturne.example', 'https://nocturne.example/security'];
    const bad = ['', 'mailto:@x.example', 'http://nocturne.example', 'mailto:a@b', 'https://x y.example', 'mailto:a@b@c.d'];
    expect(good.every(contactOk)).toBe(true);
    expect(bad.some(contactOk)).toBe(false);
  });
});

import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { cell, click, mount, q, qa, wait } from './helpers.js';
import { validName } from '../src/api.js';

afterEach(() => cleanup());
const writes = (s) => s.calls.filter((c) => c.method !== 'GET');
const flip = async (el, role, perm) => (cell(el, role, perm).querySelector('li-switch').shadowRoot.querySelector('[role=switch]').click(), await wait());
const type = async (el, v) => {
  const i = q(el, 'li-input[data-field="name"]');
  i.value = v;
  i.dispatchEvent(new Event('input', { bubbles: true }));
  await wait();
};

describe('li-admin-roles', () => {
  it('grid: perms x roles, built-in first, built-in cells read-only marks', async () => {
    const { el } = await mount();
    expect(qa(el, 'thead th[data-role]').map((t) => t.dataset.role)).toEqual(['owner', 'editor', 'writer']);
    expect(qa(el, 'tbody tr').map((r) => r.dataset.perm)).toEqual(['content.edit', 'content.view', 'support.view']);
    expect(cell(el, 'editor', 'content.edit').textContent.trim()).toBe('Yes');
    expect(cell(el, 'editor', 'support.view').textContent.trim()).toBe('No');
    expect(cell(el, 'editor', 'support.view').querySelector('li-switch')).toBeNull();
    expect(cell(el, 'writer', 'content.view').querySelector('li-switch').checked).toBe(true);
    expect(cell(el, 'writer', 'content.edit').querySelector('li-switch').checked).toBe(false);
  });

  it('a custom switch grants then revokes with CSRF', async () => {
    const { el, s } = await mount();
    await flip(el, 'writer', 'support.view');
    expect(writes(s).map((c) => `${c.method} ${c.url}`)).toEqual(['PUT /admin/api/roles/writer/perms/support.view']);
    expect(writes(s)[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[role=status]').textContent).toMatch(/Granted support.view to writer/);
    expect(cell(el, 'writer', 'support.view').querySelector('li-switch').checked).toBe(true);
    await flip(el, 'writer', 'content.view');
    expect(writes(s)[1]).toMatchObject({ method: 'DELETE', url: '/admin/api/roles/writer/perms/content.view' });
    expect(cell(el, 'writer', 'content.view').querySelector('li-switch').checked).toBe(false);
  });

  it('copy asks for a name, posts {from, name} and adds the custom column', async () => {
    const { el, s } = await mount();
    await click(el, '[data-role="editor"] li-button[data-act="copy"]');
    expect(q(el, '[data-copy="editor"]')).not.toBeNull();
    await type(el, 'Bad Name');
    await click(el, 'li-button[data-act="create"]');
    expect(writes(s)).toEqual([]);
    expect(q(el, '[role=status]').textContent).toMatch(/lowercase/);
    await type(el, 'night_desk');
    await click(el, 'li-button[data-act="create"]');
    expect(writes(s).map((c) => [c.url, JSON.parse(c.body)])).toEqual([['/admin/api/roles', { from: 'editor', name: 'night_desk' }]]);
    expect(q(el, '[data-copy]')).toBeNull();
    expect(cell(el, 'night_desk', 'content.edit').querySelector('li-switch').checked).toBe(true);
  });

  it('cancel closes the copy form without a request', async () => {
    const { el, s } = await mount();
    await click(el, '[data-role="owner"] li-button[data-act="copy"]');
    await click(el, 'li-button[data-act="cancel"]');
    expect(q(el, '[data-copy]')).toBeNull();
    expect(writes(s)).toEqual([]);
  });

  it('a refused toggle (409) explains and shows the server state again', async () => {
    const { el } = await mount({ write: 409 });
    await flip(el, 'writer', 'support.view');
    expect(q(el, '[role=status]').textContent).toMatch(/built-in and cannot change/);
    expect(q(el, '[role=status]').className).toBe('err');
    expect(cell(el, 'writer', 'support.view').querySelector('li-switch').checked).toBe(false);
  });

  it('403 shows the No access state', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-state="denied"]').textContent).toMatch(/No access/);
    expect(q(el, 'table')).toBeNull();
  });

  it('validName mirrors the server rule', () => {
    expect(validName('night_desk')).toBe(true);
    for (const b of ['', 'Night', '1x', 'a.b', 'a-b', 'a'.repeat(65)]) expect(validName(b)).toBe(false);
  });
});

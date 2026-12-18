// H-01 lazy panels: a panel's chunk is imported the first time its route is shown, exactly
// once, and only its own; a deep link loads its panel; a failed import shows the error
// card and Retry imports again. Loaders are wrapped (src/panels.js `loaders` is mutable)
// so each import is counted and defines a stand-in element instead of the real panel.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { loaders, pkgOf } from '../src/panels.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { definePanel, server } from './mock.js';

const wait = async (n = 8) => { for (let i = 0; i < n; i++) await settle(); };
const sr = (el, q) => el.shadowRoot.querySelector(q);
const host = (el) => sr(el, 'li-admin-panel')?.shadowRoot;
const panelTag = (el) => host(el)?.querySelector('.mount')?.firstElementChild?.localName;
const NAV = [
  { id: 'roles', label: 'Roles', tag: 'li-admin-roles', group: 'People', enabled: true },
  { id: 'keys', label: 'Keys', tag: 'li-admin-keys', group: 'People', enabled: true },
  { id: 'held', label: 'Held', tag: 'li-admin-held', group: 'People', enabled: true },
  { id: 'desk', label: 'Desk', tag: 'li-admin-desk', group: 'People', enabled: true },
];
const real = { ...loaders };
let spies;
let failDesk;

beforeEach(() => {
  failDesk = 0;
  spies = {};
  for (const p of Object.keys(loaders)) {
    spies[p] = vi.fn(async () => {
      if (p === 'desk' && failDesk-- > 0) throw new Error('chunk fetch failed');
      definePanel(`li-admin-${p}`);
    });
    loaders[p] = spies[p];
  }
});
afterEach(() => (cleanup(), vi.unstubAllGlobals(), Object.assign(loaders, real)));

async function mount(hash) {
  const s = server();
  s.nav.panels = structuredClone(NAV);
  vi.stubGlobal('fetch', s.fetch);
  history.replaceState(null, '', hash);
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  return el;
}
const go = async (id) => ((location.hash = `#/p/${id}`), window.dispatchEvent(new HashChangeEvent('hashchange')), wait());
const calls = () => Object.fromEntries(Object.entries(spies).filter(([, f]) => f.mock.calls.length).map(([p, f]) => [p, f.mock.calls.length]));

describe('lazy panel chunks', () => {
  it('the shell entry imports no panel module eagerly', () => {
    expect(customElements.get('li-admin-roles')).toBeUndefined();
    expect(customElements.get('li-skin-builder')).toBeUndefined();
    expect(customElements.get('li-admin-shell')).toBeDefined();
    expect(customElements.get('li-admin-panel')).toBeDefined();
  });

  it('navigating to a panel imports exactly its chunk, once', async () => {
    const el = await mount('#');
    expect(panelTag(el)).toBe('li-admin-roles'); // landing = first panel
    expect(calls()).toEqual({ roles: 1 });
    await go('keys');
    expect(panelTag(el)).toBe('li-admin-keys');
    expect(calls()).toEqual({ roles: 1, keys: 1 });
    await go('roles');
    await go('keys');
    expect(panelTag(el)).toBe('li-admin-keys');
    expect(calls()).toEqual({ roles: 1, keys: 1 });
  });

  it('a deep link loads and mounts its panel', async () => {
    const el = await mount('#/p/held');
    expect(panelTag(el)).toBe('li-admin-held');
    expect(calls()).toEqual({ held: 1 });
  });

  it('a failed import shows the error card; Retry imports again and mounts', async () => {
    failDesk = 1;
    const el = await mount('#/p/desk');
    expect(host(el).querySelector('[role=alert]').textContent).toContain('chunk fetch failed');
    expect(panelTag(el)).toBeUndefined();
    host(el).querySelector('[role=alert] li-button').click();
    await wait();
    expect(host(el).querySelector('[role=alert]')).toBeNull();
    expect(panelTag(el)).toBe('li-admin-desk');
    expect(spies.desk).toHaveBeenCalledTimes(2);
  });

  it('maps every nav tag shape to its package and nothing else', () => {
    expect(pkgOf('li-skin-builder')).toBe('skins');
    expect(pkgOf('li-commerce-counter')).toBe('commerce');
    expect(pkgOf('li-sms-setup')).toBe('sms');
    expect(pkgOf('li-tickets')).toBe('tickets');
    expect(pkgOf('li-admin-plugin-settings')).toBe('plugin-settings');
    expect(pkgOf('li-admin-nope')).toBe('');
    expect(pkgOf('li-nocturne-events')).toBe('');
    expect(pkgOf('li-admin-toString')).toBe('');
  });
});

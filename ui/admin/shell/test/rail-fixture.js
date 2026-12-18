// Shared fixture for the rail/palette shell tests (fictional product "Nocturne"): a nav
// document with registry fields, perms and a user id, plus shadow-DOM query helpers.
import { vi } from 'vitest';
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';
import { PREFIX } from '../src/rail.js';

export const wait = async (n = 6) => { for (let i = 0; i < n; i++) await settle(); };
export const P = (id, label, group, extra = {}) => ({ id, label, group, tag: 'li-skin-builder', enabled: true, ...extra });
export const DOC = {
  product: 'Nocturne', user: 'u1', perms: ['nocturne_events.view'],
  panels: [
    P('home', 'Overview', 'Home', { icon: 'house' }),
    P('events', 'Events', 'Content', { perm: 'nocturne_events.view', keywords: ['gigs'] }),
    P('guests', 'Guests', 'Content', { perm: 'nocturne_guests.view' }),
    ...Array.from({ length: 10 }, (_, i) => P(`m${i}`, `Media ${i}`, 'Content/Media', { order: i })),
    P('theme', 'Theme', 'Settings'),
  ],
};

export async function mount(doc = DOC) {
  const s = server();
  s.nav = structuredClone(doc);
  vi.stubGlobal('fetch', s.fetch);
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  return el;
}
export const nav = (el) => el.shadowRoot.querySelector('li-admin-nav').shadowRoot;
export const head = (el, k) => nav(el).querySelector(`[data-key="${k}"]`);
// Visible links only (NAV-PERF-FIX: closed groups, filtered rows and the collapsed tree stay mounted, `hidden`).
export const shown = (a) => !a.closest('[hidden]');
export const ids = (el) => [...nav(el).querySelectorAll('a[data-id]')].filter(shown).map((a) => a.dataset.id);
export const stored = () => JSON.parse(localStorage.getItem(`${PREFIX}:u1`));

// W3-05b shell spaces: land in the landing space, switch (icon-led segmented buttons, never a bare 'Space' select), re-pin via PUT with
// CSRF, no switcher without a rail, 403 no-access state, Account in the header.
import '../../../kit/test/setup.js';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { cleanup } from '../../../kit/test/helpers.js';
import { definePanel, json, server } from './mock.js';
import { wait } from './rail-fixture.js';
import doc from './fixtures/nav-spaces.json';

let s;
beforeEach(() => {
  localStorage.clear();
  history.replaceState(null, '', '#');
  for (const p of doc.panels) definePanel(p.tag);
});
afterEach(() => (cleanup(), vi.unstubAllGlobals()));

async function mount(d = doc, routes = {}) {
  s = server({
    'PUT /admin/api/nav/landing': (req, st) => ((st.nav.landing = req.body.space), json({ landing: req.body.space })),
    ...routes,
  });
  s.nav = structuredClone(d);
  vi.stubGlobal('fetch', s.fetch);
  const el = document.createElement('li-admin-shell');
  el.setAttribute('csrf', 'tok-1');
  document.body.append(el);
  await wait();
  return el;
}
const sr = (el, q) => el.shadowRoot.querySelector(q);
const ids = (el) => [...sr(el, 'li-admin-nav').shadowRoot.querySelectorAll('a[data-id]')].filter((a) => !a.closest('[hidden]')).map((a) => a.dataset.id);
const sw = (el) => sr(el, 'li-admin-spaces');
const panelTag = (el) => sr(el, 'li-admin-panel')?.shadowRoot.querySelector('.mount')?.firstElementChild?.localName;
async function pick(el, value) {
  sw(el).shadowRoot.querySelector(`button[data-space="${value}"]`).click();
  await wait();
}

describe('shell spaces', () => {
  it('lands in the landing space and shows only its panels', async () => {
    const el = await mount();
    expect(ids(el)).toEqual(['nocturne-desk-drafts', 'nocturne-desk-posts']);
    expect(panelTag(el)).toBe('li-nocturne-desk-drafts');
    const btns = [...sw(el).shadowRoot.querySelectorAll('[role=radiogroup] button[role=radio]')];
    expect(btns.length).toBe(3);
    expect(btns.filter((b) => b.getAttribute('aria-checked') === 'true').map((b) => b.dataset.space)).toEqual(['desk']);
    expect(btns.every((b) => b.querySelector('svg.glyph, .tile'))).toBe(true);
    expect(sw(el).shadowRoot.querySelector('li-select')).toBeNull();
    expect(sw(el).shadowRoot.textContent).not.toMatch(/\bSpace\b/);
    expect(sw(el).shadowRoot.querySelector('[data-landing]')).not.toBeNull();
    expect(el.shadowRoot.querySelectorAll('select, input[type=checkbox], input[type=radio]').length).toBe(0);
  });

  it('switching opens the space landing panel; "Land here" re-pins via PUT with CSRF', async () => {
    const el = await mount();
    await pick(el, 'newsroom');
    expect(ids(el)).toEqual(['nocturne-news-queue']);
    expect(location.hash).toBe('#/p/nocturne-news-queue');
    sw(el).shadowRoot.querySelector('[data-pin]').click();
    await wait();
    const put = s.calls.find((c) => c.method === 'PUT');
    expect([put.url, put.body, put.headers.get('x-csrf-token')]).toEqual(['/admin/api/nav/landing', { space: 'newsroom' }, 'tok-1']);
    expect(sw(el).shadowRoot.querySelector('[data-pin]')).toBeNull();
    expect(sw(el).shadowRoot.querySelector('[data-landing]')).not.toBeNull();
  });

  it('a hash link to another space moves the rail there', async () => {
    const el = await mount();
    location.hash = '#/p/nocturne-tools-overview';
    window.dispatchEvent(new Event('hashchange'));
    await wait();
    expect(ids(el)).toEqual(['nocturne-tools-overview']);
    expect(sw(el).current).toBe('home');
  });

  it('no switcher when the nav says rail: false', async () => {
    const el = await mount({ ...doc, rail: false, spaces: [doc.spaces[1]] });
    expect(sw(el)).toBeNull();
    expect(ids(el)).toEqual(['nocturne-desk-drafts', 'nocturne-desk-posts']);
  });

  it('a 403 no_spaces nav shows the no-access state and no panels', async () => {
    const el = await mount(doc, { 'GET /admin/api/nav': () => json({ error: 'no_spaces' }, 403) });
    expect(sr(el, '[data-denied] h1').textContent).toBe('No admin access');
    expect(ids(el)).toEqual([]);
    expect(sr(el, 'li-admin-panel')).toBeNull();
  });

  it('personal panels are header buttons, outside every space', async () => {
    const el = await mount();
    expect(ids(el)).not.toContain('account');
    sr(el, '[data-personal="account"]').click();
    await wait();
    expect(panelTag(el)).toBe('li-nocturne-account');
    expect(sw(el).current).toBe('desk');
  });
});

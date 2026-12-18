// 360 px layout + panel error boundary. happy-dom has no layout engine, so width is
// proven through matchMedia (driven by the viewport) and the stylesheet's breakpoint.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { readFileSync } from 'node:fs';
import '../src/index.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { definePanel, server } from './mock.js';

const wait = async (n = 6) => { for (let i = 0; i < n; i++) await settle(); };
afterEach(() => (cleanup(), vi.unstubAllGlobals(), window.happyDOM.setViewport({ width: 1024 })));
async function mount(edit) {
  const s = server();
  edit?.(s.nav);
  vi.stubGlobal('fetch', s.fetch);
  history.replaceState(null, '', '#');
  const el = document.createElement('li-admin-shell');
  document.body.append(el);
  await wait();
  return el;
}
const sr = (el, q) => el.shadowRoot.querySelector(q);
const menu = (el) => [...el.shadowRoot.querySelectorAll('li-button')].find((b) => b.textContent.trim() === 'Menu');

describe('shell at 360 px', () => {
  it('collapses to one column with the nav behind a Menu toggle', async () => {
    window.happyDOM.setViewport({ width: 360, height: 740 });
    const el = await mount();
    expect(sr(el, '.shell').hasAttribute('data-narrow')).toBe(true);
    expect(sr(el, '#side').hidden).toBe(true);
    menu(el).click();
    await wait();
    expect(sr(el, '#side').hidden).toBe(false);
    expect(menu(el).shadowRoot.querySelector('button').getAttribute('aria-pressed')).toBe('true');
    sr(el, 'li-admin-nav').shadowRoot.querySelector('[data-id="events"]').click();
    await wait();
    expect(sr(el, '#side').hidden).toBe(true); // picking a panel closes the menu
  });

  it('desktop keeps the nav visible with no Menu button', async () => {
    const el = await mount();
    expect(menu(el)).toBeUndefined();
    expect(sr(el, '#side').hidden).toBe(false);
  });

  it('stylesheet breakpoint matches the JS query and drops to one column', () => {
    const css = readFileSync('components/shell.css', 'utf8');
    const src = readFileSync('components/Shell.svelte', 'utf8');
    expect(src).toContain("'(max-width: 640px)'");
    const m = /@media \(max-width: 640px\) \{([\s\S]*?)\n\}/.exec(css);
    expect(m?.[1]).toMatch(/grid-template-columns: minmax\(0, 1fr\);/);
    expect(css).not.toMatch(/(?<!max-)width:\s*\d{3,}px/); // no fixed widths over 360
  });
});

describe('panel boundary and empty states', () => {
  it('a tag this build does not define shows "not installed"', async () => {
    const el = await mount((nav) => (nav.panels = [{ id: 'x', label: 'Tickets', tag: 'li-nocturne-tickets', enabled: true }]));
    const st = sr(el, 'li-admin-panel').shadowRoot.querySelector('[role=status]');
    expect(st.textContent).toContain('Tickets is not installed');
  });

  it('a panel-error event swaps in an error card; Retry remounts', async () => {
    definePanel('li-nocturne-events');
    const el = await mount((nav) => (nav.panels = nav.panels.filter((p) => p.id === 'events')));
    const host = sr(el, 'li-admin-panel').shadowRoot;
    const p = host.querySelector('li-nocturne-events');
    expect(p.api).toBe(el.api);
    p.dispatchEvent(new CustomEvent('panel-error', { bubbles: true, detail: { message: 'Event list failed' } }));
    await wait();
    expect(host.querySelector('[role=alert]').textContent).toContain('Event list failed');
    host.querySelector('li-button').click();
    await wait();
    expect(host.querySelector('[role=alert]')).toBeNull();
    expect(host.querySelector('li-nocturne-events')).not.toBeNull();
  });

  it('no enabled panels shows the empty state; a failed nav fetch shows Retry', async () => {
    const el = await mount((nav) => nav.panels.forEach((p) => (p.enabled = false)));
    expect(sr(el, '.state[role=status]').textContent).toContain('Nothing to manage yet');
    expect(sr(el, 'li-admin-nav').shadowRoot.querySelector('.empty')).not.toBeNull();
    vi.stubGlobal('fetch', async () => { throw new TypeError('down'); });
    await el.refresh();
    await wait();
    expect(sr(el, '.state[role=alert]').textContent).toContain('Navigation unavailable');
  });
});

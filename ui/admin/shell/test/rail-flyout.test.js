// H14-02 icon rail + flyout, 360 px, breadcrumbs, pins/recents; reduced motion.
import { readFileSync } from 'node:fs';
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, key } from '../../../kit/test/helpers.js';
import { PREFIX } from '../src/rail.js';
import { DOC, head, ids, mount, nav, stored, wait } from './rail-fixture.js';

beforeEach(() => (localStorage.clear(), history.replaceState(null, '', '#')));
afterEach(() => (cleanup(), vi.unstubAllGlobals(), vi.restoreAllMocks(), window.happyDOM.setViewport({ width: 1024 })));

describe('rail: collapsed icon rail', () => {
  async function collapsed() {
    const el = await mount();
    nav(el).querySelector('.tool').click();
    await wait();
    return el;
  }

  it('collapse shows one labelled icon button per group, remembered', async () => {
    const el = await collapsed();
    expect(el.shadowRoot.querySelector('.shell').hasAttribute('data-rail')).toBe(true);
    const btns = [...nav(el).querySelectorAll('.railbtn')];
    expect(btns.map((b) => [b.getAttribute('aria-label'), b.title, b.textContent.trim()])).toEqual([['Home', 'Home', ''], ['Content', 'Content', ''], ['Settings', 'Settings', '']]);
    expect(btns[0].classList.contains('here')).toBe(true);
    expect(nav(el).querySelector('.tool').getAttribute('aria-label')).toBe('Expand menu');
    expect(stored().collapsed).toBe(true);
  });

  it('a rail button opens a flyout; Esc closes it and focus returns', async () => {
    const el = await collapsed();
    const btn = nav(el).querySelector('[data-rail="Content"]');
    btn.click();
    await wait();
    const fly = nav(el).querySelector('.fly');
    expect(fly.getAttribute('aria-label')).toBe('Content');
    expect(btn.getAttribute('aria-expanded')).toBe('true');
    expect(nav(el).activeElement).toBe(fly.querySelector('[data-nav]'));
    await key(nav(el).activeElement, 'Escape');
    expect(nav(el).querySelector('.fly')).toBeNull();
    expect(nav(el).activeElement).toBe(nav(el).querySelector('[data-rail="Content"]'));
  });

  it('ArrowRight opens the flyout, arrows stay inside it, picking closes it', async () => {
    const el = await collapsed();
    const btn = nav(el).querySelector('[data-rail="Home"]');
    btn.focus();
    await key(btn, 'ArrowRight');
    await wait();
    const a = nav(el).querySelector('.fly a[data-id="home"]');
    expect(nav(el).activeElement).toBe(a);
    await key(a, 'ArrowDown');
    expect(nav(el).activeElement).toBe(a); // the only item in the flyout wraps to itself
    a.click();
    await wait();
    expect(nav(el).querySelector('.fly')).toBeNull();
  });

  it('a pointer down outside closes the flyout', async () => {
    const el = await collapsed();
    nav(el).querySelector('[data-rail="Content"]').click();
    await wait();
    document.body.dispatchEvent(new Event('pointerdown', { bubbles: true, composed: true }));
    await wait();
    expect(nav(el).querySelector('.fly')).toBeNull();
  });

  it('at 360 px the nav is never collapsed and has no collapse/density controls', async () => {
    localStorage.setItem(`${PREFIX}:u1`, JSON.stringify({ collapsed: true, density: 'compact' }));
    window.happyDOM.setViewport({ width: 360, height: 740 });
    const el = await mount();
    const n = el.shadowRoot.querySelector('li-admin-nav');
    expect(n.hasAttribute('collapsed')).toBe(false);
    expect(n.getAttribute('density')).toBe('comfortable'); // touch-sized rows
    expect(nav(el).querySelector('.tool, li-segmented')).toBeNull();
    expect(el.shadowRoot.querySelector('.shell').hasAttribute('data-rail')).toBe(false);
  });
});

describe('breadcrumbs, pins, recents', () => {
  it('breadcrumbs show group / sub / page with aria-current on the page', async () => {
    const el = await mount();
    nav(el).querySelector('[data-id="m3"]').click();
    await wait();
    const items = [...el.shadowRoot.querySelectorAll('nav.crumbs li')];
    expect(items.map((li) => li.textContent)).toEqual(['Content', 'Media', 'Media 3']);
    expect(items[2].getAttribute('aria-current')).toBe('page');
    expect(el.shadowRoot.querySelector('nav.crumbs').getAttribute('aria-label')).toBe('Breadcrumb');
  });

  it('pin from the palette adds a Pinned section; navigation records recents', async () => {
    const el = await mount();
    nav(el).querySelector('[data-id="events"]').click();
    await wait();
    const pal = el.shadowRoot.querySelector('li-command-palette');
    pal.dispatchEvent(new CustomEvent('command', { detail: { value: 'pin:events' } }));
    await wait();
    expect(nav(el).querySelector('#pinned').textContent).toBe('Pinned');
    expect(nav(el).querySelector('[aria-labelledby="pinned"] a').dataset.id).toBe('events');
    expect(stored()).toMatchObject({ pins: ['events'], recents: ['events'] });
    const first = pal.querySelector('li-command');
    expect([first.getAttribute('value'), first.getAttribute('hint')]).toEqual(['go:events', 'Pinned']);
  });

  it('nav CSS respects reduced motion and has no fixed width over 360 px', () => {
    const css = readFileSync('components/nav.css', 'utf8');
    expect(css).toMatch(/@media \(prefers-reduced-motion: reduce\)[\s\S]*transition: none/);
    expect(css).not.toMatch(/(?<!max-)width:\s*\d{3,}px/);
    expect(css).toMatch(/--row: 2\.25rem/); // 36 px compact rows
    const shell = readFileSync('components/shell.css', 'utf8');
    expect(shell).toMatch(/\.shell\[data-rail\] \{ grid-template-columns: 4rem minmax\(0, 1fr\); \}/);
    expect(shell).toMatch(/prefers-reduced-motion: reduce\) \{ \.side \{ transition: none; \}/);
  });
});

// H14-02 rail in the shell: registry groups, no client perm filter (W3-05b), "More" with a filter, collapsible
// groups, remembered state (storage optional), density.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, key } from '../../../kit/test/helpers.js';
import { PREFIX } from '../src/rail.js';
import { DOC, head, ids, mount, nav, stored, wait } from './rail-fixture.js';

beforeEach(() => (localStorage.clear(), history.replaceState(null, '', '#')));
afterEach(() => (cleanup(), vi.unstubAllGlobals(), vi.restoreAllMocks(), window.happyDOM.setViewport({ width: 1024 })));

describe('rail: groups, server-filtered', () => {
  it('builds groups in group order and lists every entry the server sent', async () => {
    const el = await mount();
    const heads = [...nav(el).querySelectorAll('.sec[data-level="1"] > .head .label')].map((h) => h.textContent);
    expect(heads).toEqual(['Home', 'Content', 'Settings']);
    expect(ids(el)).toContain('events');
    expect(ids(el)).toContain('guests'); // W3-05b: the server filtered (scoped grants are not in perms)
    expect(head(el, 'Content/Media').getAttribute('aria-expanded')).toBe('true');
    expect(head(el, 'Home').getAttribute('aria-controls')).toBe(nav(el).querySelector('#g-home').id);
  });

  it('the shell never re-filters: a document without perms still lists its entries', async () => {
    const el = await mount({ ...DOC, perms: undefined });
    expect(ids(el)).toContain('events');
  });

  it('siblings past 8 go under "More", which collapses and filters', async () => {
    const el = await mount();
    const more = head(el, 'Content/Media/~more');
    expect(more.textContent.trim()).toBe('More');
    const media = () => ids(el).filter((i) => /^m\d$/.test(i));
    expect(media()).toEqual(['m0', 'm1', 'm2', 'm3', 'm4', 'm5', 'm6', 'm7', 'm8', 'm9']);
    const f = nav(el).querySelector('.filter');
    f.value = '9';
    f.dispatchEvent(new Event('input', { bubbles: true }));
    await wait();
    expect(media()).toEqual(['m0', 'm1', 'm2', 'm3', 'm4', 'm5', 'm6', 'm7', 'm9']);
    more.click();
    await wait();
    expect(media().length).toBe(8);
  });
});

describe('rail: collapsible, remembered', () => {
  it('clicking a group head collapses it, stores it, and a reload remembers', async () => {
    let el = await mount();
    head(el, 'Content').click();
    await wait();
    expect(head(el, 'Content').getAttribute('aria-expanded')).toBe('false');
    expect(ids(el)).not.toContain('events');
    expect(stored().closed).toEqual(['Content']);
    cleanup();
    el = await mount();
    expect(head(el, 'Content').getAttribute('aria-expanded')).toBe('false');
  });

  it('Right opens and Left closes a focused group head', async () => {
    const el = await mount();
    const h = head(el, 'Home');
    h.focus();
    await key(h, 'ArrowLeft');
    expect(head(el, 'Home').getAttribute('aria-expanded')).toBe('false');
    await key(head(el, 'Home'), 'ArrowLeft');
    expect(head(el, 'Home').getAttribute('aria-expanded')).toBe('false');
    await key(head(el, 'Home'), 'ArrowRight');
    expect(head(el, 'Home').getAttribute('aria-expanded')).toBe('true');
  });

  it('renders correctly when storage throws on every call', async () => {
    vi.spyOn(Storage.prototype, 'getItem').mockImplementation(() => { throw new Error('blocked'); });
    vi.spyOn(Storage.prototype, 'setItem').mockImplementation(() => { throw new Error('blocked'); });
    const el = await mount();
    expect(ids(el)).toContain('home');
    head(el, 'Home').click();
    await wait();
    expect(head(el, 'Home').getAttribute('aria-expanded')).toBe('false'); // still works, just not remembered
  });

  it('density segmented control switches row height and is remembered', async () => {
    const el = await mount();
    const seg = nav(el).querySelector('li-segmented');
    expect(el.shadowRoot.querySelector('li-admin-nav').getAttribute('density')).toBe('compact');
    [...seg.shadowRoot.querySelectorAll('[role=radio]')].find((b) => b.textContent.trim() === 'Comfortable').click();
    await wait();
    expect(el.shadowRoot.querySelector('li-admin-nav').getAttribute('density')).toBe('comfortable');
    expect(stored().density).toBe('comfortable');
  });
});

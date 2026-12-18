// The panel against the mock W6-07c server: exact fetch calls (one GET on open, one PUT per
// save), window text + wraps mark, server active chip, remove, 403 = No access, cap 12.
import { afterEach, describe, expect, it } from 'vitest';
import { act, mount, q, qa, text } from './helpers.js';
import { B, SPRING, WINTER } from './mock.js';

const GET = `GET ${B}`;
const PUT = `PUT ${B}`;
afterEach(() => document.body.replaceChildren());

describe('list', () => {
  it('one GET on open; window text, wraps mark, active chip from the server', async () => {
    const { el, s } = await mount({}, true);
    expect(s.lines()).toEqual([GET]);
    expect(qa(el, '[data-season]').map((li) => li.dataset.season)).toEqual(['winter-lights', 'spring']);
    expect(text(el, '[data-season="winter-lights"] [data-window]')).toBe('Dec 20 - Jan 5');
    expect(text(el, '[data-season="spring"] [data-window]')).toBe('Mar 1 - Mar 31');
    expect(q(el, '[data-season="winter-lights"] [data-wraps]')).not.toBeNull();
    expect(q(el, '[data-season="spring"] [data-wraps]')).toBeNull();
    expect(qa(el, '[data-active]').map((c) => c.closest('[data-season]').dataset.season)).toEqual(['winter-lights']);
    expect(text(el, '[data-season="winter-lights"] [data-banner]')).toBe('Nocturne winter hours');
  });

  it('no active chip when the server says null (no client clock)', async () => {
    const { el } = await mount({ active: 'none' });
    expect(q(el, '[data-active]')).toBeNull();
  });

  it('preview swatches are token classes keyed by data attributes, coloured by an adopted sheet', async () => {
    const { el } = await mount();
    const sw = q(el, '[data-season="winter-lights"] [data-variant="dark"] [data-token="accent"]');
    expect(sw.className).toBe('sw t-accent');
    expect(sw.hasAttribute('style')).toBe(false);
    const css = el.shadowRoot.adoptedStyleSheets.map((x) => [...x.cssRules].map((r) => r.cssText).join('\n')).join('\n');
    expect(css).toMatch(/\[data-preview="winter-lights"\]\[data-variant="dark"\]\s*\{\s*--pv-accent: #d04060;/);
  });
});

describe('remove', () => {
  it('drops the season and PUTs the rest once', async () => {
    const { el, s } = await mount();
    await act(el, 'remove', '[data-season="winter-lights"]');
    expect(s.lines()).toEqual([PUT]);
    expect(s.calls[0].body).toEqual({ seasons: [SPRING] });
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(qa(el, '[data-season]').map((li) => li.dataset.season)).toEqual(['spring']);
    expect(text(el, '[data-result]')).toBe('Removed "Winter Lights".');
    expect(el.shadowRoot.activeElement).toBe(q(el, '[data-result]'));
  });

  it('403 on save = No access', async () => {
    const { el, s } = await mount({ refuse: 'denied' });
    await act(el, 'remove', '[data-season="spring"]');
    expect(s.lines()).toEqual([PUT]);
    expect(text(el, '[data-state="denied"]')).toMatch(/^No access\./);
    expect(q(el, '[data-list]')).toBeNull();
  });
});

describe('access and cap', () => {
  it('403 on open = No access, no list, no Add', async () => {
    const { el, s } = await mount({ denied: true }, true);
    expect(s.lines()).toEqual([GET]);
    expect(text(el, '[data-state="denied"]')).toMatch(/^No access\./);
    expect(q(el, 'li-button[data-act="add"]')).toBeNull();
  });

  it('11 seasons: Add enabled; 12: Add disabled with the cap note', async () => {
    let { el } = await mount({ n: 11 });
    expect(q(el, 'li-button[data-act="add"]').disabled).toBe(false);
    expect(q(el, '[data-full]')).toBeNull();
    document.body.replaceChildren();
    ({ el } = await mount({ n: 12 }));
    expect(q(el, 'li-button[data-act="add"]').disabled).toBe(true);
    expect(text(el, '[data-full]')).toMatch(/At most 12 seasons/);
  });

  it('a server cap refusal shows next to Add', async () => {
    const { el, s } = await mount({ refuse: 'cap' });
    await act(el, 'remove', '[data-season="spring"]');
    expect(s.lines()).toEqual([PUT]);
    expect(text(el, '[data-err="cap"]')).toBe('at most 12 seasons, got 13');
    expect(WINTER.id).toBe('winter-lights');
  });
});

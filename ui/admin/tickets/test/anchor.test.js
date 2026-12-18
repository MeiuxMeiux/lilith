// DS-49: the pinned spot in the staff detail: checked on the wire, a same-origin skin-preview
// frame of the pinned page (sandboxed, no scripts), the marker placed by selector, then percent.
import { afterEach, describe, expect, it } from 'vitest';
import { mount, pick, q, text } from './helpers.js';
import { anchor, frameSrc } from '../src/api.js';
import { spot } from '../../../site-islands/pin.js';

afterEach(() => document.body.replaceChildren());

describe('anchor', () => {
  it('wire checks: percents 0..100, viewport WxH, skin a pack id', () => {
    expect(anchor(null)).toBeNull();
    expect(anchor({ x_pct: 101, y_pct: 2 })).toBeNull();
    expect(anchor({ x_pct: '5', y_pct: 2 })).toBeNull();
    expect(anchor({ x_pct: 5, y_pct: 2, viewport: '<b>', skin: 'Bad Skin', selector: 7 })).toEqual({ x_pct: 5, y_pct: 2, selector: '', viewport: '', skin: '' });
  });
  it('frame source: the page path on this origin as a skin preview, never admin or off-site', () => {
    expect(frameSrc('https://nocturne.test/radio?x=1#a', 'obsidian')).toBe('/radio?skin=obsidian');
    expect(frameSrc('/mixes', 'obsidian')).toBe('/mixes?skin=obsidian');
    expect(frameSrc('/admin/keys', 'obsidian')).toBe('');
    expect(frameSrc('/radio', '')).toBe('');
    expect(frameSrc('', 'obsidian')).toBe('');
  });
  it('detail shows the spot and a sandboxed live frame; no anchor = no section', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    expect(text(el, '[data-anchor-where]')).toMatch(/^Pinned at 12.5% across, 40% down, on a 390x844 screen, skin obsidian\./);
    expect(text(el, '[data-anchor-sel]')).toBe('main > h2');
    const f = q(el, '[data-pin-frame]');
    expect(f.getAttribute('src')).toBe('/radio?skin=obsidian');
    expect(f.getAttribute('sandbox')).toBe('allow-same-origin');
    await pick(el, s, 8);
    expect(q(el, '[data-anchor]')).toBeNull();
  });
  it('re-place: selector first, percent when the selector is gone', () => {
    document.body.innerHTML = '<main><h2>Mixes</h2></main>';
    const a = { x_pct: 50, y_pct: 50, selector: 'main > h2' };
    expect(spot(a).by).toBe('selector');
    expect(spot({ ...a, selector: 'main > h3' }).by).toBe('percent');
  });
});

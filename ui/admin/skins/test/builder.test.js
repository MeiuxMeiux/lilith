import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { memoryStore } from '../src/store.js';
import { importPack } from '../src/pack.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';

afterEach(cleanup);
async function mount() {
  const el = document.createElement('li-skin-builder');
  document.body.append(el);
  await settle();
  return el;
}
const sr = (el, sel) => el.shadowRoot.querySelector(sel);
const palette = (el) => sr(el, 'li-skin-palette');
const pick = (el, role) => palette(el).shadowRoot.querySelector(`[data-role="${role}"] li-color-picker`);
const change = async (node, detail) => {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail }));
  await settle();
};
const button = (root, label) => [...root.querySelectorAll('li-button')].find((b) => b.textContent.trim() === label);
const click = async (b) => (b.click(), await settle());

describe('li-skin-builder', () => {
  it('renders kit elements only: no <style>, no style=, no native select/checkbox/radio', async () => {
    const el = await mount();
    const roots = [el.shadowRoot, ...['li-skin-palette', 'li-skin-type', 'li-skin-shape', 'li-skin-preview'].map((t) => sr(el, t).shadowRoot)];
    for (const r of roots) {
      expect(r.querySelector('style, [style], select, input[type=checkbox], input[type=radio], input[type=color]')).toBeNull();
    }
    expect(sr(el, 'li-skin-preview').shadowRoot.querySelector('li-button, li-input, li-switch')).not.toBeNull();
  });

  it('seed edit regenerates roles; undo/redo across seed, role and font edits', async () => {
    const el = await mount();
    const seed0 = el.state.seed;
    await change(palette(el).shadowRoot.querySelector('li-color-picker'), { value: '#3d8bff' });
    expect(el.state.seed).toBe('#3d8bff');
    await change(pick(el, 'muted'), { value: '#222222' });
    expect(el.state.locked.dark.muted).toBe('#222222');
    await change(sr(el, 'li-skin-type').shadowRoot.querySelector('li-select'), { value: 'Playfair Display' });
    expect(el.state.fonts.display).toBe('Playfair Display');
    const undo = button(el.shadowRoot, 'Undo');
    await click(undo);
    expect(el.state.fonts.display).not.toBe('Playfair Display');
    await click(undo);
    expect(el.state.locked.dark.muted).toBeUndefined();
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', ctrlKey: true, bubbles: true, composed: true }));
    await settle();
    expect(el.state.seed).toBe(seed0);
    expect(undo.disabled).toBe(true);
    el.dispatchEvent(new KeyboardEvent('keydown', { key: 'z', ctrlKey: true, shiftKey: true, bubbles: true, composed: true }));
    await click(button(el.shadowRoot, 'Redo'));
    expect(el.state.locked.dark.muted).toBe('#222222');
  });

  it('shows inline contrast warnings for a failing role and clears them on reset', async () => {
    const el = await mount();
    const warns = () => [...palette(el).shadowRoot.querySelectorAll('[data-role="muted"] [data-warn]')].map((w) => w.textContent);
    expect(warns()).toEqual([]);
    await change(pick(el, 'muted'), { value: '#222222' });
    expect(warns().join(' ')).toMatch(/muted on bg: [\d.]+:1, below AA 4\.5/);
    await click(button(palette(el).shadowRoot, 'Reset muted'));
    expect(warns()).toEqual([]);
  });

  it('preview gets the skin tokens through an adopted sheet, per variant', async () => {
    const el = await mount();
    const pv = sr(el, 'li-skin-preview');
    const rules = () => pv.shadowRoot.adoptedStyleSheets.map((s) => [...s.cssRules].map((r) => r.cssText).join('')).join('');
    expect(pv.shadowRoot.querySelector('section').dataset.theme).toBe('dark');
    expect(rules()).toContain(el.state.seed);
    await change(sr(el, 'li-radio-group'), { value: 'light' });
    expect(pv.shadowRoot.querySelector('section').dataset.theme).toBe('light');
    expect(palette(el).shadowRoot.textContent).toContain('light variant');
  });

  it('export emits a pack that imports to the same state; save and publish use the injected store', async () => {
    const el = await mount();
    el.store = memoryStore();
    el.edit({ op: 'seed', value: '#c9a227' });
    let out = null;
    el.addEventListener('export', (e) => (out = e.detail));
    await click(button(el.shadowRoot, 'Export pack'));
    expect(importPack(out.bytes)).toEqual(el.state);
    await click(button(el.shadowRoot, 'Save draft'));
    await settle();
    await click(button(el.shadowRoot, 'Publish'));
    await settle();
    expect(await el.store.list()).toEqual([{ id: 'nocturne-draft', revs: 1, published: 1 }]);
    expect(sr(el, '[role=status]').textContent).toContain('Published nocturne-draft rev 1');
  });

  it('import through the file drop is one undoable edit; a bad pack reports, state unchanged', async () => {
    const el = await mount();
    const other = await mount();
    other.edit({ op: 'id', value: 'imported-skin' });
    let bytes = null;
    other.addEventListener('export', (e) => (bytes = e.detail.bytes));
    await click(button(other.shadowRoot, 'Export pack'));
    const drop = sr(el, 'li-file-drop');
    const file = (b, n) => new File([b], n);
    drop.dispatchEvent(new CustomEvent('files', { detail: { files: [file(bytes, 'x.tar')], rejected: [] } }));
    await new Promise((r) => setTimeout(r, 20));
    expect(el.state.manifest.id).toBe('imported-skin');
    drop.dispatchEvent(new CustomEvent('files', { detail: { files: [file('junk', 'x.tar')], rejected: [] } }));
    await new Promise((r) => setTimeout(r, 20));
    expect(sr(el, '[role=status]').textContent).toMatch(/Import failed/);
    await click(button(el.shadowRoot, 'Undo'));
    expect(el.state.manifest.id).toBe('nocturne-draft');
  });
  it('shape sliders get numeric bounds: mounting never throws (UI-02-F7 toFixed)', async () => {
    const el = await mount();
    const sliders = [...sr(el, 'li-skin-shape').shadowRoot.querySelectorAll('li-slider')];
    expect(sliders.length).toBeGreaterThan(0);
    for (const s of sliders) {
      for (const k of ['min', 'max', 'step']) expect(typeof s[k], k).toBe('number');
      expect(s.shadowRoot.querySelector('[role=slider]').getAttribute('aria-valuenow')).toMatch(/^\d+(\.\d+)?$/);
    }
    expect(sliders[0].shadowRoot.querySelector('[role=slider]').getAttribute('aria-valuenow')).toBe('0.75');
  });
});

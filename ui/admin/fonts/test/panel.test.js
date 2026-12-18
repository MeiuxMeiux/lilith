import { afterEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { initial } from '../../skins/src/model.js';
import { exportPack } from '../../skins/src/pack.js';
import { memoryStore } from '../../skins/src/store.js';
import { fontsOf } from '../src/draft.js';
import { cleanup, key, settle } from '../../../kit/test/helpers.js';

afterEach(() => (cleanup(), vi.restoreAllMocks()));
const wait = async () => {
  for (let i = 0; i < 4; i++) await settle();
};
const sr = (el, sel) => el.shadowRoot.querySelector(sel);
async function mount(api = null) {
  const store = memoryStore();
  await store.saveDraft('nocturne', exportPack(initial()));
  const el = document.createElement('li-admin-fonts');
  Object.assign(el, { store, api, skinId: 'nocturne' });
  document.body.append(el);
  await wait();
  return { el, store, picker: sr(el, 'li-font-picker'), up: sr(el, 'li-font-upload') };
}
const sheet = (p) => p.shadowRoot.adoptedStyleSheets.map((s) => [...s.cssRules].map((r) => r.cssText).join('')).join('');
const change = async (node, detail) => (node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail })), await wait());
const files = async (up, list) => (sr(up, 'li-file-drop').dispatchEvent(new CustomEvent('files', { detail: { files: list, rejected: [] } })), await wait());
const button = (root) => root.querySelector('li-button');

describe('li-admin-fonts', () => {
  it('picking a face saves a draft revision and the preview never fetches', async () => {
    const spy = vi.spyOn(globalThis, 'fetch');
    const { picker, store } = await mount();
    const sel = picker.shadowRoot.querySelector('li-select[data-role="display"]');
    expect(sel.getAttribute('label') ?? sel.label).toBe('Display font');
    await change(sel, { value: 'Playfair Display' });
    await vi.waitFor(async () => expect(fontsOf(await store.load('nocturne')).display).toBe('Playfair Display'));
    expect((await store.list())[0].revs).toBe(2);
    expect(sheet(picker)).toMatch(/pv-display[^}]*Playfair Display/);
    expect(sheet(picker)).not.toMatch(/url\(|https?:/);
    expect(picker.shadowRoot.querySelector('[role=status]').textContent).toMatch(/revision 2/);
    expect(spy).not.toHaveBeenCalled();
  });

  it('keyboard: the role select is a labelled combobox that opens and picks by keys', async () => {
    const { picker, store } = await mount();
    expect(picker.shadowRoot.querySelector('[role=group]').getAttribute('aria-labelledby')).toBe('h');
    const sel = picker.shadowRoot.querySelector('li-select[data-role="body"]');
    const box = sr(sel, '[role=combobox]');
    expect(box.getAttribute('aria-labelledby')).toBeTruthy();
    box.focus();
    await key(box, 'ArrowDown');
    expect(box.getAttribute('aria-expanded')).toBe('true');
    await key(box, 'End');
    await key(box, 'Enter');
    await wait();
    expect((await store.list())[0].revs).toBe(2);
  });

  it('upload rejects a renamed non-font and requires the licence note', async () => {
    const calls = [];
    const api = { request: async (url, init) => (calls.push({ url, init }), new Response('{"id":"f1"}', { status: 202 })) };
    const { up } = await mount(api);
    const png = new File([new Uint8Array([0x89, 0x50, 0x4e, 0x47, 0, 0, 0, 0])], 'face.woff2');
    await files(up, [png]);
    await vi.waitFor(() => expect(sr(up, '[data-error=file]')?.textContent).toMatch(/not a woff2/));
    await files(up, [new File([new Uint8Array([0x77, 0x4f, 0x46, 0x32, 0, 0])], 'face.woff2')]);
    await vi.waitFor(() => expect(sr(up, '[data-error=file]')).toBeNull());
    const [fam, note] = up.shadowRoot.querySelectorAll('li-input');
    await change(fam, { value: 'Nocturne Sans' });
    await change(up.shadowRoot.querySelector('li-select'), { value: 'OFL-1.1' });
    button(up.shadowRoot).click();
    await wait();
    expect(calls).toEqual([]);
    expect(note.getAttribute('error') ?? note.error).toMatch(/required/);
    await change(note, { value: 'OFL 1.1 text bundled' });
    button(up.shadowRoot).click();
    await wait();
    await vi.waitFor(() => expect(calls.length).toBe(1));
    expect(sr(up, '[role=status]').textContent).toMatch(/converts it to woff2/);
  });

  it('renders li-* only: no <style>, no style=, no native select/checkbox/radio', async () => {
    const { el, picker, up } = await mount();
    for (const r of [el.shadowRoot, picker.shadowRoot, up.shadowRoot])
      expect(r.querySelector('style, [style], select, input[type=checkbox], input[type=radio]')).toBeNull();
  });
});

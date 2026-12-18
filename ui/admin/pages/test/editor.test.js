// The block editor: save sends {base_rev, blocks} (exact body, marks and links kept), 409
// shows "changed elsewhere" + Reload (no auto-merge), 422 marks block {index}, image alt is
// required before any request, add via the kind picker, keyboard + button reorder, remove.
import { afterEach, describe, expect, it } from 'vitest';
import { act, change, key, kinds, mount, pick, q, qa, text, type } from './helpers.js';
import { B, BLOCKS } from './mock.js';

afterEach(() => document.body.replaceChildren());
const PUT = `PUT ${B}/2/blocks`;
const HIST = `GET ${B}/2/history`;
const blk = (el, i, sel = '') => q(el, `[data-block="${i}"] ${sel}`.trim());

describe('save', () => {
  it('an untouched page saves the same blocks with base_rev; history + preview refresh', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    expect(kinds(el)).toEqual(['heading', 'rich_text', 'image', 'quote']);
    expect(text(el, '[data-block="3"] [data-kept]')).toMatch(/Kept as is/);
    const before = q(el, 'iframe[data-preview]');
    await act(el, 'save');
    expect(s.lines()).toEqual([PUT, HIST]);
    expect(s.calls[0].body).toEqual({ base_rev: 3, blocks: BLOCKS });
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(text(el, '[data-saved]')).toBe('Saved revision 4.');
    expect(q(el, '[data-rev="4"] [data-current]')).not.toBeNull();
    expect(q(el, 'iframe[data-preview]')).not.toBe(before);
    await act(el, 'save');
    expect(s.calls[2].body.base_rev).toBe(4);
  });

  it('edits per kind: heading text + level, span marks + link, list items', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await type(blk(el, 0, 'li-input[data-field="text"]'), 'Our story');
    await change(blk(el, 0, 'li-select[data-field="level"]'), { value: '2' });
    await change(blk(el, 1, '[data-span="0"] li-check[data-mark="italic"]'), { checked: true });
    await type(blk(el, 1, '[data-span="1"] li-input[data-field="span-href"]'), '');
    await change(q(el, 'li-select[data-field="kind"]'), { value: 'list' });
    await act(el, 'add');
    await type(blk(el, 4, 'li-input[data-field="item"]'), 'Late shows');
    await act(el, 'item-add', '[data-block="4"]');
    await type(qa(el, '[data-block="4"] li-input[data-field="item"]')[1], 'Quiet rooms');
    await change(blk(el, 4, 'li-switch[data-field="ordered"]'), { checked: true });
    await act(el, 'save');
    const b = s.calls[0].body.blocks;
    expect(b[0]).toEqual({ kind: 'heading', level: 2, text: 'Our story' });
    expect(b[1].spans).toEqual([{ text: 'Night ', marks: ['italic'] }, { text: 'radio', marks: ['bold'] }]);
    expect(b[4]).toEqual({ kind: 'list', ordered: true, items: ['Late shows', 'Quiet rooms'] });
  });

  it('409: changed elsewhere with Reload; edits stay until Reload, which refetches', async () => {
    const { el, s } = await mount({ refuse: '409' });
    await pick(el, s);
    await type(blk(el, 0, 'li-input[data-field="text"]'), 'Mine');
    await act(el, 'save');
    expect(s.lines()).toEqual([PUT]);
    expect(text(el, '[data-err="stale"] p')).toMatch(/changed elsewhere/);
    expect(blk(el, 0, 'li-input[data-field="text"]').value).toBe('Mine');
    await act(el, 'reload', '[data-err="stale"]');
    expect(s.lines()).toEqual([PUT, `GET ${B}/2`, HIST]);
    expect(q(el, '[data-err="stale"]')).toBeNull();
    expect(blk(el, 0, 'li-input[data-field="text"]').value).toBe('About Nocturne');
  });

  it('422 {index}: that block is marked with the server reason, others are not', async () => {
    const { el, s } = await mount({ refuse: '422' });
    await pick(el, s);
    await act(el, 'save');
    expect(s.lines()).toEqual([PUT]);
    expect(qa(el, '[data-block][data-bad]').map((b) => b.dataset.block)).toEqual(['1']);
    expect(text(el, '[data-block="1"] [data-err="block"]')).toMatch(/cannot render this block/);
  });

  it('413 too_large: plain words, nothing marked, edits kept', async () => {
    const { el, s } = await mount({ refuse: '413' });
    await pick(el, s);
    await act(el, 'save');
    expect(text(el, '[data-err="general"]')).toMatch(/over 256 KB/);
    expect(q(el, '[data-block][data-bad]')).toBeNull();
    expect(kinds(el).length).toBe(4);
  });

  it('image alt is required: no request, the image block is marked', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await type(blk(el, 2, 'li-input[data-field="alt"]'), '  ');
    await act(el, 'save');
    expect(s.lines()).toEqual([]);
    expect(blk(el, 2).hasAttribute('data-bad')).toBe(true);
    expect(blk(el, 2, 'li-input[data-field="alt"]').error).toBe('Alt text is required.');
    expect(text(el, '[data-err="check"]')).toMatch(/Fix the marked blocks/);
    await type(blk(el, 2, 'li-input[data-field="alt"]'), 'A full moon');
    await act(el, 'save');
    expect(s.lines()).toEqual([PUT, HIST]);
  });
});

describe('order', () => {
  it('Alt+ArrowDown / Alt+ArrowUp move the block and focus follows; plain arrows do nothing', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await key(blk(el, 0, '[data-handle]'), 'ArrowDown');
    expect(kinds(el)).toEqual(['heading', 'rich_text', 'image', 'quote']);
    await key(blk(el, 0, '[data-handle]'), 'ArrowDown', { altKey: true });
    expect(kinds(el)).toEqual(['rich_text', 'heading', 'image', 'quote']);
    expect(el.shadowRoot.activeElement).toBe(blk(el, 1, '[data-handle]'));
    await key(blk(el, 2, 'li-input[data-field="alt"]'), 'ArrowUp', { altKey: true });
    expect(kinds(el)).toEqual(['rich_text', 'image', 'heading', 'quote']);
    await key(blk(el, 0, '[data-handle]'), 'ArrowUp', { altKey: true });
    expect(kinds(el)).toEqual(['rich_text', 'image', 'heading', 'quote']);
    await act(el, 'save');
    expect(s.calls[0].body.blocks.map((b) => b.kind)).toEqual(['rich_text', 'image', 'heading', 'quote']);
  });

  it('buttons: Move up/down disabled at the edges, Remove drops the block', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    expect(blk(el, 0, 'li-button[data-act="up"]').disabled).toBe(true);
    expect(blk(el, 3, 'li-button[data-act="down"]').disabled).toBe(true);
    await act(el, 'down', '[data-block="2"]');
    expect(kinds(el)).toEqual(['heading', 'rich_text', 'quote', 'image']);
    await act(el, 'remove', '[data-block="0"]');
    expect(kinds(el)).toEqual(['rich_text', 'quote', 'image']);
    expect(s.lines()).toEqual([]);
  });

  it('the kind picker offers every editable kind; a new block is focused', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    expect(qa(el, 'li-select[data-field="kind"] li-option').map((o) => o.getAttribute('value'))).toEqual(['heading', 'rich_text', 'image', 'list', 'cta', 'hero', 'links', 'text_fx', 'booking_form', 'quote_card', 'marquee']);
    await change(q(el, 'li-select[data-field="kind"]'), { value: 'cta' });
    await act(el, 'add');
    expect(kinds(el).at(-1)).toBe('cta');
    expect(el.shadowRoot.activeElement).toBe(blk(el, 4, '[data-handle]'));
  });
});

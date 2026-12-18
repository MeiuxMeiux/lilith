// Order fields (array of enum with x-lilith-order): a sortable list saved as the full key
// order. Drag, Move earlier/later and Alt+Arrow on a row's handle all reorder.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { mockApi } from './mock.js';
import { fields } from '../src/schema.js';
import { ordered } from '../src/order.js';
import { plugins } from '../src/api.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';

afterEach(() => cleanup());
const wait = async () => {
  for (let i = 0; i < 6; i++) await settle();
};
const links = {
  type: 'object',
  properties: {
    links: {
      type: 'object',
      title: 'Links',
      properties: {
        a: { type: 'string', title: 'Alpha' },
        tags: { type: 'array', title: 'Tags', items: { type: 'string', enum: ['p', 'q'] }, default: ['p'] },
        order: { type: 'array', title: 'Order', 'x-lilith-order': true, items: { type: 'string', enum: ['a', 'b', 'c'] } },
      },
    },
  },
};

describe('order model', () => {
  it('maps to the order kind and lists saved keys first, the rest in schema order', () => {
    const f = fields(links)[0].children[2];
    expect(f).toMatchObject({ kind: 'order', options: ['a', 'b', 'c'] });
    expect(ordered(f, ['c', 'ghost', 'a'])).toEqual(['c', 'a', 'b']);
    expect(ordered(f, undefined)).toEqual(['a', 'b', 'c']);
  });
});

describe('plugin list', () => {
  it('takes the bare array lilithd sends as well as {plugins}', async () => {
    const api = (v) => ({ request: async () => new Response(JSON.stringify(v)) });
    expect(await plugins(api([{ id: 'content', label: 'Content' }]))).toEqual([{ id: 'content', label: 'Content' }]);
    expect(await plugins(api({ plugins: [{ id: 'a' }] }))).toEqual([{ id: 'a', label: 'a' }]);
  });
});

describe('order field in the panel', () => {
  async function mount() {
    const api = mockApi();
    api.db.links = { schema: links, values: { links: { a: 'kept', order: ['b'] }, extra: [1] } };
    const el = document.createElement('li-admin-plugin-settings');
    el.api = api;
    el.setAttribute('plugin', 'links');
    document.body.append(el);
    await wait();
    const top = el.shadowRoot.querySelector('li-plugin-setting');
    const ord = [...top.shadowRoot.querySelectorAll('li-plugin-setting')].find((x) => x.field?.kind === 'order');
    const rows = () => [...ord.shadowRoot.querySelectorAll('[data-order-key]')].map((r) => r.dataset.orderKey);
    return { el, api, ord, rows };
  }
  const save = async (el) => (el.shadowRoot.querySelector('li-button[data-act="save"]').click(), await wait());

  // An array default (tags) used to throw in structuredClone on the state proxy, leaving
  // the form empty, so a save wiped every stored value but the one edited.
  it('buttons and Alt+Arrow reorder, and save sends the full order', async () => {
    const { el, api, ord, rows } = await mount();
    expect(rows()).toEqual(['b', 'a', 'c']);
    ord.shadowRoot.querySelector('[data-order-key="b"] li-button[data-act="order-down"]').click();
    await wait();
    expect(rows()).toEqual(['a', 'b', 'c']);
    const h = ord.shadowRoot.querySelector('[data-order-key="c"] [data-order-handle]');
    h.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowUp', altKey: true, bubbles: true, composed: true }));
    await wait();
    expect(rows()).toEqual(['a', 'c', 'b']);
    expect(ord.shadowRoot.activeElement?.closest('[data-order-key]')?.dataset.orderKey).toBe('c');
    await save(el);
    expect(api.db.links.values.links).toEqual({ a: 'kept', order: ['a', 'c', 'b'] });
  });
});

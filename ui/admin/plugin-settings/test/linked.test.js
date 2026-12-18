// Order fields whose options name sibling properties list only the siblings that hold a
// value (an unset link has nothing to order); a move keeps the hidden keys after the shown
// ones. Multi options that are dotted schema paths read as "Group: Title", not raw keys.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { mockApi } from './mock.js';
import { fields } from '../src/schema.js';
import { shown, moved } from '../src/order.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';

afterEach(() => cleanup());
const wait = async () => {
  for (let i = 0; i < 6; i++) await settle();
};
const schema = {
  type: 'object',
  properties: {
    links: {
      type: 'object',
      title: 'Links (https; shown in the footer)',
      properties: {
        a: { type: 'string', title: 'Alpha' },
        b: { type: 'string', title: 'Beta' },
        c: { type: 'string', title: 'Gamma' },
        order: { type: 'array', title: 'Order', 'x-lilith-order': true, items: { type: 'string', enum: ['a', 'b', 'c', 'z'] } },
      },
    },
    hidden: { type: 'array', title: 'Hidden', items: { type: 'string', enum: ['links.b', 'links', 'nope.x'] } },
  },
};

describe('linked order model', () => {
  const f = fields(schema)[0].children[3];
  it('marks options that name sibling properties and shows only the set ones', () => {
    expect(f.linked).toEqual(['a', 'b', 'c']);
    expect(shown(f, ['c', 'a'], { a: 'x', b: '', c: 'y' })).toEqual(['c', 'a', 'z']);
    expect(shown(f, undefined, { b: 'x' })).toEqual(['b', 'z']);
    expect(shown({ ...f, linked: [] }, undefined, {})).toEqual(['a', 'b', 'c', 'z']);
  });
  it('a move saves the shown order first, then the hidden keys in their old order', () => {
    expect(moved(f, ['b', 'c', 'a'], ['c', 'a', 'z'])).toEqual(['c', 'a', 'z', 'b']);
  });
});

describe('path labels', () => {
  it('labels dotted schema paths by their titles (a trailing note in brackets dropped) and leaves the rest raw', () => {
    expect(fields(schema)[1].labels).toEqual({ 'links.b': 'Links: Beta', links: 'Links', 'nope.x': 'nope.x' });
  });
});

describe('in the panel', () => {
  it('lists only set links, saves the full order, and shows path labels on checks', async () => {
    const api = mockApi();
    api.db.links = { schema, values: { links: { a: 'x', c: 'y', order: ['c', 'a', 'b'] } } };
    const el = document.createElement('li-admin-plugin-settings');
    el.api = api;
    el.setAttribute('plugin', 'links');
    document.body.append(el);
    await wait();
    const kids = [...el.shadowRoot.querySelectorAll('li-plugin-setting')];
    const ord = [...kids[0].shadowRoot.querySelectorAll('li-plugin-setting')].find((x) => x.field?.kind === 'order');
    const rows = () => [...ord.shadowRoot.querySelectorAll('[data-order-key]')].map((r) => r.dataset.orderKey);
    expect(rows()).toEqual(['c', 'a', 'z']);
    ord.shadowRoot.querySelector('[data-order-key="a"] li-button[data-act="order-up"]').click();
    await wait();
    expect(rows()).toEqual(['a', 'c', 'z']);
    el.shadowRoot.querySelector('li-button[data-act="save"]').click();
    await wait();
    expect(api.db.links.values.links.order).toEqual(['a', 'c', 'z', 'b']);
    const checks = [...kids[1].shadowRoot.querySelectorAll('li-check')].map((c) => c.label);
    expect(checks).toEqual(['Links: Beta', 'Links', 'nope.x']);
  });
});

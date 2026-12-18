import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Tree.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const items = [
  { id: 'nights', label: 'Nights', expanded: true, children: [
    { id: 'velvet', label: 'Velvet' },
    { id: 'aurora', label: 'Aurora', children: [{ id: 'guests', label: 'Guests' }] },
  ] },
  { id: 'rooms', label: 'Rooms' },
];
async function tree() {
  const t = await mount('<li-tree label="Venue"></li-tree>');
  t.items = items;
  await settle();
  return t;
}
const nodes = (t) => [...t.shadowRoot.querySelectorAll('[role=treeitem]')];
const texts = (t) => nodes(t).map((n) => n.textContent);
const focused = (t) => t.shadowRoot.activeElement?.textContent;
const press = async (t, k) => key(t.shadowRoot.activeElement, k);

describe('li-tree', () => {
  it('tree role, labelled; levels, set size, position and aria-expanded', async () => {
    const t = await tree();
    expect($(t, '[role=tree]').getAttribute('aria-label')).toBe('Venue');
    expect(texts(t)).toEqual(['Nights', 'Velvet', 'Aurora', 'Rooms']);
    const a = (k) => nodes(t).map((n) => n.getAttribute(k));
    expect(a('aria-level')).toEqual(['1', '2', '2', '1']);
    expect(a('aria-setsize')).toEqual(['2', '2', '2', '2']);
    expect(a('aria-posinset')).toEqual(['1', '1', '2', '2']);
    expect(a('aria-expanded')).toEqual(['true', null, 'false', null]);
    expect(a('aria-selected')).toEqual(['false', 'false', 'false', 'false']);
    expect(nodes(t).map((n) => n.tabIndex)).toEqual([0, -1, -1, -1]);
  });

  it('Up/Down/Home/End move a roving tabindex over visible items', async () => {
    const t = await tree();
    nodes(t)[0].focus();
    await press(t, 'ArrowDown');
    expect(focused(t)).toBe('Velvet');
    expect(nodes(t).map((n) => n.tabIndex)).toEqual([-1, 0, -1, -1]);
    await press(t, 'End');
    expect(focused(t)).toBe('Rooms');
    await press(t, 'ArrowDown');
    expect(focused(t)).toBe('Rooms');
    await press(t, 'Home');
    expect(focused(t)).toBe('Nights');
    await press(t, 'ArrowUp');
    expect(focused(t)).toBe('Nights');
  });

  it('Right opens then enters; Left closes then goes to the parent', async () => {
    const t = await tree();
    nodes(t)[2].focus();
    await press(t, 'ArrowRight');
    expect(nodes(t)[2].getAttribute('aria-expanded')).toBe('true');
    expect(texts(t)).toEqual(['Nights', 'Velvet', 'Aurora', 'Guests', 'Rooms']);
    expect(focused(t)).toBe('Aurora');
    await press(t, 'ArrowRight');
    expect(focused(t)).toBe('Guests');
    expect(nodes(t)[3].getAttribute('aria-level')).toBe('3');
    await press(t, 'ArrowRight');
    expect(focused(t)).toBe('Guests');
    await press(t, 'ArrowLeft');
    expect(focused(t)).toBe('Aurora');
    await press(t, 'ArrowLeft');
    expect(nodes(t)[2].getAttribute('aria-expanded')).toBe('false');
    expect(texts(t)).not.toContain('Guests');
    await press(t, 'ArrowLeft');
    expect(focused(t)).toBe('Nights');
    await press(t, 'ArrowLeft');
    expect(texts(t)).toEqual(['Nights', 'Rooms']);
    await press(t, 'ArrowLeft');
    expect(focused(t)).toBe('Nights');
  });

  it('Enter/Space select (aria-selected, select event); click toggles and selects', async () => {
    const t = await tree();
    const onSel = vi.fn();
    t.addEventListener('select', onSel);
    nodes(t)[1].focus();
    await press(t, 'Enter');
    expect(nodes(t)[1].getAttribute('aria-selected')).toBe('true');
    expect(t.getAttribute('selected')).toBe('velvet');
    await press(t, 'ArrowDown');
    await press(t, ' ');
    expect(t.selected).toBe('aurora');
    expect(nodes(t)[1].getAttribute('aria-selected')).toBe('false');
    nodes(t)[0].click();
    await settle();
    expect(texts(t)).toEqual(['Nights', 'Rooms']);
    expect(focused(t)).toBe('Nights');
    expect(onSel.mock.calls.map((c) => c[0].detail.id)).toEqual(['velvet', 'aurora', 'nights']);
  });
});

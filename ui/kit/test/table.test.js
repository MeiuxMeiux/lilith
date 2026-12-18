import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Table.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const columns = [
  { key: 'name', label: 'Night', sortable: true },
  { key: 'guests', label: 'Guests', sortable: true },
  { key: 'room', label: 'Room' },
];
const rows = [
  { id: 'a', name: 'Velvet', guests: 12, room: 'North' },
  { id: 'b', name: 'Aurora', guests: 3, room: 'South' },
  { id: 'c', name: 'Nocturne', guests: 40, room: 'East' },
];
async function table(attrs = '') {
  const t = await mount(`<li-table label="Nights" ${attrs}></li-table>`);
  t.columns = columns;
  t.rows = rows;
  await settle();
  return t;
}
const trs = (t) => [...t.shadowRoot.querySelectorAll('tbody tr')];
const names = (t) => trs(t).map((r) => r.firstElementChild.textContent);
const ths = (t) => [...t.shadowRoot.querySelectorAll('th')];

describe('li-table', () => {
  it('labelled table; sortable headers are buttons, plain ones are not', async () => {
    const t = await table();
    const tb = $(t, 'table');
    expect(tb.getAttribute('aria-label')).toBe('Nights');
    expect(tb.hasAttribute('role')).toBe(false);
    expect(ths(t).map((h) => h.getAttribute('scope'))).toEqual(['col', 'col', 'col']);
    expect(ths(t).map((h) => !!h.querySelector('button'))).toEqual([true, true, false]);
    expect(ths(t).some((h) => h.hasAttribute('aria-sort'))).toBe(false);
    expect(names(t)).toEqual(['Velvet', 'Aurora', 'Nocturne']);
    expect(trs(t)[0].hasAttribute('tabindex')).toBe(false);
  });

  it('header click sorts ascending then descending, sets aria-sort, emits sort', async () => {
    const t = await table();
    const onSort = vi.fn();
    t.addEventListener('sort', onSort);
    ths(t)[1].querySelector('button').click();
    await settle();
    expect(names(t)).toEqual(['Aurora', 'Velvet', 'Nocturne']);
    expect(ths(t)[1].getAttribute('aria-sort')).toBe('ascending');
    ths(t)[1].querySelector('button').click();
    await settle();
    expect(names(t)).toEqual(['Nocturne', 'Velvet', 'Aurora']);
    expect(ths(t)[1].getAttribute('aria-sort')).toBe('descending');
    ths(t)[0].querySelector('button').click();
    await settle();
    expect(names(t)).toEqual(['Aurora', 'Nocturne', 'Velvet']);
    expect(ths(t)[0].getAttribute('aria-sort')).toBe('ascending');
    expect(ths(t)[1].hasAttribute('aria-sort')).toBe(false);
    expect(onSort.mock.calls.map((c) => c[0].detail)).toEqual([
      { key: 'guests', dir: 'ascending' },
      { key: 'guests', dir: 'descending' },
      { key: 'name', dir: 'ascending' },
    ]);
    expect(t.getAttribute('sort')).toBe('name');
  });

  it('multi select: grid, roving tabindex, arrows/Home/End, Space toggles, Ctrl+A', async () => {
    const t = await table('select="multi"');
    const onSel = vi.fn();
    t.addEventListener('select', onSel);
    expect($(t, 'table').getAttribute('role')).toBe('grid');
    expect($(t, 'table').getAttribute('aria-multiselectable')).toBe('true');
    expect(trs(t).map((r) => r.tabIndex)).toEqual([0, -1, -1]);
    expect(trs(t).map((r) => r.getAttribute('aria-selected'))).toEqual(['false', 'false', 'false']);
    trs(t)[0].focus();
    await key(trs(t)[0], 'ArrowDown');
    expect(t.shadowRoot.activeElement).toBe(trs(t)[1]);
    expect(trs(t).map((r) => r.tabIndex)).toEqual([-1, 0, -1]);
    await key(trs(t)[1], ' ');
    await key(trs(t)[1], 'End');
    await key(trs(t)[2], 'Enter');
    expect(trs(t).map((r) => r.getAttribute('aria-selected'))).toEqual(['false', 'true', 'true']);
    await key(trs(t)[2], 'Home');
    expect(t.shadowRoot.activeElement).toBe(trs(t)[0]);
    await key(trs(t)[0], 'ArrowUp');
    expect(t.shadowRoot.activeElement).toBe(trs(t)[0]);
    trs(t)[0].dispatchEvent(new KeyboardEvent('keydown', { key: 'a', ctrlKey: true, bubbles: true, cancelable: true }));
    await settle();
    expect(onSel.mock.calls.at(-1)[0].detail.ids.sort()).toEqual(['a', 'b', 'c']);
    await key(trs(t)[0], ' ');
    expect(onSel.mock.calls.at(-1)[0].detail.ids.sort()).toEqual(['b', 'c']);
  });

  it('single select keeps one row; selection follows rows through a sort', async () => {
    const t = await table('select="single"');
    expect($(t, 'table').hasAttribute('aria-multiselectable')).toBe(false);
    trs(t)[0].click();
    await settle();
    trs(t)[2].click();
    await settle();
    expect(trs(t).map((r) => r.getAttribute('aria-selected'))).toEqual(['false', 'false', 'true']);
    trs(t)[2].click();
    await settle();
    expect(trs(t).every((r) => r.getAttribute('aria-selected') === 'false')).toBe(true);
    trs(t)[0].click();
    await settle();
    ths(t)[0].querySelector('button').click();
    await settle();
    expect(names(t)[2]).toBe('Velvet');
    expect(trs(t)[2].getAttribute('aria-selected')).toBe('true');
  });
});

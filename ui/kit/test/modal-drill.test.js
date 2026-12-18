// H14-04 li-modal-drill: opens a dialog, drills branches, picks a leaf, keyboard, focus
// return, hidden real form field (fixture "Nocturne").
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/controls/ModalDrill.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const TREE = JSON.stringify([
  { value: 'venues', label: 'Venues', children: [
    { value: 'hall', label: 'Hall' },
    { value: 'roof', label: 'Roof', badge: '2' },
    { value: 'cellar', label: 'Cellar', disabled: true },
  ] },
  { value: 'online', label: 'Online' },
]);
const items = (el) => [...el.shadowRoot.querySelectorAll('.drill-item')];
const labels = (el) => items(el).map((b) => b.querySelector('span').textContent);
const fields = (el) => [...el.querySelectorAll('input[data-li-field]')].map((f) => [f.type, f.name, f.value]);
const open = async (el) => {
  $(el, '.drill-open').click();
  await settle();
  await settle();
};

describe('li-modal-drill', () => {
  it('button shows the chosen path; opens a modal dialog', async () => {
    const el = await mount(`<li-modal-drill label="Where" name="where" value="roof" options='${TREE}'></li-modal-drill>`);
    const btn = $(el, '.drill-open');
    expect(btn.getAttribute('aria-haspopup')).toBe('dialog');
    expect($(el, '.drill-value').textContent).toBe('Venues / Roof');
    expect(fields(el)).toEqual([['hidden', 'where', 'roof']]);
    await open(el);
    const dlg = $(el, '[role=dialog]');
    expect([dlg.getAttribute('aria-modal'), btn.getAttribute('aria-expanded')]).toEqual(['true', 'true']);
    // reopens at the chosen leaf's level with focus on it
    expect(labels(el)).toEqual(['Hall', 'Roof', 'Cellar']);
    expect(el.shadowRoot.activeElement).toBe(items(el)[1]);
  });

  it('drills into a branch, picks a leaf, closes and returns focus', async () => {
    const el = await mount(`<li-modal-drill name="where" options='${TREE}'></li-modal-drill>`);
    const onChange = vi.fn();
    el.addEventListener('change', onChange);
    expect($(el, '.drill-value').textContent).toBe('Choose');
    expect(fields(el)).toEqual([]);
    await open(el);
    expect(labels(el)).toEqual(['Venues', 'Online']);
    expect(items(el)[0].getAttribute('aria-haspopup')).toBe('true');
    items(el)[0].click();
    await settle();
    expect(labels(el)).toEqual(['Hall', 'Roof', 'Cellar']);
    expect(items(el)[2].disabled).toBe(true);
    items(el)[0].click();
    await settle();
    expect($(el, '[role=dialog]')).toBe(null);
    expect(el.value).toBe('hall');
    expect(onChange.mock.calls[0][0].detail).toEqual({ value: 'hall', name: 'where' });
    expect(fields(el)).toEqual([['hidden', 'where', 'hall']]);
    expect(el.shadowRoot.activeElement).toBe($(el, '.drill-open'));
  });

  it('keyboard: arrows move, Right drills, Left and Escape go up, Escape closes', async () => {
    const el = await mount(`<li-modal-drill options='${TREE}'></li-modal-drill>`);
    await open(el);
    await key(items(el)[0], 'ArrowDown');
    expect(el.shadowRoot.activeElement).toBe(items(el)[1]);
    await key(items(el)[1], 'ArrowDown');
    expect(el.shadowRoot.activeElement).toBe(items(el)[0]);
    await key(items(el)[0], 'ArrowRight');
    await settle();
    expect(labels(el)).toEqual(['Hall', 'Roof', 'Cellar']);
    expect($(el, '.crumbs').textContent).toBe('Choose / Venues');
    await key(items(el)[0], 'ArrowLeft');
    expect(labels(el)).toEqual(['Venues', 'Online']);
    items(el)[0].click();
    await settle();
    await key(items(el)[0], 'Escape');
    expect(labels(el)).toEqual(['Venues', 'Online']);
    await key(items(el)[0], 'Escape');
    expect($(el, '[role=dialog]')).toBe(null);
    expect(el.open).toBe(false);
  });

  it('Tab wraps inside the dialog; Back button goes up; disabled never opens', async () => {
    const el = await mount(`<li-modal-drill options='${TREE}'></li-modal-drill>`);
    await open(el);
    const all = () => [...$(el, '[role=dialog]').querySelectorAll('button:not([disabled])')];
    all().at(-1).focus();
    await key(all().at(-1), 'Tab');
    expect(el.shadowRoot.activeElement).toBe(all()[0]);
    items(el)[0].click();
    await settle();
    $(el, '.drill-back').click();
    await settle();
    expect(labels(el)).toEqual(['Venues', 'Online']);
    const off = await mount(`<li-modal-drill disabled options='${TREE}'></li-modal-drill>`);
    $(off, '.drill-open').click();
    await settle();
    expect($(off, '[role=dialog]')).toBe(null);
  });
});

import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Tabs.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const html = (a = '') => `<li-tabs label="Settings" ${a}>
  <li-tab>General</li-tab><li-tab>Mail</li-tab><li-tab disabled>Billing</li-tab><li-tab>Team</li-tab>
  <li-panel>g</li-panel><li-panel>m</li-panel><li-panel>b</li-panel><li-panel>t</li-panel>
</li-tabs>`;
const tabs = (el) => [...el.querySelectorAll('li-tab')];
const panels = (el) => [...el.querySelectorAll('li-panel')];
const sel = (el) => tabs(el).map((t) => t.getAttribute('aria-selected'));

describe('li-tabs', () => {
  it('tablist labelled; tabs and panels cross-referenced', async () => {
    const el = await mount(html());
    expect($(el, '[role=tablist]').getAttribute('aria-label')).toBe('Settings');
    tabs(el).forEach((t, i) => {
      expect(t.getAttribute('role')).toBe('tab');
      expect(document.getElementById(t.getAttribute('aria-controls'))).toBe(panels(el)[i]);
      expect(panels(el)[i].getAttribute('aria-labelledby')).toBe(t.id);
      expect(panels(el)[i].getAttribute('role')).toBe('tabpanel');
    });
    expect(sel(el)).toEqual(['true', 'false', 'false', 'false']);
    expect(tabs(el).map((t) => t.tabIndex)).toEqual([0, -1, -1, -1]);
    expect(panels(el).map((p) => p.hidden)).toEqual([false, true, true, true]);
    expect(tabs(el)[2].getAttribute('aria-disabled')).toBe('true');
  });

  it('arrows activate, skip disabled, wrap; Home/End', async () => {
    const el = await mount(html());
    const onChange = vi.fn();
    el.addEventListener('change', onChange);
    await key(tabs(el)[0], 'ArrowRight');
    expect(sel(el)).toEqual(['false', 'true', 'false', 'false']);
    expect(document.activeElement).toBe(tabs(el)[1]);
    await key(tabs(el)[1], 'ArrowRight');
    expect(el.selected).toBe(3);
    await key(tabs(el)[3], 'ArrowRight');
    expect(el.selected).toBe(0);
    await key(tabs(el)[0], 'ArrowLeft');
    expect(el.selected).toBe(3);
    await key(tabs(el)[3], 'Home');
    expect(el.selected).toBe(0);
    await key(tabs(el)[0], 'End');
    expect(el.selected).toBe(3);
    expect(panels(el).map((p) => p.hidden)).toEqual([true, true, true, false]);
    expect(tabs(el).map((t) => t.tabIndex)).toEqual([-1, -1, -1, 0]);
    expect(onChange.mock.calls[0][0].detail).toEqual({ index: 1 });
  });

  it('click activates; disabled tab does not', async () => {
    const el = await mount(html('selected="1"'));
    expect(sel(el)[1]).toBe('true');
    tabs(el)[2].click();
    await settle();
    expect(el.selected).toBe(1);
    tabs(el)[3].click();
    await settle();
    expect(el.selected).toBe(3);
  });
});

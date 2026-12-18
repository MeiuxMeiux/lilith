import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Radio.svelte';
import '../components/RadioGroup.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const dot = (r) => $(r, '[role=radio]');
const state = (g) => [...g.querySelectorAll('li-radio')].map((r) => dot(r).getAttribute('aria-checked'));
const tabs = (g) => [...g.querySelectorAll('li-radio')].map((r) => dot(r).getAttribute('tabindex'));

const html = (attrs = '') => `<li-radio-group label="Plan" name="plan" ${attrs}>
  <li-radio value="free" label="Free"></li-radio>
  <li-radio value="pro" label="Pro"></li-radio>
  <li-radio value="team" label="Team" disabled></li-radio>
  <li-radio value="max" label="Max"></li-radio>
</li-radio-group>`;

describe('li-radio-group + li-radio', () => {
  it('roles: radiogroup labelled, radios labelled', async () => {
    const g = await mount(html());
    const group = $(g, '[role=radiogroup]');
    expect(g.shadowRoot.getElementById(group.getAttribute('aria-labelledby')).textContent).toBe('Plan');
    const first = g.querySelector('li-radio');
    expect(first.shadowRoot.getElementById(dot(first).getAttribute('aria-labelledby')).textContent).toBe('Free');
  });

  it('one tab stop: first enabled when empty, the checked one otherwise', async () => {
    const g = await mount(html());
    expect(state(g)).toEqual(['false', 'false', 'false', 'false']);
    expect(tabs(g)).toEqual(['0', '-1', '-1', '-1']);
    const g2 = await mount(html('value="pro"'));
    expect(state(g2)).toEqual(['false', 'true', 'false', 'false']);
    expect(tabs(g2)).toEqual(['-1', '0', '-1', '-1']);
  });

  it('arrows move selection and focus, skip disabled, wrap around', async () => {
    const g = await mount(html('value="pro"'));
    const onChange = vi.fn();
    g.addEventListener('change', onChange);
    const [, pro, , max] = g.querySelectorAll('li-radio');
    await key(dot(pro), 'ArrowDown');
    expect(g.value).toBe('max');
    expect(max.shadowRoot.activeElement).toBe(dot(max));
    expect(tabs(g)).toEqual(['-1', '-1', '-1', '0']);
    await key(dot(max), 'ArrowRight');
    expect(g.value).toBe('free');
    await key(g.querySelector('li-radio'), 'ArrowUp');
    expect(g.value).toBe('max');
    await key(dot(max), 'ArrowLeft');
    expect(g.value).toBe('pro');
    expect(onChange).toHaveBeenCalledTimes(4);
    expect(onChange.mock.calls[0][0].detail).toEqual({ value: 'max', name: 'plan' });
  });

  it('Space and click select; form value and required validity follow', async () => {
    const g = await mount(html('required'));
    expect(g.internals.validity.valid).toBe(false);
    const [free, pro, team] = g.querySelectorAll('li-radio');
    await key(dot(pro), ' ');
    expect(g.value).toBe('pro');
    expect(g.internals.value).toBe('pro');
    expect(g.internals.validity.valid).toBe(true);
    $(free, '.label').click();
    await settle();
    expect(state(g)).toEqual(['true', 'false', 'false', 'false']);
    dot(team).click();
    await settle();
    expect(g.value).toBe('free');
  });

  it('disabled group takes no tab stop and ignores keys', async () => {
    const g = await mount(html('value="free" disabled'));
    expect(tabs(g)).toEqual(['-1', '-1', '-1', '-1']);
    await key(dot(g.querySelector('li-radio')), 'ArrowDown');
    expect(g.value).toBe('free');
  });

  it('a lone radio checks itself', async () => {
    const r = await mount('<li-radio value="a" label="A"></li-radio>');
    dot(r).click();
    await settle();
    expect(dot(r).getAttribute('aria-checked')).toBe('true');
  });
});

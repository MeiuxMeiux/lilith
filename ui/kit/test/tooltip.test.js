import { afterEach, describe, expect, it } from 'vitest';
import '../components/Tooltip.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const html = '<li-tooltip text="Copy link"><button aria-describedby="hint">Copy</button></li-tooltip>';
const bubble = (t) => $(t, '.tip');

describe('li-tooltip', () => {
  it('role=tooltip in the same tree as the trigger, described-by, no title', async () => {
    const t = await mount(html);
    const tip = t.querySelector('[role=tooltip]');
    expect(tip.textContent).toBe('Copy link');
    const btn = t.querySelector('button');
    expect(btn.getAttribute('aria-describedby').split(' ')).toEqual(['hint', tip.id]);
    expect(document.getElementById(tip.id)).toBe(tip);
    expect(document.querySelector('[title]')).toBeNull();
    expect(t.shadowRoot.querySelector('[title]')).toBeNull();
    expect(bubble(t).hidden).toBe(true);
  });

  it('shows on focus, hides on Esc and on blur', async () => {
    const t = await mount(html);
    const btn = t.querySelector('button');
    btn.focus();
    btn.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    await settle();
    expect(bubble(t).hidden).toBe(false);
    await key(btn, 'Escape');
    expect(bubble(t).hidden).toBe(true);
    btn.dispatchEvent(new FocusEvent('focusin', { bubbles: true }));
    await settle();
    btn.dispatchEvent(new FocusEvent('focusout', { bubbles: true }));
    await settle();
    expect(bubble(t).hidden).toBe(true);
  });

  it('shows on hover, hides on leave; text updates live', async () => {
    const t = await mount(html);
    t.dispatchEvent(new Event('mouseenter'));
    await settle();
    expect(bubble(t).hidden).toBe(false);
    t.dispatchEvent(new Event('mouseleave'));
    await settle();
    expect(bubble(t).hidden).toBe(true);
    t.setAttribute('text', 'Copied');
    await settle();
    expect(t.querySelector('[role=tooltip]').textContent).toBe('Copied');
  });
});

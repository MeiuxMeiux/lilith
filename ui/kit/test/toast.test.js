import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../components/Toast.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

beforeEach(() => vi.useFakeTimers());
afterEach(() => {
  vi.useRealTimers();
  cleanup();
});
const texts = (t, sel) => [...t.shadowRoot.querySelectorAll(`${sel} .text`)].map((n) => n.textContent);

describe('li-toast', () => {
  it('polite and assertive live regions exist before any message', async () => {
    const t = await mount('<li-toast></li-toast>');
    expect($(t, '[role=status]').getAttribute('aria-live')).toBe('polite');
    expect($(t, '[role=alert]').getAttribute('aria-live')).toBe('assertive');
    t.show('Saved');
    t.show('Payment failed', { urgent: true });
    await settle();
    expect(texts(t, '[role=status]')).toEqual(['Saved']);
    expect(texts(t, '[role=alert]')).toEqual(['Payment failed']);
  });

  it('renders text, never HTML', async () => {
    const t = await mount('<li-toast></li-toast>');
    t.show('<img src=x>');
    await settle();
    expect($(t, '.toast img')).toBeNull();
    expect(texts(t, '[role=status]')).toEqual(['<img src=x>']);
  });

  it('auto-dismisses; hover and focus pause with remaining time, leaving resumes', async () => {
    const t = await mount('<li-toast duration="1000"></li-toast>');
    const onDismiss = vi.fn();
    t.addEventListener('dismiss', onDismiss);
    t.show('A');
    await settle();
    vi.advanceTimersByTime(600);
    t.dispatchEvent(new Event('mouseenter'));
    vi.advanceTimersByTime(5000);
    await settle();
    expect(texts(t, '[role=status]')).toEqual(['A']);
    t.dispatchEvent(new Event('mouseleave'));
    vi.advanceTimersByTime(300);
    await settle();
    expect(texts(t, '[role=status]')).toEqual(['A']);
    t.dispatchEvent(new FocusEvent('focusin'));
    vi.advanceTimersByTime(5000);
    t.dispatchEvent(new FocusEvent('focusout', { relatedTarget: null }));
    vi.advanceTimersByTime(150);
    await settle();
    expect(texts(t, '[role=status]')).toEqual([]);
    expect(onDismiss).toHaveBeenCalledTimes(1);
  });

  it('duration 0 is sticky; Esc and the dismiss button remove', async () => {
    const t = await mount('<li-toast close-label="Close it"></li-toast>');
    t.show('one', { duration: 0 });
    t.show('two', { duration: 0 });
    await settle();
    vi.advanceTimersByTime(60000);
    await settle();
    expect(texts(t, '[role=status]')).toEqual(['one', 'two']);
    await key(t, 'Escape');
    expect(texts(t, '[role=status]')).toEqual(['one']);
    const x = $(t, '.x');
    expect(x.getAttribute('aria-label')).toBe('Close it');
    x.click();
    await settle();
    expect(texts(t, '[role=status]')).toEqual([]);
  });
});

import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Switch.svelte';
import '../components/Input.svelte';
import '../components/Button.svelte';
import '../components/SignaturePad.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

afterEach(cleanup);

describe('li-signature-pad', () => {
  it('a labelled canvas, Undo/Clear, a typed fallback switch; no native choice controls', async () => {
    const el = await mount('<li-signature-pad label="Guardian signature"></li-signature-pad>');
    const c = $(el, 'canvas');
    expect(el.shadowRoot.getElementById(c.getAttribute('aria-labelledby')).textContent).toBe('Guardian signature');
    expect(c.getAttribute('role')).toBe('img');
    expect([...el.shadowRoot.querySelectorAll('li-button')].map((b) => b.dataset.act)).toEqual(['undo', 'clear']);
    expect(el.shadowRoot.querySelector('select, input, button, [style]')).toBeNull();
  });

  it('strokes emit a compact SVG path; undo empties it again', async () => {
    const el = await mount('<li-signature-pad name="sig"></li-signature-pad>');
    const on = vi.fn();
    el.addEventListener('change', on);
    const c = $(el, 'canvas');
    const pe = (t, x, y) => c.dispatchEvent(new PointerEvent(t, { clientX: x, clientY: y, pointerId: 1, bubbles: true }));
    pe('pointerdown', 10, 10); pe('pointermove', 30, 14); pe('pointerup', 30, 14);
    await settle();
    const d = on.mock.calls.at(-1)[0].detail;
    expect(d.done).toBe(true);
    expect(d.value).toMatch(/<path d="M10 10l20 4"/);
    expect(d.value).not.toMatch(/base64|data:/);
    $(el, 'li-button[data-act="undo"]').click();
    await settle();
    expect(on.mock.calls.at(-1)[0].detail).toMatchObject({ value: '', done: false });
  });

  it('keyboard path: the switch swaps the pad for a typed name', async () => {
    const el = await mount('<li-signature-pad></li-signature-pad>');
    const on = vi.fn();
    el.addEventListener('change', on);
    $(el, 'li-switch').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked: true } }));
    await settle();
    expect($(el, '.box').hidden).toBe(true);
    const li = $(el, 'li-input');
    li.value = 'Morgan Vale';
    li.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value: 'Morgan Vale' } }));
    await settle();
    expect(on.mock.calls.at(-1)[0].detail).toMatchObject({ value: '', typed: 'Morgan Vale', done: true });
  });
});

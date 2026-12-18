import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Stepper.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

afterEach(cleanup);
const html = `<li-stepper label="Booking">
  <section data-label="Event"><label>Name <input name="ev" required></label></section>
  <section data-label="Date"><p>pick</p></section>
  <section data-label="Confirm"><p>ok</p></section>
</li-stepper>`;
const dots = (s) => [...s.shadowRoot.querySelectorAll('.dot')];
const nextBtn = (s) => $(s, '.btn.primary');
const backBtn = (s) => $(s, '.btn:not(.primary)');
const shown = (s) => [...s.children].map((c) => !c.hidden);

describe('li-stepper', () => {
  it('step list in a labelled nav, current step shown alone, live region', async () => {
    const s = await mount(html);
    expect($(s, 'nav').getAttribute('aria-label')).toBe('Booking');
    expect(dots(s).map((d) => d.textContent)).toEqual(['1Event', '2Date', '3Confirm']);
    expect(dots(s)[0].getAttribute('aria-current')).toBe('step');
    expect(dots(s)[1].disabled).toBe(true); // not reached yet
    expect(shown(s)).toEqual([true, false, false]);
    expect(backBtn(s).disabled).toBe(true);
    expect($(s, '[role=status]').textContent).toBe('Step 1 of 3: Event');
  });

  it('Next refuses an invalid step, then advances; Back and reached steps navigate', async () => {
    const s = await mount(html);
    const step = vi.fn();
    s.addEventListener('step', step);
    nextBtn(s).click();
    await settle();
    expect(shown(s)).toEqual([true, false, false]);
    expect(step).not.toHaveBeenCalled();
    s.querySelector('input').value = 'Night set';
    nextBtn(s).click();
    await settle();
    expect(shown(s)).toEqual([false, true, false]);
    expect(s.current).toBe(1);
    expect(step.mock.calls[0][0].detail).toEqual({ index: 1, label: 'Date' });
    expect($(s, '[role=status]').textContent).toBe('Step 2 of 3: Date');
    backBtn(s).click();
    await settle();
    expect(shown(s)).toEqual([true, false, false]);
    expect(dots(s)[1].disabled).toBe(false); // reached, so still reachable
    dots(s)[1].click();
    await settle();
    expect(s.current).toBe(1);
  });

  it('last step says Finish and fires complete', async () => {
    const s = await mount(html);
    s.querySelector('input').value = 'x';
    s.current = 2;
    await settle();
    expect(nextBtn(s).textContent).toBe('Finish');
    const done = vi.fn();
    s.addEventListener('complete', done);
    nextBtn(s).click();
    expect(done.mock.calls[0][0].detail).toEqual({ index: 2 });
  });

  it('no native controls of its own; 44 px targets; themed thin scrollbar on the step list', () => {
    const css = readFileSync('components/stepper.css', 'utf8');
    expect(css).toMatch(/\.dot \{[^}]*min-block-size: var\(--li-tap\)/);
    expect(css).toMatch(/\.btn \{[^}]*min-block-size: var\(--li-tap\)/);
    expect(css).toMatch(/scrollbar-width: thin/);
    expect(readFileSync('components/Stepper.svelte', 'utf8')).not.toMatch(/<(input|select)\b/);
  });
});

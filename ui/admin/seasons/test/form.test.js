// The add/edit form: one PUT per save with the whole list, li-select dates, li-switch +
// li-color-wheel overrides, banner counter, and 422 overlap / contrast pair / cap shown
// beside the field the server names (its own words, no client contrast guess).
import { afterEach, describe, expect, it } from 'vitest';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { B, SPRING, WINTER } from './mock.js';

const PUT = `PUT ${B}`;
afterEach(() => document.body.replaceChildren());
const sel = (el, f) => q(el, `li-select[data-field="${f}"]`);

async function fill(el) {
  await act(el, 'add');
  await type(el, 'name', 'Frost Fair');
  await change(sel(el, 'start-month'), { value: '2' });
  await change(sel(el, 'start-day'), { value: '30' }); // Feb has no 30: clamped to 29
  await change(sel(el, 'start-day'), { value: '10' });
  await change(sel(el, 'end-month'), { value: '2' });
  await change(sel(el, 'end-day'), { value: '14' });
}

describe('add', () => {
  it('builds a season and PUTs the whole list once; the form closes', async () => {
    const { el, s } = await mount();
    await fill(el);
    expect(qa(el, 'li-select[data-field="start-day"] li-option').length).toBe(29);
    await change(q(el, 'li-switch[data-token="accent"]'), { checked: true });
    expect(qa(el, 'li-color-wheel').map((w) => w.dataset.wheel)).toEqual(['dark/accent', 'light/accent']);
    await change(q(el, '[data-wheel="light/accent"]'), { value: '#2050A0' });
    await act(el, 'save');
    expect(s.lines()).toEqual([PUT]);
    const [w, sp, f] = s.calls[0].body.seasons;
    expect([w, sp]).toEqual([WINTER, SPRING]);
    expect(f).toMatchObject({ id: 'frost-fair', name: 'Frost Fair', start: { month: 2, day: 10 }, end: { month: 2, day: 14 }, banner: null });
    expect(Object.keys(f.dark)).toEqual(['accent']);
    expect(f.light).toEqual({ accent: '#2050a0' });
    expect(q(el, '[data-form]')).toBeNull();
    expect(text(el, '[data-result]')).toBe('Saved "Frost Fair".');
  });

  it('banner counter counts chars; over 80 marks the field and disables Save', async () => {
    const { el, s } = await mount();
    await act(el, 'add');
    await type(el, 'name', 'Frost Fair');
    await type(el, 'banner', 'é'.repeat(80));
    expect(text(el, '[data-count]')).toBe('80/80');
    expect(q(el, 'li-button[data-act="save"]').disabled).toBe(false);
    await type(el, 'banner', 'x'.repeat(81));
    expect(text(el, '[data-count]')).toBe('81/80');
    expect(q(el, 'li-input[data-field="banner"]').error).toMatch(/At most 80/);
    expect(q(el, 'li-button[data-act="save"]').disabled).toBe(true);
    expect(s.lines()).toEqual([]);
  });
});

describe('422 placement', () => {
  it('overlap: server words next to the dates, form stays open', async () => {
    const { el, s } = await mount({ refuse: 'overlap' });
    await fill(el);
    await act(el, 'save');
    expect(s.lines()).toEqual([PUT]);
    expect(text(el, '[data-form] [data-err="overlap"]')).toBe("seasons 'winter-lights' and 'frost' overlap on 12/24");
    expect(q(el, '[data-form]')).not.toBeNull();
  });

  it('contrast on the edited season: in that variant, naming the failing pair', async () => {
    const { el, s } = await mount({ refuse: 'contrast' });
    await act(el, 'edit', '[data-season="winter-lights"]');
    await act(el, 'save');
    expect(s.lines()).toEqual([PUT]);
    expect(s.calls[0].body.seasons[0].id).toBe('winter-lights');
    expect(q(el, '[data-variant-group="dark"] [data-err]')).toBeNull();
    expect(text(el, '[data-variant-group="light"] [data-err="contrast"]')).toMatch(/is 3\.10:1, needs 4\.5:1/);
    expect(text(el, '[data-pair]')).toBe('Failing pair: on-accent on accent.');
    expect(q(el, '[data-wheel="light/accent"]').hasAttribute('data-bad')).toBe(true);
    expect(q(el, '[data-wheel="dark/accent"]').hasAttribute('data-bad')).toBe(false);
  });

  it('contrast on another season while adding: shown on that row, not in the form', async () => {
    const { el } = await mount({ refuse: 'contrast' });
    await fill(el);
    await act(el, 'save');
    expect(q(el, '[data-form] [data-err]')).toBeNull();
    expect(text(el, '[data-season="winter-lights"] [data-err="contrast"]')).toMatch(/needs 4\.5:1/);
  });

  it('cap/invalid inside the form: beside Save; cancel clears it, no extra calls', async () => {
    const { el, s } = await mount({ refuse: 'cap' });
    await fill(el);
    await act(el, 'save');
    expect(text(el, '[data-form] [data-err="cap"]')).toBe('at most 12 seasons, got 13');
    await act(el, 'cancel');
    expect(q(el, '[data-form]')).toBeNull();
    expect(q(el, '[data-err]')).toBeNull();
    expect(s.lines()).toEqual([PUT]);
  });
});

// BURN-DOUBLE-A2-04: who isn't ready. Filters with counts, sort by name or most missing, a
// CSV with names and missing items only (no health field), season end for managers only.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa } from './helpers.js';
import { households } from '../src/api.js';
import { csvText, options, view } from '../src/filters.js';
import { ROWS } from './mock.js';

afterEach(() => cleanup());
const ids = (el) => qa(el, '[data-house]').map((r) => r.dataset.house);

describe('families: who is not ready', () => {
  it('filters with a count each; filters combine (all must hold)', async () => {
    const { el } = await mount();
    const chips = q(el, 'li-chip-picker[data-field="filters"]');
    expect(chips.options.map((o) => `${o.value}:${o.badge}`)).toEqual(['contact:1', 'pickup:1', 'allergy:1', 'notes:1']);
    await pick(chips, ['contact']);
    expect(ids(el)).toEqual(['g2']);
    await pick(chips, ['contact', 'allergy']);
    expect(ids(el)).toEqual([]);
    expect(q(el, '[data-empty]').textContent).toBe('No household matches.');
    await pick(chips, ['allergy']);
    expect(ids(el)).toEqual(['g1']);
  });

  it('sorts by name, or most missing first', async () => {
    const { el } = await mount();
    expect(ids(el)).toEqual(['g1', 'g2']);
    await pick(q(el, 'li-segmented[data-field="sort"]'), 'missing');
    expect(ids(el)).toEqual(['g2', 'g1']);
  });

  it('CSV: names and missing items only, never a health field', async () => {
    const { el } = await mount();
    const a = q(el, 'a[data-act="csv"]');
    const text = decodeURIComponent(a.getAttribute('href').split(',').slice(1).join(','));
    expect(text).toBe('"Guardian","Kids","Missing"\n"Morgan Vale","Wren; Ash <b>x</b>","nothing"\n"Rook Lane","Lark","no emergency contact; no pickup person"\n');
    expect(text).not.toMatch(/allerg|vegan|dietary|medical|notes|epipen|20(16|17|19)/i);
    expect(csvText(view(households({ rows: ROWS() }), ['pickup']))).not.toMatch(/Morgan/);
  });

  it('season end shows for household.manage only, saves end of day, no purge button', async () => {
    let { el, s } = await mount();
    expect(q(el, '[data-season]')).toBeNull();
    cleanup();
    ({ el, s } = await mount({ perms: ['household.*'] }));
    expect(q(el, '[data-act="season-save"]').hasAttribute('disabled')).toBe(true);
    await pick(q(el, 'li-date[data-field="season-end"]'), '2027-08-31');
    await act(el, 'season-save');
    expect(s.season).toEqual([new Date('2027-08-31T23:59:59').getTime()]);
    expect(q(el, '[data-season-said]').textContent).toMatch(/saved: 2027-08-31/);
    expect(el.shadowRoot.innerHTML).not.toMatch(/purge/i);
  });

  it('a refused season save says so in plain words', async () => {
    const { el } = await mount({ perms: ["household.manage"] });
    await pick(q(el, 'li-date[data-field="season-end"]'), 'nope');
    await act(el, 'season-save');
    expect(q(el, '[data-season-said]').textContent).toBe('Pick the season end day.');
    expect(options([]).map((o) => o.badge)).toEqual(['0', '0', '0', '0']);
  });
});

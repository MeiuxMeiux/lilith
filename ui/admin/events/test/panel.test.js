// The Events panel: list by status, quick add, the row's Public switch, 403 = No access.
import { describe, expect, it } from 'vitest';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { B } from './mock.js';
import { wall } from '../src/zone.js';

const ids = (el) => qa(el, '[data-event]').map((r) => r.dataset.event);

describe('li-events panel', () => {
  it('loads events and venues once; upcoming first, soonest first, with the venue name', async () => {
    const { el, s } = await mount({}, true);
    expect(s.lines()).toEqual([`GET ${B}/events`, `GET ${B}/venues`]);
    expect(ids(el)).toEqual(['e1', 'e2']);
    expect(text(el, '[data-event="e1"]')).toContain('The Vault');
    expect(text(el, '[data-event="e2"]')).toContain('Leeds');
    expect(q(el, '[data-event="e1"] li-switch[data-public]').checked).toBe(true);
  });

  it('the status filter lists that status only, and says when there are none', async () => {
    const { el } = await mount();
    await change(q(el, 'li-segmented[data-filter]'), { value: 'past' });
    expect(ids(el)).toEqual(['e3']);
    await change(q(el, 'li-segmented[data-filter]'), { value: 'cancelled' });
    expect(ids(el)).toEqual([]);
    expect(text(el, '[data-empty]')).toBe('No cancelled events.');
  });

  it('quick add saves a draft gig at the picked wall time in the browser zone', async () => {
    const { el, s } = await mount();
    await type(el, 'quick-title', 'Nocturne Rooftop');
    await change(q(el, 'li-date[data-field="quick-date"]'), { value: '2099-06-05' });
    await act(el, 'quick-add');
    const b = s.last(`${B}/events`);
    expect(b).toMatchObject({ title: 'Nocturne Rooftop', kind: 'gig', status: 'draft', public: false });
    expect(wall(b.starts_at, b.tz)).toEqual({ date: '2099-06-05', time: '22:00' });
    expect(text(el, '[data-done]')).toBe('Added Nocturne Rooftop as a draft.');
    expect(ids(el)).toContain('new1');
  });

  it('quick add without a date says so and sends nothing', async () => {
    const { el, s } = await mount();
    await type(el, 'quick-title', 'No date');
    await act(el, 'quick-add');
    expect(text(el, '[data-quick-err]')).toBe('Pick a date.');
    expect(s.calls).toEqual([]);
  });

  it('Public on announces a draft (whole row sent); off hides it, status kept', async () => {
    const { el, s } = await mount();
    await change(q(el, '[data-event="e2"] li-switch[data-public]'), { checked: true });
    expect(s.last(`${B}/events/e2`)).toMatchObject({ title: 'Nocturne Warehouse', public: true, status: 'announced', city: 'Leeds' });
    expect(text(el, '[data-done]')).toBe('Nocturne Warehouse is public.');
    expect(text(el, '[data-event="e2"] [data-chip]')).toBe('Announced');
    await change(q(el, '[data-event="e2"] li-switch[data-public]'), { checked: false });
    expect(s.last(`${B}/events/e2`)).toMatchObject({ public: false, status: 'announced' });
    expect(text(el, '[data-done]')).toBe('Nocturne Warehouse is hidden.');
  });

  it('a 403 on load is No access; a refused write shows the server reason in words', async () => {
    const { el } = await mount({ denied: true });
    expect(text(el, '[data-denied]')).toMatch(/^No access/);
    expect(q(el, '[data-quick]')).toBeNull();
    const m = await mount({ refuse: 'ticket_url must be https' });
    await change(q(m.el, '[data-event="e2"] li-switch[data-public]'), { checked: true });
    expect(text(m.el, '[data-err]')).toBe('The ticket link must start with https://.');
  });
});

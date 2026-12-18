// Repeat nights (weekly / two-weekly, 2..12, private drafts) and the zone picker.
import { describe, expect, it } from 'vitest';
import { act, change, mount, q, qa, text, wait } from './helpers.js';
import { B } from './mock.js';
import { clashes, plan, zones } from '../src/repeat.js';
import { epoch, wall } from '../src/zone.js';

const NY = 'America/New_York';
const night = (date, time, end = null) => ({ id: 'r', title: 'Residency', kind: 'residency', tz: NY, starts_at: epoch(date, time, NY), ends_at: end && epoch(end[0], end[1], NY), status: 'announced', public: true });
const walls = (cs, k = 'starts_at') => cs.map((c) => wall(c[k], c.tz));
const edit = async (el, id) => (q(el, `[data-event="${id}"] li-button[data-act="edit"]`).click(), await wait());

describe('repeat plan (pure)', () => {
  it('keeps 22:00 local across both DST changes', () => {
    const spring = plan(night('2099-03-01', '22:00'), 7, 4); // US spring forward 2099-03-08
    expect(walls(spring).map((w) => w.time)).toEqual(['22:00', '22:00', '22:00', '22:00']);
    expect(walls(spring).map((w) => w.date)).toEqual(['2099-03-08', '2099-03-15', '2099-03-22', '2099-03-29']);
    const fall = plan(night('2099-10-25', '22:00'), 14, 3); // fall back 2099-11-01
    expect(walls(fall).map((w) => `${w.date} ${w.time}`)).toEqual(['2099-11-08 22:00', '2099-11-22 22:00', '2099-12-06 22:00']);
  });
  it('an end after midnight stays after midnight; copies are private drafts', () => {
    const cs = plan(night('2099-03-06', '23:00', ['2099-03-07', '03:00']), 7, 2);
    expect(walls(cs, 'ends_at')).toEqual([{ date: '2099-03-14', time: '03:00' }, { date: '2099-03-21', time: '03:00' }]);
    expect(cs.every((c) => c.status === 'draft' && c.public === false && c.id === '')).toBe(true);
  });
  it('count limits are 2 to 12', () => {
    const e = night('2099-01-01', '21:00');
    expect(plan(e, 7, 1)).toEqual([]);
    expect(plan(e, 7, 13)).toEqual([]);
    expect(plan(e, 7, 2)).toHaveLength(2);
    expect(plan(e, 7, 12)).toHaveLength(12);
  });
  it('marks dates that already have an event; zones list the used ones, own first', () => {
    const [c] = plan(night('2099-01-01', '21:00'), 7, 2);
    expect(clashes(c, [{ id: 'x', title: 'Other night', starts_at: epoch('2099-01-08', '12:00', NY) }])).toEqual(['Other night']);
    expect(zones([{ tz: 'UTC' }, { tz: NY }, { tz: 'UTC' }], 'Europe/London')).toEqual(['Europe/London', NY, 'UTC']);
  });
});

describe('li-events repeat', () => {
  it('previews the dates, marks a clash, makes private drafts through create', async () => {
    const { el, s } = await mount();
    await edit(el, 'e1'); // Nocturne Fridays, 3 days out; DRAFT e2 is 9 days out (no clash at +7)
    await act(el, 'repeat');
    await change(q(el, 'li-select[data-field="count"]'), { value: '2' });
    expect(qa(el, '[data-repeat-dates] li')).toHaveLength(2);
    await act(el, 'repeat-go');
    const posts = s.calls.filter((c) => c.method === 'POST');
    expect(posts.map((c) => c.url)).toEqual([`${B}/events`, `${B}/events`]);
    expect(posts.every((c) => c.body.status === 'draft' && c.body.public === false && c.body.title === 'Nocturne Fridays')).toBe(true);
    expect(text(el, '[data-repeat-done]')).toMatch(/^Made 2 private drafts: /);
    expect(qa(el, '[data-event]').map((r) => r.dataset.event)).toEqual(expect.arrayContaining(['new1', 'new2']));
  });

  it('a failure halfway says which dates exist and which were not made', async () => {
    const { el, s } = await mount();
    s.failAt = 2;
    await edit(el, 'e1');
    await act(el, 'repeat');
    await change(q(el, 'li-select[data-field="count"]'), { value: '3' });
    await act(el, 'repeat-go');
    expect(s.calls.filter((c) => c.method === 'POST')).toHaveLength(2);
    expect(text(el, '[data-repeat-err]')).toMatch(/^Made 1 private draft: .+\. Stopped at .+: The end is before the start\. Not made: .+, .+\.$/);
  });

  it('the zone picker lists used zones and saves a picked one', async () => {
    const { el, s } = await mount();
    await edit(el, 'e2');
    await change(q(el, 'li-select[data-field="zone"]'), { value: 'UTC' });
    await act(el, 'save');
    expect(s.last(`${B}/events/e2`).tz).toBe('UTC');
    expect(q(el, 'li-input[data-field="tz"]')).toBeNull();
  });
});

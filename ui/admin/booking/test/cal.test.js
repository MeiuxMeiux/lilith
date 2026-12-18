import { afterEach, describe, expect, it } from 'vitest';
import { apply, block, entries, model, ranges, rangeText, unblock } from '../src/cal.js';
import { template } from '../src/mail.js';
import { act, change, mount, q, qa, text } from './helpers.js';
import { S } from './mock.js';
import { readFileSync } from 'node:fs';

afterEach(() => document.body.replaceChildren());

describe('availability model', () => {
  it('reads the server shapes and writes back only its keys', () => {
    const v = { tz: 'UTC', slot_minutes: 30, requests: { enabled: true, days: 'fri,sat', blackouts: '2027-01-02..2027-01-04,bad,2026-12-31', max_open_per_email: 4 }, hours: { fri_open: '21:00', fri_close: '03:00' } };
    const m = model(v);
    expect(m.week.filter((w) => w.on).map((w) => w.day)).toEqual(['fri', 'sat']);
    expect(m.week[4]).toMatchObject({ open: '21:00', close: '03:00' });
    expect(m.blackouts).toEqual([{ from: '2026-12-31', to: '2026-12-31' }, { from: '2027-01-02', to: '2027-01-04' }]);
    m.week[0].on = true;
    const out = apply(v, m);
    expect(out.slot_minutes).toBe(30);
    expect(out.requests).toMatchObject({ days: 'mon,fri,sat', blackouts: '2026-12-31,2027-01-02..2027-01-04', max_open_per_email: 4, hold_days: 5 });
    expect(out.hours).toMatchObject({ mon_open: '20:00', tue_open: '', fri_open: '21:00' });
  });

  it('block and unblock a day (a range through it splits)', () => {
    const rs = ranges('2027-01-02..2027-01-04');
    expect(rangeText(block(rs, '2027-01-09'))).toBe('2027-01-02..2027-01-04,2027-01-09');
    expect(rangeText(unblock(rs, '2027-01-03'))).toBe('2027-01-02,2027-01-04');
    expect(block(rs, '2027-01-03')).toBe(rs);
  });

  it('calendar entries: bookings, holds, gigs and blocked days, by day', () => {
    const reqs = [{ id: 'a', status: 'accepted', day: '2027-01-05', name: 'Ada', start_ms: 1 }, { id: 'b', status: 'declined', day: '2027-01-06', start_ms: 2 }];
    const gigs = [{ id: 'g', title: 'Fridays', starts_at: Date.parse('2027-01-08T22:00:00Z'), tz: 'UTC' }];
    const es = entries(reqs, gigs, ranges('2027-01-01..2027-01-02'), '2027-01-02', '2027-01-31');
    expect(es.map((e) => `${e.day} ${e.kind}`)).toEqual(['2027-01-02 blocked', '2027-01-05 accepted', '2027-01-08 gig']);
  });

  it('templates name the person and the day in their zone', () => {
    const t = template('decline', { name: 'Ada Lane', start_ms: Date.parse('2027-03-13T23:30:00Z'), tz: 'Asia/Tokyo' });
    expect(t.subject).toContain('Sunday, 14 March 2027');
    expect(t.text).toMatch(/^Hi Ada,/);
  });
});

describe('li-booking calendar and availability', () => {
  const view = (el, v) => change(q(el, 'li-segmented[data-view]'), { value: v });

  it('agenda shows bookings, holds and gigs; tapping a day blocks it', async () => {
    const { el, s } = await mount();
    await view(el, 'calendar');
    expect(qa(el, '[data-agenda] [data-entry]').map((n) => n.dataset.entry)).toEqual(['gig', 'accepted', 'held']);
    const d = new Date(Date.now() + 40 * 864e5).toISOString().slice(0, 10);
    await change(q(el, 'li-calendar[data-month]'), { value: d });
    expect(text(el, `[data-day="${d}"]`)).toContain('Nothing on this day.');
    await act(el, 'block');
    expect(s.last(S).settings.requests.blackouts).toBe(d);
    expect(text(el, '[data-done]')).toMatch(/is blocked\.$/);
    expect(q(el, '[data-agenda] [data-entry="blocked"]')).not.toBeNull();
    await act(el, 'block');
    expect(s.last(S).settings.requests.blackouts).toBe('');
  });

  it('edits weekly hours and rules, then saves them', async () => {
    const { el, s } = await mount();
    await view(el, 'availability');
    expect(q(el, 'li-time[data-field="fri-open"]').value).toBe('21:00');
    expect(q(el, 'li-time[data-field="mon-open"]')).toBeNull();
    await change(q(el, 'li-switch[data-field="day-mon"]'), { checked: true });
    await change(q(el, 'li-time[data-field="mon-open"]'), { value: '19:30' });
    await change(q(el, 'li-date[data-field="black-from"]'), { value: '2027-02-01' });
    await change(q(el, 'li-date[data-field="black-to"]'), { value: '2027-02-03' });
    await act(el, 'add-range');
    const per = q(el, 'li-input[data-field="per_day"]');
    per.value = '2';
    per.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await act(el, 'save');
    const out = s.last(S).settings;
    expect(out.requests).toMatchObject({ days: 'mon,fri,sat', blackouts: '2027-02-01..2027-02-03', per_day: 2 });
    expect(out.hours).toMatchObject({ mon_open: '19:30', fri_open: '21:00', tue_open: '' });
    expect(text(el, '[data-availability] [data-done]')).toBe('Availability saved.');
  });

  it('every weekday card has the same structure: switch, then From and Until on the one grid', async () => {
    const { el } = await mount();
    await view(el, 'availability');
    await change(q(el, 'li-switch[data-field="day-mon"]'), { checked: true });
    const cards = qa(el, '[data-week] > li');
    expect(cards.map((c) => c.dataset.weekday)).toEqual(['mon', 'tue', 'wed', 'thu', 'fri', 'sat', 'sun']);
    for (const c of cards) {
      expect(c.className).toBe('card wk');
      const kids = [...c.children].map((n) => n.tagName.toLowerCase() + (n.label ? `:${n.label}` : ''));
      if (c.children.length > 1) expect(kids.slice(1)).toEqual(['li-time:From', 'li-time:Until']);
    }
    const css = readFileSync('components/booking.css', 'utf8');
    expect(css).toMatch(/\.wk\s*\{[^}]*display:\s*grid/);
  });
});

// Edit: venue (pick + new), flyer from the media picker, full-row save, duplicate as new.
import { describe, expect, it } from 'vitest';
import { act, change, mount, q, text, type, wait } from './helpers.js';
import { B } from './mock.js';
import { wall } from '../src/zone.js';

const edit = async (el, id) => (q(el, `[data-event="${id}"] li-button[data-act="edit"]`).click(), await wait());
const F = '[data-form]';

describe('event form', () => {
  it('edits venue, tickets, status and an end past midnight; Save sends the whole row', async () => {
    const { el, s } = await mount();
    await edit(el, 'e2');
    await change(q(el, `${F} li-select[data-field="venue"]`), { value: 'v1' });
    await type(el, 'ticket_url', 'https://tickets.example/nocturne');
    await change(q(el, `${F} li-switch[data-field="has-end"]`), { checked: true });
    await change(q(el, `${F} li-time[data-field="end"]`), { value: '03:00' });
    await act(el, 'save');
    const b = s.last(`${B}/events/e2`);
    expect(b).toMatchObject({ venue_id: 'v1', ticket_url: 'https://tickets.example/nocturne', city: 'Leeds', status: 'draft' });
    expect(b.ends_at).toBeGreaterThan(b.starts_at);
    expect(wall(b.ends_at, b.tz).time).toBe('03:00');
    expect(text(el, '[data-done]')).toBe('Saved.');
    expect(q(el, F)).toBeNull();
  });

  it('flyer from the media picker stores the media id; Remove clears it', async () => {
    const { el, s } = await mount();
    await edit(el, 'e1');
    await act(el, 'flyer-pick');
    const pk = q(el, `${F} li-media-picker`);
    expect(pk.open).toBe(true);
    pk.dispatchEvent(new CustomEvent('pick', { detail: { items: [{ id: '01FLYER', src: '/p/media/01FLYER/web', alt: 'Crowd' }] } }));
    await wait();
    expect(text(el, '[data-flyer-name]')).toBe('Flyer: Crowd');
    await act(el, 'save');
    expect(s.last(`${B}/events/e1`).flyer_media_id).toBe('01FLYER');
    await edit(el, 'e1');
    await act(el, 'flyer-clear');
    await act(el, 'save');
    expect(s.last(`${B}/events/e1`).flyer_media_id).toBe('');
  });

  it('Duplicate as new creates a private draft a week on and opens it', async () => {
    const { el, s } = await mount();
    await edit(el, 'e1');
    await act(el, 'dup');
    const b = s.last(`${B}/events`);
    expect(b).toMatchObject({ title: 'Nocturne Fridays', kind: 'residency', venue_id: 'v1', status: 'draft', public: false });
    const was = wall(s.events[0].starts_at, 'Europe/London').time;
    expect(wall(b.starts_at, 'Europe/London').time).toBe(was);
    expect(q(el, F).dataset.form).toBe('new1');
    expect(text(el, '[data-done]')).toBe('Copied as a draft a week on.');
  });

  it('New venue adds and picks it; without events.manage it says so', async () => {
    const { el, s } = await mount();
    await edit(el, 'e2');
    await act(el, 'venue-new');
    await type(el, 'venue-name', 'Nocturne Hall');
    await act(el, 'venue-add');
    expect(s.last(`${B}/venues`)).toMatchObject({ name: 'Nocturne Hall' });
    expect(q(el, `${F} li-select[data-field="venue"]`).value).toBe('v2');
    const m = await mount({ noManage: true });
    await edit(m.el, 'e2');
    await act(m.el, 'venue-new');
    await type(m.el, 'venue-name', 'X');
    await act(m.el, 'venue-add');
    expect(text(m.el, '[data-venue-err]')).toMatch(/needs events.manage/);
  });

  it('a blank title or unknown zone is refused before any call', async () => {
    const { el, s } = await mount();
    await edit(el, 'e2');
    await change(q(el, `${F} li-select[data-field="zone"]`), { value: '(other)' });
    await type(el, 'tz', 'Mars/Olympus');
    await act(el, 'save');
    expect(text(el, '[data-form-err]')).toMatch(/time zone is not known/);
    await type(el, 'title', ' ');
    await act(el, 'save');
    expect(text(el, '[data-form-err]')).toBe('Give it a title.');
    expect(s.calls).toEqual([]);
  });
});

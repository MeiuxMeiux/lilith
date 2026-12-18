// Wall time <-> epoch ms through Intl, across DST, and the list/write helpers in api.js.
import { describe, expect, it } from 'vitest';
import { epoch, shift, wall, known } from '../src/zone.js';
import { copy, flip, input, live, shown } from '../src/api.js';

describe('zone maths', () => {
  it('round-trips a wall time in a zone, summer and winter', () => {
    const s = epoch('2026-07-04', '22:00', 'Europe/London');
    expect(s).toBe(Date.UTC(2026, 6, 4, 21, 0));
    expect(wall(s, 'Europe/London')).toEqual({ date: '2026-07-04', time: '22:00' });
    expect(epoch('2026-12-12', '23:30', 'America/New_York')).toBe(Date.UTC(2026, 11, 13, 4, 30));
  });

  it('a weekly night keeps its hour over a DST change', () => {
    const s = epoch('2026-10-23', '22:00', 'Europe/London');
    const n = shift(s, 'Europe/London', 7);
    expect(wall(n, 'Europe/London')).toEqual({ date: '2026-10-30', time: '22:00' });
    expect(n - s).toBe(7 * 864e5 + 36e5);
  });

  it('a time in the spring-forward gap lands after it; bad input is null', () => {
    const s = epoch('2026-03-29', '01:30', 'Europe/London');
    expect(wall(s, 'Europe/London').time).toBe('02:30');
    expect(epoch('2026-13-01', '10:00', 'UTC')).toBeNull();
    expect(epoch('2026-01-01', '25:00', 'UTC')).toBeNull();
    expect(known('Mars/Olympus')).toBe(false);
    expect(known('UTC')).toBe(true);
  });
});

describe('events helpers', () => {
  const e = { id: 'e1', title: 'N', kind: 'gig', starts_at: Date.UTC(2026, 9, 23, 21), ends_at: Date.UTC(2026, 9, 24, 2), tz: 'Europe/London', status: 'announced', public: true, updated_at: 9 };

  it('input carries every Input field and no id or updated_at', () => {
    expect(Object.keys(input(e)).sort()).toEqual(['city', 'ends_at', 'flyer_media_id', 'kind', 'notes_private', 'public', 'starts_at', 'status', 'ticket_url', 'title', 'tz', 'venue_id']);
  });

  it('copy is a private draft a week on at the same wall time, same length', () => {
    const c = copy(e);
    expect(c).toMatchObject({ id: '', status: 'draft', public: false, title: 'N' });
    expect(wall(c.starts_at, c.tz)).toEqual({ date: '2026-10-30', time: '22:00' });
    expect(c.ends_at - c.starts_at).toBe(e.ends_at - e.starts_at);
  });

  it('the public switch announces a draft and makes a private kind a gig; off only hides', () => {
    const on = flip({ ...e, kind: 'private', status: 'draft', public: false }, true);
    expect(on).toMatchObject({ public: true, status: 'announced', kind: 'gig' });
    expect(live(on)).toBe(true);
    expect(flip(e, false)).toMatchObject({ public: false, status: 'announced' });
    expect(live(flip({ ...e, status: 'cancelled' }, true))).toBe(true);
  });

  it('upcoming hides past rows; a status filter shows only that status', () => {
    const now = Date.UTC(2026, 9, 1);
    const all = [e, { ...e, id: 'old', starts_at: now - 3 * 864e5, ends_at: null }, { ...e, id: 'p', status: 'past' }];
    expect(shown(all, 'upcoming', now).map((x) => x.id)).toEqual(['e1']);
    expect(shown(all, 'past', now).map((x) => x.id)).toEqual(['p']);
    expect(shown(all, 'all', now)).toHaveLength(3);
  });
});

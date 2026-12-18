import { describe, expect, it } from 'vitest';
import { blocker, certState, chipText, daysTo } from '../src/certs.js';
import { roster, runs, why } from '../src/api.js';
import { FIX, NOW } from './mock.js';

describe('cert expiry', () => {
  it('red when past, amber inside 30 days, fine after', () => {
    expect(certState('2026-12-07', NOW)).toBe('expired');
    expect(certState(NOW, NOW)).toBe('soon');
    expect(certState('2027-01-07', NOW)).toBe('soon'); // day 30
    expect(certState('2027-01-08', NOW)).toBe('ok'); // day 31
    expect(certState('', NOW)).toBe('none');
    expect(daysTo('2027-03-01', '2027-02-28')).toBe(1);
  });
  it('chip text says how long', () => {
    expect(chipText('CPR', '2026-12-05', NOW)).toBe('CPR: expired 3 days ago');
    expect(chipText('CPR', '2026-12-09', NOW)).toBe('CPR: 1 day left');
    expect(chipText('CPR', NOW, NOW)).toBe('CPR: expires today');
    expect(chipText('CPR', '2027-06-01', NOW)).toBe('CPR: to 2027-06-01');
  });
  it('a cert expiring on or before the run day blocks that run only', () => {
    const m = { certs: [{ kind: 'cpr', expires: '2026-12-20' }] };
    expect(blocker(m, '2026-12-19')).toBeNull();
    expect(blocker(m, '2026-12-20')).toMatchObject({ kind: 'cpr' });
    expect(blocker({ certs: [{ kind: 'bg', expires: '' }] }, '2026-12-19')).toMatchObject({ kind: 'bg' });
  });
});

describe('crew data', () => {
  it('cleans the roster: junk ids dropped, names sorted, tier labels and roles default', () => {
    const r = roster(FIX().roster);
    expect(r.members.map((m) => m.name)).toEqual(['Ash Vale', 'Bo Reed', 'Cy Moss']);
    expect(r.tiers).toEqual({ adult: 'Adult', junior: 'Junior crew' });
    expect(r.kinds.map((k) => k.value)).toEqual(['background', 'cpr']);
    expect(roster({}).roles).toEqual(['lead', 'crew']);
  });
  it('sorts runs by day and reads min adults', () => {
    const r = runs(FIX().runs);
    expect(r.map((x) => x.id)).toEqual(['n1', 'n2']);
    expect(r[0].min).toBe(2);
  });
  it('a 409 shows the server reason', () => {
    expect(why({ kind: 'http', status: 409, body: { why: 'CPR expires before this run.' } })).toBe('CPR expires before this run.');
  });
});

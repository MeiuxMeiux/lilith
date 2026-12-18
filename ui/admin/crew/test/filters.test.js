// BURN-DOUBLE-A2-05: search, tier and certificate filters (expiry-day boundary), one-tap
// Renew, the CSV, and short-staffed runs first.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, fire, mount, q, qa } from './helpers.js';
import { roster, runs } from '../src/api.js';
import { csvText, missing, options, order, pickCerts, ready, short } from '../src/filters.js';
import { FIX, NOW } from './mock.js';

afterEach(() => cleanup());
const ids = (el) => qa(el, '[data-member]').map((n) => n.dataset.member);
const field = (el, f) => q(el, `[data-field="${f}"]`);
const one = (expires) => roster({ kinds: [{ kind: 'cpr', label: 'CPR' }], members: [{ id: 'a', name: 'A', certs: [{ id: 'c', kind: 'cpr', expires }] }] });

describe('crew filters', () => {
  it('expiry day: the last day is "within 30 days", the day after is expired', () => {
    const hit = (expires) => options(one(expires).members, one(expires), NOW).filter((o) => o.badge === '1').map((o) => o.value);
    expect(hit('2026-12-07')).toEqual(['expired']);
    expect(hit(NOW)).toEqual(['soon']);
    expect(hit('2027-01-07')).toEqual(['soon']); // day 30
    expect(hit('2027-01-08')).toEqual([]); // day 31
    expect(hit('')).toEqual(['missing']); // on file without a date
  });

  it('missing names the kinds; picked states add up', () => {
    const st = roster(FIX().roster);
    expect(missing(st.members.find((m) => m.id === 'm3'), st.kinds).map((k) => k.value)).toEqual(['background']);
    expect(pickCerts(st.members, st, NOW, ['expired', 'soon']).map((m) => m.id)).toEqual(['m3', 'm1']);
    expect(pickCerts(st.members, st, NOW, [])).toHaveLength(3);
  });

  it('search, tier and certificate chips narrow the roster; badges follow the search', async () => {
    const { el } = await mount();
    const badges = () => field(el, 'certs').options.map((o) => `${o.value}:${o.badge}`);
    expect(badges()).toEqual(['expired:1', 'soon:1', 'missing:2']);
    expect(q(el, '[data-member="m3"] [data-missing]').textContent).toBe('Not on file: Background check');
    await fire(field(el, 'certs'), { value: ['missing'] });
    expect(ids(el)).toEqual(['m3', 'm2']);
    await fire(field(el, 'show-tier'), { value: 'junior' });
    expect(ids(el)).toEqual(['m2']);
    expect(badges()).toEqual(['expired:0', 'soon:0', 'missing:1']);
    await fire(field(el, 'show-tier'), { value: '' });
    await fire(field(el, 'certs'), { value: [] });
    await fire(field(el, 'q'), { value: 'reed 0101' });
    expect(ids(el)).toEqual(['m1']);
    await fire(field(el, 'q'), { value: 'zed' });
    expect(q(el, '[data-empty]').textContent).toBe('No member matches.');
    expect(q(el, '[data-act="csv"]')).toBeNull();
  });

  it('Renew fills in the kind, never a date, and shows only where it is due', async () => {
    const { el, s } = await mount();
    expect(qa(el, '[data-act="renew"]').map((n) => `${n.closest('[data-member]').dataset.member}:${n.dataset.kind}`)).toEqual(['m3:cpr', 'm1:cpr']);
    expect(q(el, '[data-member="m3"] [data-act="renew"]').textContent).toBe('Renew CPR / first aid for Ash Vale');
    await act(el, 'renew', '[data-member="m3"]');
    expect(field(el, 'kind').value).toBe('cpr');
    expect(field(el, 'expires').value).toBe('');
    await act(el, 'save-cert', '[data-member="m3"]');
    expect(q(el, '[data-result]').textContent).toBe('Pick the expiry day.');
    await fire(field(el, 'expires'), { value: '2027-12-01' });
    await act(el, 'save-cert', '[data-member="m3"]');
    expect(s.calls.find((x) => x.method === 'POST')).toMatchObject({ path: '/p/crew/api/members/m3/certs', body: { kind: 'cpr', expires: '2027-12-01' } });
  });

  it('CSV of what is shown: dates and missing kinds, no phone, formulas defused', async () => {
    const { el } = await mount();
    await fire(field(el, 'q'), { value: 'ash' });
    const text = decodeURIComponent(q(el, '[data-act="csv"]').getAttribute('href').split(',').slice(1).join(','));
    expect(text).toBe('"Member","Tier","Certificate","Expires","Status"\n"Ash Vale","Adult","CPR / first aid","2026-12-01","expired"\n"Ash Vale","Adult","Background check","","not on file"\n');
    const evil = roster({ members: [{ id: 'x', name: '=HYPERLINK("x")', phone: '555-0199' }] });
    const out = csvText(evil.members, evil, NOW);
    expect(out).toContain(`"'=HYPERLINK(""x"")","Adult","","","no certificates"`);
    expect(out).not.toContain('555');
  });
});

describe('short-staffed runs', () => {
  const st = (list) => ({ ...roster(FIX().roster), runs: runs({ runs: list }) });
  const two = [{ member: 'm1', role: 'lead' }, { member: 'm3', role: 'crew' }];

  it('trusts the server count; without one an adult whose certificate ends by the run day does not count', () => {
    const a = st([{ id: 'r', day: '2026-12-20', min_adults: 1, crew: two }]);
    expect(ready(a.runs[0], a)).toBe(0); // m1 ends that very day, m3 already ended
    const b = st([{ id: 'r', day: '2026-12-19', min_adults: 1, crew: two }]);
    expect([ready(b.runs[0], b), short(b.runs[0], b)]).toEqual([1, false]);
    const c = st([{ id: 'r', day: '2026-12-19', min_adults: 2, fit_adults: 2, crew: two }]);
    expect(short(c.runs[0], c)).toBe(false);
  });

  it('puts short runs first and can show only those', () => {
    const v = st([
      { id: 'full', day: '2026-12-10', min_adults: 1, fit_adults: 1, crew: [] },
      { id: 'late', day: '2026-12-30', min_adults: 2, fit_adults: 0, crew: [] },
      { id: 'soon', day: '2026-12-12', min_adults: 2, fit_adults: 1, crew: [] },
    ]);
    expect(order(v).map((r) => r.id)).toEqual(['soon', 'late', 'full']);
    expect(order(v, true).map((r) => r.id)).toEqual(['soon', 'late']);
  });

  it('the panel filters with a count and says who is assigned but not counted', async () => {
    const data = FIX();
    Object.assign(data.runs.runs[0], { fit_adults: 2 }); // n2 is covered
    Object.assign(data.runs.runs[1], { fit_adults: 0 }); // n1: m1 assigned, not fit
    const { el } = await mount({ data });
    await fire(field(el, 'view'), { value: 'runs' });
    expect(field(el, 'need').options[0].badge).toBe('1');
    expect(q(el, '[data-run="n1"] [data-unfit]').textContent).toBe('1 assigned but not counted: certificates do not cover this day.');
    await fire(field(el, 'need'), { value: ['short'] });
    expect(qa(el, '[data-run]').map((n) => n.dataset.run)).toEqual(['n1']);
  });
});

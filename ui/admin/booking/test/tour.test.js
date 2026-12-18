import { afterEach, describe, expect, it } from 'vitest';
import { apply, model } from '../src/cal.js';
import { choices, stopText, stops, zoneWord } from '../src/tour.js';
import { act, change, mount, q, qa, text } from './helpers.js';
import { S } from './mock.js';

afterEach(() => document.body.replaceChildren());

// DS-109/110: tour stops are edited in Availability, never wiping blackouts.
describe('tour stops', () => {
  it('parse, drop bad stops, sort, and write back', () => {
    const t = '2027-01-15..2027-01-20=America/Chicago, nonsense, 2027-01-08..2027-01-12=America/Denver, 2027-02-01=Mars/Olympus, 2027-03-02..2027-03-01=UTC';
    const ss = stops(t);
    expect(ss.map((s) => s.zone)).toEqual(['America/Denver', 'America/Chicago']);
    expect(stopText(ss)).toBe('2027-01-08..2027-01-12=America/Denver, 2027-01-15..2027-01-20=America/Chicago');
    expect(stopText(stops('2027-04-01=UTC'))).toBe('2027-04-01=UTC');
  });
  it('zone choices: owner first, offered, then used; unknown dropped; plain words', () => {
    expect(choices('America/Chicago', 'America/Denver, Bad/Zone, America/Chicago', stops('2027-01-08=America/Los_Angeles')))
      .toEqual(['America/Chicago', 'America/Denver', 'America/Los_Angeles']);
    expect(zoneWord('America/Denver')).toBe('Mountain time');
  });
  it('model and apply carry the tour and keep blackouts and other keys', () => {
    const v = { tz: 'America/Chicago', requests: { enabled: true, zones: 'America/Denver', blackouts: '2027-01-01', tour: '2027-01-08..2027-01-12=America/Denver' } };
    const m = model(v);
    expect(m.zones).toEqual(['America/Chicago', 'America/Denver']);
    m.tour = [];
    const out = apply(v, m);
    expect(out.requests).toMatchObject({ tour: '', blackouts: '2027-01-01', zones: 'America/Denver' });
  });
  it('the panel adds and removes a stop, then saves it', async () => {
    const { el, s } = await mount();
    await change(q(el, 'li-segmented[data-view]'), { value: 'availability' });
    expect(text(el, '[data-tour]')).toContain('No tour stops.');
    await act(el, 'add-stop');
    expect(text(el, '[data-stop-err]')).toBe('Pick the first day of the stop.');
    await change(q(el, 'li-date[data-field="stop-from"]'), { value: '2027-01-08' });
    await change(q(el, 'li-date[data-field="stop-to"]'), { value: '2027-01-12' });
    await act(el, 'add-stop');
    await change(q(el, 'li-date[data-field="stop-from"]'), { value: '2027-02-01' });
    await act(el, 'add-stop');
    expect(qa(el, '[data-stop]').map((n) => n.dataset.stop)).toEqual(['2027-01-08', '2027-02-01']);
    q(el, '[data-stop="2027-02-01"] li-button').click();
    await act(el, 'save');
    expect(s.last(S).settings.requests.tour).toBe('2027-01-08..2027-01-12=UTC');
  });
});

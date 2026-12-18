// Venue zone chips (DS-109, happy-dom): plain-words names, tour stop on date pick, a chip
// picked by hand wins, one zone shows no chips, the note names the zone.
import { beforeEach, describe, expect, it } from 'vitest';
import { stopOn, word, zones } from '../booking-zone.js';

const PAGE = {
  tz: 'America/Chicago',
  zones: ['America/Chicago', 'America/Denver'],
  tour: [{ from: '2027-03-01', to: '2027-03-05', zone: 'America/Denver' }],
};
let form, z;
const chips = () => [...form.querySelectorAll('.li-book-zones .li-book-chip')];
const checked = () => chips().filter((b) => b.getAttribute('aria-checked') === 'true').map((b) => b.value);
beforeEach(() => {
  document.body.innerHTML = '<form class="li-book"><p class="li-book-tz" data-tz>Times are local to the event.</p></form>';
  form = document.querySelector('form');
  z = zones(form);
});

describe('booking zone', () => {
  it('names zones in plain words and finds the tour stop', () => {
    expect(word('America/Chicago', 'en-US')).toBe('Central time');
    expect(word('Nope/Zone', 'en-US')).toBe('Nope/Zone');
    expect(word('UTC', 'en-US')).toBe('UTC'); // browsers say GMT / GMT+00:00: no name
    expect(word('Etc/GMT+5', 'en-US')).toBe('Etc/GMT+5');
    expect(stopOn(PAGE.tour, '2027-03-05')).toBe('America/Denver');
    expect(stopOn(PAGE.tour, '2027-03-06')).toBeUndefined();
  });

  it('shows radio chips, defaults to the owner zone and notes it', () => {
    z.load(PAGE.tz, PAGE);
    expect(chips().map((b) => b.getAttribute('role'))).toEqual(['radio', 'radio']);
    expect(form.querySelector('.li-book-zones').hidden).toBe(false);
    expect(z.value()).toBe('America/Chicago');
    expect(form.elements.namedItem('zone').type).toBe('hidden');
    expect(form.querySelector('[data-tz]').textContent).toMatch(/\(.+\)\.$/);
  });

  it('follows the tour stop on date pick until a chip is picked by hand', () => {
    z.load(PAGE.tz, PAGE);
    z.date('2027-03-02');
    expect(z.value()).toBe('America/Denver');
    expect(checked()).toEqual(['America/Denver']);
    z.date('2027-03-09');
    expect(z.value()).toBe('America/Chicago');
    chips()[1].click();
    z.date('2027-03-09');
    expect(z.value()).toBe('America/Denver');
  });

  it('hides the chips when only one zone is offered', () => {
    z.load('UTC', { zones: ['UTC'], tour: [] });
    expect(form.querySelector('.li-book-zones').hidden).toBe(true);
    expect(z.value()).toBe('UTC');
  });
});

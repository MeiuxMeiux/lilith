// The shortest booking: the Availability number survives a save, and a too-short refusal
// offers the override in its own words.
import { expect, it } from 'vitest';
import { apply, model } from '../src/cal.js';
import { clash } from '../src/api.js';
import { asks, CLASH, clashText, OVERRIDES, SHORT } from '../src/words.js';

it('min_hours round-trips and a missing key is no minimum', () => {
  expect(model({ requests: { min_hours: 4 } }).min_hours).toBe(4);
  expect(model({}).min_hours).toBe(0);
  expect(apply({}, { ...model({}), min_hours: 5 }).requests.min_hours).toBe(5);
});

it('too short is an override case with its own sentence', () => {
  const e = (status, error) => ({ status, body: { error } });
  expect(clash(e(422, 'intake.too_short'))).toBe(true);
  expect(clash(e(422, 'intake.invalid'))).toBe(false);
  expect(clashText(e(422, 'intake.too_short'))).toBe(SHORT);
  expect(clashText(e(409, 'intake.taken'))).toBe(CLASH);
  const label = (x) => OVERRIDES.find((o) => o.kind === asks(x)).label;
  expect(label(e(422, 'intake.too_short'))).toMatch(/minimum/);
  expect(label(e(409, 'intake.taken'))).toMatch(/Two bookings/);
});

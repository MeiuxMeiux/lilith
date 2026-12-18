import { describe, it, expect } from 'vitest';
import { say, WORDS } from '../report-words.js';

describe('report words for SEC-T1/T2T3 codes', () => {
  it('too_big_pixels (422) reads as an over-large image', () => {
    expect(say(422, 'too_big_pixels')).toBe('That image is too large. Try a smaller screenshot.');
  });
  it('busy (503) reads as busy, by code or by status alone', () => {
    expect(say(503, 'busy')).toBe("We're busy. Try again in a moment.");
    expect(say(503)).toBe(WORDS.busy);
  });
});

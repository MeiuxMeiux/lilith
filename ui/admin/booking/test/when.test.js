import { describe, expect, it } from 'vitest';
import { when } from '../src/mail.js';

// DS-109: an admin request row names the venue zone with the time.
describe('when', () => {
  const at = Date.UTC(2026, 11, 11, 3, 0); // 8:00 PM in Denver on 10 December
  it('reads the time in the venue zone and names the zone', () => {
    expect(when(at, 'America/Denver')).toBe('8:00 PM Mountain time');
    expect(when(at, 'America/New_York')).toBe('10:00 PM Eastern time');
  });
  it('a bad zone gives nothing rather than a wrong time', () => {
    expect(when(at, 'Mars/Olympus')).toBe('');
  });
});

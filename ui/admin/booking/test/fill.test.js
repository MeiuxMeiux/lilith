import { describe, expect, it } from 'vitest';
import { DEFAULTS, fill, flat, model, words } from '../src/fill.js';
import { template } from '../src/mail.js';

const R = { name: 'Ada Lane', start_ms: Date.parse('2027-03-13T02:00:00Z'), tz: 'America/Denver', details: { venue: 'The Vault' } };

describe('mail words (DS-111)', () => {
  it('fills every known fill-in and leaves an unknown word as written', () => {
    const t = fill('{first} {date} {time} {zone} {hold_days} {venue} {nope}', { first: 'Ada', date: 'D', time: 'T', zone: 'Z', hold_days: 3, venue: 'V' });
    expect(t).toBe('Ada D T Z 3 V {nope}');
  });

  it('defaults stay the plain words when nothing is saved', () => {
    const t = template('accept', R);
    expect(t.subject).toBe('Confirmed: Friday, 12 March 2027');
    expect(t.text).toBe('Hi Ada,\n\nGood news: Friday, 12 March 2027 is booked for you. I will be in touch with the details.\n\nThanks,\n');
    expect(template('hold', R, { hold_days: 9 }).text).toContain('for 9 days');
  });

  it('saved words win, filled in the venue zone; empty saved = default', () => {
    const saved = { accept_subject: 'Locked in: {date} at {venue}', accept_text: 'Yo {first}, {time} ({zone}).', hold_subject: '  ' };
    const t = template('accept', R, { words: saved });
    expect(t.subject).toBe('Locked in: Friday, 12 March 2027 at The Vault');
    expect(t.text).toMatch(/^Yo Ada, 7:00\sPM Mountain time \(America\/Denver\)\.$/);
    expect(template('hold', R, { words: saved }).subject).toBe('Holding Friday, 12 March 2027');
    expect(words('reply', saved)).toEqual(DEFAULTS.reply);
  });

  it('a bad saved value (not a string) falls back to the default', () => {
    expect(words('decline', { decline_subject: 42, decline_text: null })).toEqual(DEFAULTS.decline);
  });

  it('saving stores defaults and blanks as empty, edits as written, capped', () => {
    const m = model({});
    m.cancel.subject = 'Off: {date}';
    m.decline.text = 'x'.repeat(5000);
    m.hold.text = '   ';
    const out = flat(m);
    expect(Object.keys(out)).toHaveLength(8);
    expect(out.accept_subject).toBe('');
    expect(out.cancel_subject).toBe('Off: {date}');
    expect(out.decline_text).toHaveLength(4000);
    expect(out.hold_text).toBe('');
    expect(model(out).cancel.subject).toBe('Off: {date}');
  });
});

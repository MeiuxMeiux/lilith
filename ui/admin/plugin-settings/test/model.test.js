// Pure-model tests: schema -> fields, validation, export/import never carrying secrets.
import { describe, expect, it } from 'vitest';
import events from './fixtures/events.schema.json';
import guests from './fixtures/guests.schema.json';
import { defaults, fields, secretPaths } from '../src/schema.js';
import { coerce, validate, validateAll } from '../src/validate.js';
import { clean, exportSettings, importSettings, setAt } from '../src/transfer.js';

const ev = fields(events);
const gu = fields(guests);
const by = (fs, path) => fs.flatMap((f) => [f, ...(f.children ?? [])]).find((f) => f.path === path);

describe('schema subset', () => {
  it('maps every supported kind, one object level, and marks secrets and the rest', () => {
    expect(ev.map((f) => f.kind)).toEqual(['string', 'integer', 'string', 'boolean', 'enum', 'multi', 'secret']);
    expect(gu.map((f) => f.kind)).toEqual(['string', 'string', 'number', 'object', 'unsupported']);
    expect(by(gu, 'mail.hours_before')).toMatchObject({ kind: 'integer', min: 1, max: 72, label: 'Hours before' });
    expect(secretPaths(ev)).toEqual(['ticketing_key']);
    expect(secretPaths(gu)).toEqual(['mail.smtp_password']);
    expect(by(ev, 'ticketing_key').secret).toBe('nocturne-ticketing');
    expect(() => fields({ type: 'array' })).toThrow(/object/);
  });

  it('defaults skip secrets and fill booleans and multi', () => {
    expect(defaults(ev)).toEqual({ venue: 'Nocturne Hall', capacity: 200, waitlist: true, theme: 'midnight', days: [] });
    expect(defaults(gu)).toEqual({ greeting: 'Welcome in', plus_ones: 1, mail: { enabled: false, hours_before: 24 } });
  });
});

describe('validation', () => {
  it('checks required, bounds, length, pattern, format, enum and multi', () => {
    const e = validateAll(ev, { venue: 'N', capacity: 0.5, doors: '7pm', theme: 'noon', days: ['fri', 'mon'] });
    expect(e).toEqual({
      venue: 'Use at least 2 characters.',
      capacity: 'Enter a whole number.',
      doors: 'Enter a time as HH:MM.',
      theme: 'Choose one of the listed options.',
      days: 'Choose only listed options.',
    });
    expect(validateAll(ev, {})).toMatchObject({ venue: 'This setting is required.', capacity: 'This setting is required.' });
    expect(validate(by(gu, 'greeting'), 'hello')).toMatch(/expected form/);
    expect(validate(by(gu, 'reply_to'), 'door@nocturne.example')).toBe('');
    expect(validateAll(gu, { mail: { hours_before: 99 } })).toEqual({ 'mail.hours_before': 'Use 72 or less.' });
    expect(coerce(by(ev, 'capacity'), '12')).toBe(12);
    expect(coerce(by(ev, 'capacity'), '')).toBeUndefined();
    expect(validate(by(ev, 'capacity'), coerce(by(ev, 'capacity'), 'abc'))).toBe('Enter a number.');
  });
});

describe('export / import', () => {
  const vals = { venue: 'Nocturne Hall', capacity: 200, ticketing_key: 'LEAKED-VALUE', stray: 1 };

  it('export holds no secret value and no unknown key', () => {
    const text = exportSettings('nocturne-events', ev, vals);
    expect(text).not.toMatch(/LEAKED|ticketing_key|stray/);
    expect(JSON.parse(text)).toEqual({ plugin: 'nocturne-events', settings: { venue: 'Nocturne Hall', capacity: 200 } });
    const g = exportSettings('nocturne-guests', gu, { mail: { enabled: true, smtp_password: 'LEAKED-VALUE' } });
    expect(JSON.parse(g).settings).toEqual({ mail: { enabled: true } });
  });

  it('import ignores secret and unknown keys and refuses another plugin', () => {
    const file = JSON.stringify({ plugin: 'nocturne-events', settings: { capacity: 300, ticketing_key: 'x', stray: 2 } });
    const r = importSettings('nocturne-events', ev, vals, file);
    expect(r.values).toEqual({ venue: 'Nocturne Hall', capacity: 300 });
    expect(r.ignored).toEqual(['ticketing_key', 'stray']);
    const n = importSettings('nocturne-guests', gu, {}, JSON.stringify({ mail: { hours_before: 6, smtp_password: 'x' } }));
    expect(n).toEqual({ values: { mail: { hours_before: 6 } }, ignored: ['mail.smtp_password'] });
    expect(() => importSettings('nocturne-guests', gu, {}, file)).toThrow(/not "nocturne-guests"/);
    expect(() => importSettings('nocturne-guests', gu, {}, 'nope')).toThrow(/not valid JSON/);
  });

  it('clean and setAt keep the save body free of secrets', () => {
    expect(clean(gu, setAt({}, 'mail.smtp_password', 'x'))).toEqual({ mail: {} });
    expect(setAt({ mail: { enabled: true } }, 'mail.hours_before', 4)).toEqual({ mail: { enabled: true, hours_before: 4 } });
    expect(setAt({ capacity: 3 }, 'capacity', undefined)).toEqual({});
  });
});

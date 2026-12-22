import { afterEach, describe, expect, it, vi } from 'vitest';
import { epoch } from '../../events/src/zone.js';
import { body, form } from '../src/fix.js';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { B } from './mock.js';

afterEach(() => (document.body.replaceChildren(), vi.restoreAllMocks()));

const NY = 'America/New_York';
const ids = (el) => qa(el, '[data-request]').map((n) => n.dataset.request);
const fix = (el, id) => act(el, 'fix', `[data-request="${id}"]`);
const pickDate = (el, v) => change(q(el, 'li-date[data-field="date"]'), { value: v });

describe('booking corrections: wall time in the venue zone', () => {
  const r = { start_ms: epoch('2027-03-13', '21:00', NY), end_ms: epoch('2027-03-14', '01:00', NY), tz: NY, details: { venue: 'The Vault', message: 'hi' } };

  it('opens on the venue wall clock, an end after midnight included', () => {
    expect(form(r)).toEqual({ date: '2027-03-13', start: '21:00', end: '01:00', venue: 'The Vault', city: '', note: '' });
    expect(r.start_ms).toBe(Date.UTC(2027, 2, 14, 2, 0)); // EST, UTC-5
  });

  it('moving onto the DST night keeps 21:00 local; the end rolls to the next day', () => {
    const b = body(r, { ...form(r), date: '2027-03-14', city: 'Leeds', note: 'moved' });
    expect(b.start_ms).toBe(Date.UTC(2027, 2, 15, 1, 0)); // EDT, UTC-4
    expect(b.end_ms).toBe(Date.UTC(2027, 2, 15, 5, 0));
    // an end inside the spring-forward gap (02:30 on 14 March) lands on 03:30 EDT
    expect(body(r, { ...form(r), end: '02:30' }).end_ms).toBe(Date.UTC(2027, 2, 14, 7, 30));
    expect(b.details).toEqual({ venue: 'The Vault', city: 'Leeds', message: 'hi' });
    expect(b.note).toBe('moved');
    expect(b.override).toBeUndefined();
    expect(() => body(r, { ...form(r), date: '' })).toThrow('Pick a date');
  });
});

describe('li-booking Change details', () => {
  it('moves a booking to another night and back with Undo, never a duplicate card', async () => {
    const { el, s } = await mount();
    await fix(el, 'r1');
    expect(q(el, 'li-time[data-field="start"]').value).toBe(form(s.requests[0]).start);
    await pickDate(el, '2031-01-10');
    await type(el, 'note', 'Venue asked');
    await act(el, 'save-fix');
    const sent = s.last(`${B}/r1/correct`);
    expect(sent.note).toBe('Venue asked');
    expect(form({ ...s.requests[0], start_ms: sent.start_ms }).date).toBe('2031-01-10');
    expect(ids(el)).toEqual(['r2', 'c1']);
    expect(text(el, '[data-undo]')).toContain('No mail went out');
    expect(q(el, '[data-undo] li-button[data-act="reply-fix"]')).not.toBeNull();
    await act(el, 'undo', '[data-undo]');
    expect(s.last(`${B}/c1/undo-change`)).toEqual({});
    expect(ids(el)).toEqual(['r1', 'r2']);
    expect(q(el, '[data-undo] li-button[data-act="undo"]')).toBeNull();
  });

  it('a booked night answers 409: the override switch appears and the resend carries it', async () => {
    const { el, s } = await mount({ clash: true });
    await fix(el, 'r2');
    await pickDate(el, '2031-01-10');
    await act(el, 'save-fix');
    expect(text(el, '[data-fix-err]')).toMatch(/already booked/);
    expect(q(el, '[data-fix] li-button[data-act="save-fix"]').disabled).toBe(true);
    await change(q(el, '[data-fix] li-switch[data-field="override"]'), { checked: true });
    await act(el, 'save-fix');
    expect(s.last(`${B}/r2/correct`).override).toBe(true);
    expect(ids(el)).toContain('c1');
  });

  it('Undo is refused in plain words when the old dates were booked meanwhile', async () => {
    const { el } = await mount({ undoTaken: true });
    await fix(el, 'r1');
    await pickDate(el, '2031-01-10');
    await act(el, 'save-fix');
    await act(el, 'undo', '[data-undo]');
    expect(text(el, '[data-undo]')).toMatch(/old dates are booked by someone else now, so nothing changed/);
    expect(ids(el)).toContain('c1');
  });

  it('Undo after 15 minutes says it closed; a server refusal says the same', async () => {
    const { el } = await mount();
    await fix(el, 'r1');
    await pickDate(el, '2031-01-10');
    await act(el, 'save-fix');
    const now = Date.now();
    vi.spyOn(Date, 'now').mockReturnValue(now + 16 * 60 * 1000);
    await act(el, 'undo', '[data-undo]');
    expect(text(el, '[data-undo]')).toMatch(/Undo closed/);
    vi.restoreAllMocks();
    document.body.replaceChildren();
    const b = await mount({ undoGone: true });
    await fix(b.el, 'r1');
    await pickDate(b.el, '2031-01-10');
    await act(b.el, 'save-fix');
    await act(b.el, 'undo', '[data-undo]');
    expect(text(b.el, '[data-undo]')).toMatch(/Undo closed/);
  });

  it('only new, held and accepted requests offer Change details; 403 says so', async () => {
    const { el } = await mount({ readOnly: true });
    expect(q(el, '[data-request="r1"] li-button[data-act="fix"]')).not.toBeNull();
    await fix(el, 'r1');
    await pickDate(el, '2031-01-10');
    await act(el, 'save-fix');
    expect(text(el, '[data-fix-err]')).toContain('needs intake.manage');
    expect(ids(el)).toContain('r1');
  });
});

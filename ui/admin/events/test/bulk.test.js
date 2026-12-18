// Events at scale: search, sort, bulk moves (one full row at a time) and CSV.
import { describe, expect, it } from 'vitest';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { B, NOW, SOON } from './mock.js';
import { apply, csvText, find, order } from '../src/bulk.js';
import { event } from '../src/api.js';

const ids = (el) => qa(el, '[data-event]').map((r) => r.dataset.event);
const pick = (el, id) => change(q(el, `[data-event="${id}"] li-check[data-pick]`), { checked: true });
const PRIV = { id: 'e4', title: 'Nocturne Wedding', kind: 'private', starts_at: NOW + 5 * 864e5, tz: 'UTC', city: 'York', status: 'draft', public: false, notes_private: '=HYPERLINK("x")', ticket_url: '', flyer_media_id: '', venue_id: null, ends_at: null };

describe('events search, sort and CSV (pure)', () => {
  const rows = [event(SOON), event(PRIV), event({ ...SOON, id: 'a', title: 'Árbol Night', city: 'Bilbao', starts_at: NOW + 1 })];
  it('search covers title, venue name and city, ignoring case and accents', () => {
    const place = (e) => (e.venue_id === 'v1' ? 'The Vault' : '');
    expect(find(rows, 'vault', place).map((e) => e.id)).toEqual(['e1', 'a']);
    expect(find(rows, 'arbol bilbao').map((e) => e.id)).toEqual(['a']);
    expect(find(rows, 'york').map((e) => e.id)).toEqual(['e4']);
    expect(find(rows, '  ')).toBe(rows);
  });
  it('sorts by date or by title', () => {
    expect(order(rows, 'date').map((e) => e.id)).toEqual(['a', 'e1', 'e4']);
    expect(order(rows, 'title').map((e) => e.title)).toEqual(['Árbol Night', 'Nocturne Fridays', 'Nocturne Wedding']);
  });
  it('announce never makes a private event public; other moves keep every field', () => {
    expect(apply(PRIV, 'announce')).toBeNull();
    expect(apply(PRIV, 'cancel')).toEqual({ ...event(PRIV), status: 'cancelled' });
    expect(apply(SOON, 'hide')).toEqual({ ...event(SOON), public: false });
    expect(apply(SOON, 'nonsense')).toBeNull();
  });
  it('CSV leaves private notes out unless asked, and defuses formula cells', () => {
    const off = csvText([event(PRIV)]);
    expect(off).not.toContain('HYPERLINK');
    expect(off.split('\n')[0]).not.toContain('private_notes');
    const on = csvText([event(PRIV)], () => '', true);
    expect(on).toContain(`"'=HYPERLINK(""x"")"`);
  });
});

describe('li-events bulk', () => {
  it('search narrows the list with a count, and an empty search offers Clear search', async () => {
    const { el } = await mount();
    await type(el, 'search', 'warehouse');
    expect(ids(el)).toEqual(['e2']);
    expect(text(el, '[data-count]')).toBe('1 of 3 events');
    await type(el, 'search', 'zzz');
    expect(text(el, '[data-empty]')).toBe('No events match that search.');
    await act(el, 'clear-search');
    expect(ids(el)).toEqual(['e1', 'e2']);
  });

  it('announce confirms with the titles, then sends the full row', async () => {
    const { el, s } = await mount();
    expect(q(el, 'li-button[data-act="bulk-announce"]').disabled).toBe(true); // nothing ticked
    await pick(el, 'e2');
    expect(text(el, '[data-picked]')).toBe('1 event selected');
    await act(el, 'bulk-announce');
    expect(text(el, '[data-bulk-titles]')).toBe('Nocturne Warehouse');
    expect(text(el, '[data-bulk-confirm] p')).toBe('Announce: 1 event. No mail is sent.');
    await act(el, 'bulk-go');
    expect(s.last(`${B}/events/e2`)).toEqual({ title: 'Nocturne Warehouse', kind: 'gig', starts_at: s.events[1].starts_at, ends_at: null, tz: 'Europe/London', venue_id: null, city: 'Leeds', ticket_url: '', flyer_media_id: '', status: 'announced', public: true, notes_private: '' });
    expect(text(el, '[data-bulk-done]')).toBe('1 event announced.');
    expect(text(el, '[data-event="e2"] [data-chip]')).toBe('Announced');
    expect(q(el, '[data-event="e2"] li-check[data-pick]').checked).toBe(false);
  });

  it('a private event in the selection is named as skipped and never sent', async () => {
    const { el, s } = await mount({ extra: [PRIV] });
    await pick(el, 'e2');
    await pick(el, 'e4');
    await act(el, 'bulk-announce');
    expect(text(el, '[data-bulk-confirm] p')).toBe('Announce: 1 event. No mail is sent.');
    expect(text(el, '[data-bulk-titles] [data-skip]')).toBe('Nocturne Wedding (private, skipped)');
    await act(el, 'bulk-go');
    expect(s.calls.filter((c) => c.method === 'POST').map((c) => c.url)).toEqual([`${B}/events/e2`]);
    expect(text(el, '[data-bulk-done]')).toBe('1 event announced. Skipped Nocturne Wedding: private events are never announced in bulk.');
  });

  it('a selection of only private events cannot be announced', async () => {
    const { el } = await mount({ extra: [PRIV] });
    await pick(el, 'e4');
    await act(el, 'bulk-announce');
    expect(q(el, 'li-button[data-act="bulk-go"]').disabled).toBe(true);
  });

  it('a partial failure lists the failed title and still saves the rest', async () => {
    const { el, s } = await mount({ refuse: 'ticket_url must be https' });
    await change(q(el, 'li-segmented[data-filter]'), { value: 'all' });
    await change(q(el, 'li-check[data-all]'), { checked: true });
    await act(el, 'bulk-past');
    await act(el, 'bulk-go');
    const posts = s.calls.filter((c) => c.method === 'POST').map((c) => c.url);
    expect(posts).toEqual([`${B}/events/e3`, `${B}/events/e1`, `${B}/events/e2`]);
    expect(text(el, '[data-bulk-done]')).toBe('2 events marked past.');
    expect(text(el, '[data-bulk-failed]')).toMatch(/: The ticket link must start with https:\/\/\.$/);
  });

  it('a 403 on a bulk write stops the run and shows No access', async () => {
    const { el, s } = await mount({ refuse: 'denied' });
    await change(q(el, 'li-check[data-all]'), { checked: true });
    await act(el, 'bulk-hide');
    await act(el, 'bulk-go');
    expect(s.calls.filter((c) => c.method === 'POST')).toHaveLength(1);
    expect(text(el, '[data-denied]')).toMatch(/^No access/);
  });

  it('Export CSV links the rows shown, without notes until switched on', async () => {
    const { el } = await mount();
    const csv = () => decodeURIComponent(q(el, 'a[data-csv]').getAttribute('href').split(',').slice(1).join(','));
    expect(text(el, 'a[data-csv]')).toBe('Export CSV (2 rows)');
    expect(csv()).not.toContain('private_notes');
    await change(q(el, 'li-switch[data-notes]'), { checked: true });
    expect(csv().split('\n')[0]).toContain('private_notes');
  });
});

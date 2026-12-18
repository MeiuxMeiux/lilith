// Block model round trip (plugins/content/src/blocks shapes), blanks per kind, the alt
// check, and where a refusal is shown.
import { describe, expect, it } from 'vitest';
import { KINDS, blank, block, move, problems, rows } from '../src/blocks.js';
import { parseWhen, why } from '../src/words.js';
import { page } from '../src/api.js';

const STORED = [
  { kind: 'heading', level: 3, text: 'Hours' },
  { kind: 'rich_text', spans: [{ text: 'Open ', marks: [] }, { text: 'late', marks: ['bold', 'italic', 'underline', 'strike', 'code', { link: { href: '/hours' } }] }] },
  { kind: 'image', src: '/media/door.webp', alt: 'The front door at night' },
  { kind: 'list', ordered: true, items: ['Fri', 'Sat'] },
  { kind: 'cta', label: 'Visit', href: '/visit' },
  { kind: 'hero', title: 'Nocturne', text: 'After dark', cta: { label: 'Tickets', href: '/tickets' } },
  { kind: 'hero', title: 'Plain', text: '' },
  { kind: 'links', title: 'Find us', items: [{ label: 'Map', href: '/map', note: 'Ground floor' }, { label: 'Mail', href: '/contact' }] },
  { kind: 'links', items: [{ label: 'Only', href: '/only' }] },
  { kind: 'text_fx', text: 'Welcome', effect: 'type+dust', level: 2, seed: 7 },
  { kind: 'marquee', items: ['Birthdays', 'Prom'] },
  { kind: 'columns', columns: [[{ kind: 'heading', level: 2, text: 'kept' }]] },
];

describe('blocks', () => {
  it('stored -> rows -> stored is identical for every kind (kept kinds untouched)', () => {
    expect(rows(STORED).map(block)).toEqual(STORED);
  });

  it('every editable kind has a blank that round-trips to its own kind', () => {
    for (const k of Object.keys(KINDS)) expect(block(blank(k)).kind).toBe(k);
    expect(block(blank('hero'))).toEqual({ kind: 'hero', title: '', text: '' });
    expect(block(blank('text_fx'))).toEqual({ kind: 'text_fx', text: '', effect: 'type', level: 2 });
  });

  it('alt and src are required on images only', () => {
    const rs = rows([{ kind: 'image', src: '/a.webp', alt: '' }, { kind: 'heading', level: 2, text: '' }, { kind: 'image', src: '', alt: 'x' }]);
    expect(problems(rs).map((p) => p.index)).toEqual([0, 2]);
    expect(problems(rs)[0].reason).toMatch(/alt text/);
  });

  it('ribbon phrases: blank, too long, or too many block a save', () => {
    const ok = rows([{ kind: 'marquee', items: ['Prom', 'Weddings'] }]);
    expect(problems(ok)).toEqual([]);
    const rs = rows([{ kind: 'marquee', items: ['Prom', ' '] }, { kind: 'marquee', items: ['x'.repeat(81)] }, { kind: 'marquee', items: Array(17).fill('a') }]);
    expect(problems(rs).map((p) => p.index)).toEqual([0, 1, 2]);
    expect(problems(rs)[2].reason).toMatch(/at most 16/);
    expect(block(blank('marquee'))).toEqual({ kind: 'marquee', items: [''] });
  });

  it('move keeps edges', () => {
    expect(move([1, 2, 3], 0, -1)).toEqual([1, 2, 3]);
    expect(move([1, 2, 3], 1, 1)).toEqual([1, 3, 2]);
  });

  it('page() reads {node, rev, blocks}; ids become strings, unknown status -> draft', () => {
    expect(page({ node: { id: 7, slug: 'a', title: 'A', status: 'published', publish_at: 5 }, rev: 4, blocks: [1] })).toMatchObject({ id: '7', rev: 4, blocks: [1], status: 'published', publish_at: 5 });
    expect(page({ node: { id: 'x', status: 'weird' }, rev: 2, blocks: [] })).toMatchObject({ id: 'x', rev: 2, status: 'draft' });
  });
});

describe('quote_card', () => {
  const stored = { kind: 'quote_card', title: 'Charter', rate_cents: 15000, min_hours: 4, max_hours: 18, gratuity_bps: 2000, note: 'n' };
  it('shows dollars and percent, writes cents and bps back unchanged', () => {
    const r = rows([stored])[0];
    expect(r.f).toMatchObject({ rate: '150', min: '4', max: '18', pct: '20' });
    expect(block(r)).toEqual(stored);
  });
  it('edits convert dollars to cents and percent to bps; empty text is dropped', () => {
    const r = rows([stored])[0];
    Object.assign(r.f, { rate: '150.10', pct: '12.5', min: '5', title: ' ', note: '' });
    expect(block(r)).toEqual({ kind: 'quote_card', rate_cents: 15010, min_hours: 5, max_hours: 18, gratuity_bps: 1250 });
    r.f.rate = 'abc';
    expect(block(r).rate_cents).toBe(0);
  });
  it('a fresh price card is the charter default', () => {
    expect(block(blank('quote_card'))).toMatchObject({ rate_cents: 15000, min_hours: 4, max_hours: 12, gratuity_bps: 2000 });
  });
});

describe('words', () => {
  it('why: 409 stale vs bad_transition, 422 bad_block index -> block, else general, 403 denied', () => {
    expect(why({ kind: 'http', status: 409, body: { error: 'stale', current: 9 } }).at).toBe('stale');
    expect(why({ kind: 'http', status: 409, body: { error: 'bad_transition', from: 'archived', to: 'scheduled' } }).at).toBe('general');
    expect(why({ kind: 'http', status: 422, body: { error: 'bad_block', index: 2, reason: 'unrenderable' } })).toMatchObject({ at: 'block', index: 2, text: expect.stringMatching(/cannot render/) });
    expect(why({ kind: 'http', status: 422, body: { error: 'bad_block', reason: 'malformed' } }).at).toBe('general');
    expect(why({ kind: 'http', status: 422, body: { error: 'too_many_blocks' } }).text).toMatch(/200 blocks/);
    expect(why({ kind: 'http', status: 403 }).at).toBe('denied');
    expect(why({ kind: 'network', message: 'offline' })).toEqual({ at: 'general', text: 'offline' });
  });

  it('parseWhen: local YYYY-MM-DD HH:MM only, real dates only', () => {
    expect(parseWhen('2026-12-01 09:30')).toBe(new Date(2026, 11, 1, 9, 30).getTime());
    expect(parseWhen('2026-02-30 09:30')).toBeNull();
    expect(parseWhen('tomorrow')).toBeNull();
  });
});

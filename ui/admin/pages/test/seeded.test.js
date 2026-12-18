// DOGFOOD-16 / PAGES-KINDS: every editable kind is one the pages PUT accepts, the shapes the
// seed stores (plugins/content/src/portable/fixture.rs) round-trip and edit in place, and the
// raw fixture TOML kinds (text, entry, plan, form) get no form: the seed converts them and the
// PUT rejects them as malformed, so a stored page never holds one.
import { describe, expect, it } from 'vitest';
import { KINDS, block, rows } from '../src/blocks.js';

// Copied from the server: ContentBlock's serde tags (snake_case), the kinds PUT accepts.
// Source: plugins/content/src/blocks/mod.rs (enum ContentBlock), checked by
// apps/lilithd/src/wire/pages_blocks.rs (first_bad: unparsed kind -> 422 malformed).
const ACCEPTED = ['rich_text', 'heading', 'image', 'gallery', 'hero', 'cta', 'embed', 'code', 'quote', 'list', 'columns', 'plugin', 'text_fx', 'links', 'booking_form', 'quote_card', 'marquee'];

// The fixture TOML blocks as written (about, changelog, pricing, contact, home, features).
const RAW = [
  { kind: 'text', heading: 'Our story', body: 'A small team that likes quiet software.' },
  { kind: 'entry', heading: '1.1.0', body: 'Added gentle reminders.' },
  { kind: 'entry', heading: '1.0.0', body: 'First release.' },
  { kind: 'plan', heading: 'Free', body: 'Notes and tasks for one person.' },
  { kind: 'plan', heading: 'Plus', body: 'Sync across devices and shared spaces.', price: '$4', extra: { keep: [1, 2] } },
  { kind: 'form', heading: 'Write to us', body: 'Fields: name, message.' },
];

// What `seed` stores for the same fixtures (fixture.rs block mapping).
const SEEDED = [
  { kind: 'heading', level: 2, text: 'Our story' },
  { kind: 'rich_text', spans: [{ text: 'A small team that likes quiet software.' }] },
  { kind: 'heading', level: 2, text: '1.1.0' },
  { kind: 'rich_text', spans: [{ text: 'Added gentle reminders.' }] },
  { kind: 'hero', title: 'Focus after dark', text: 'Nocturne keeps your notes and tasks in one quiet place.' },
  { kind: 'heading', level: 2, text: 'Ready when you are' },
  { kind: 'rich_text', spans: [{ text: 'Start free, no card needed.' }] },
  { kind: 'cta', label: 'Start free', href: '/pricing' },
  { kind: 'heading', level: 2, text: 'Highlights' },
  { kind: 'list', ordered: false, items: ['Dim-friendly themes', 'Offline notes', 'Gentle reminders'] },
  { kind: 'links', title: 'Elsewhere', items: [
    { label: 'Community forum', href: 'https://forum.example.org/nocturne', note: 'Questions, tips and late-night setups.' },
    { label: 'Status page', href: 'https://status.example.net/' },
  ] },
];

const clone = (v) => JSON.parse(JSON.stringify(v));

describe('seeded blocks', () => {
  it('every editable kind is one the pages PUT accepts', () => {
    for (const k of Object.keys(KINDS)) expect(ACCEPTED).toContain(k);
    for (const k of ['text', 'entry', 'plan']) expect(KINDS).not.toHaveProperty(k);
  });

  it('stored seed shapes round-trip unchanged and each gets a form', () => {
    const rs = rows(clone(SEEDED));
    expect(rs.map(block)).toEqual(SEEDED);
    expect(rs.every((r) => r.f !== null)).toBe(true);
  });

  it('raw fixture kinds get no form and pass through untouched', () => {
    const rs = rows(clone(RAW));
    expect(rs.every((r) => r.f === null)).toBe(true);
    expect(rs.map(block)).toEqual(RAW);
  });

  it('the seeded About body edits in place: span text changes, no marks key appears', () => {
    const rs = rows(clone(SEEDED));
    rs[1].f.spans[0].text = 'We still like quiet software.';
    rs[3].f.spans[0].bold = true;
    const out = rs.map(block);
    expect(out[1]).toEqual({ kind: 'rich_text', spans: [{ text: 'We still like quiet software.' }] });
    expect(out[3]).toEqual({ kind: 'rich_text', spans: [{ text: 'Added gentle reminders.', marks: ['bold'] }] });
    expect(out.filter((_, i) => i !== 1 && i !== 3)).toEqual(SEEDED.filter((_, i) => i !== 1 && i !== 3));
  });
});

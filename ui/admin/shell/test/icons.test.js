// Admin icon set: one stroke style, data-only paths, every core and common plugin panel resolves.
import { describe, expect, it } from 'vitest';
import { ICONS, iconFor, iconWord, paths } from '../src/icons.js';

// Panel ids, labels and groups a typical product's nav lists (core panels + plugin panels).
const PANELS = [
  ['keys', 'Keys & budgets', 'Settings'], ['skins', 'Skins', 'Appearance'], ['fonts', 'Fonts', 'Appearance'],
  ['seasons', 'Seasons', 'Appearance'], ['plugins', 'Plugins', 'Settings'], ['plugin-settings', 'Plugin settings', 'Settings'],
  ['costs', 'Costs', 'Settings'], ['roles', 'Roles', 'Settings'], ['site', 'Site', 'Site'], ['onboarding', 'Get started', 'Home'],
  ['held', 'Held inbox', 'Moderation'], ['pages', 'Pages', 'Editorial'], ['readiness', 'Readiness', 'Home'], ['runs', 'Trips', 'Trips'],
  ['dayof', 'Day of', 'Trips'], ['reports', 'Reports', 'Trips'], ['household', 'Families', 'People'], ['waivers', 'Waivers', 'People'],
  ['roadmap', 'Ideas', 'Plugins'], ['curtain', 'Curtain', 'Plugins'], ['mail', 'Mail', 'Plugins'], ['commerce-counter', 'Orders', 'Plugins'],
  ['commerce-catalog', 'Catalog and stock', 'Plugins'], ['commerce-fulfilment', 'Fulfilment queue', 'Plugins'],
  ['commerce-finance', 'Payments and refunds', 'Plugins'], ['intake-booking', 'Booking', 'Plugins'], ['tickets', 'Tickets', 'Plugins'],
  ['backups', 'Backups', 'Plugins'], ['visits', 'Visits', 'Plugins'], ['crew', 'Crew', 'Plugins'], ['media', 'Media', 'Plugins'],
  ['account', 'Account', 'Settings'], ['notify', 'My notifications', 'Settings'],
];
const PATH = /^[MmLlHhVvCcSsQqTtAaZz0-9 .,-]+$/;

describe('admin icons', () => {
  it('every glyph is path data on the 24 grid (no markup, no urls)', () => {
    for (const [name, list] of Object.entries(ICONS)) {
      expect(list.length, name).toBeGreaterThan(0);
      for (const d of list) expect(d, name).toMatch(PATH);
    }
  });

  it('every listed panel and its group resolves to a known glyph', () => {
    for (const [id, label, group] of PANELS) {
      expect(ICONS[iconFor({ id, label, group })], id).toBeDefined();
      expect(ICONS[iconWord(group)], group).toBeDefined();
    }
  });

  it('distinct panels get distinct glyphs where it matters', () => {
    const of = (id, label) => iconFor({ id, label, group: 'Plugins' });
    expect(of('plugin-settings', 'Plugin settings')).toBe('sliders');
    expect(of('plugins', 'Plugins')).toBe('plug');
    expect(of('dayof', 'Day of')).toBe('sun');
    expect(of('runs', 'Trips')).toBe('bus');
    expect(of('commerce-finance', 'Payments and refunds')).toBe('card');
  });

  it('a manifest icon wins when known; an unknown one falls back to words, then nothing', () => {
    expect(iconFor({ id: 'mail', label: 'Mail', icon: 'star' })).toBe('star');
    expect(iconFor({ id: 'mail', label: 'Mail', icon: 'nope' })).toBe('mail');
    expect(iconFor({ id: 'zz', label: 'Qq', group: 'Xx' })).toBe('');
    expect(paths('')).toEqual([]);
    expect(paths('constructor')).toEqual([]);
    expect(iconWord('__proto__')).toBe('');
  });
});

// Pure helpers: to-do rules, focal -> object-position, variant choice, meta defaults.
import { describe, expect, it } from 'vitest';
import { best, meta, src } from '../src/api.js';
import { position, size, todo } from '../src/library.js';

describe('library helpers', () => {
  it('to-do: images need alt, every item needs a licence', () => {
    expect(todo({ kind: 'image', meta: { alt: ' ', licence: '' } })).toEqual(['alt', 'licence']);
    expect(todo({ kind: 'audio', meta: { alt: '', licence: 'owned' } })).toEqual([]);
  });
  it('focal point to object-position; sizes in words', () => {
    expect(position(0, 1)).toBe('0% 100%');
    expect([size(900), size(34000), size(1200000)]).toEqual(['900 B', '34 kB', '1.2 MB']);
  });
  it('best variant: widest non-WebP up to 1440, else orig; src is encoded', () => {
    const v = (name, mime, width) => ({ name, mime, width, height: 1 });
    expect(best([v('orig.jpg', 'image/jpeg', 3000), v('w1440.jpg', 'image/jpeg', 1440), v('w1440.webp', 'image/webp', 1440)])).toBe('w1440.jpg');
    expect(best([v('orig.png', 'image/png', 3000)])).toBe('orig.png');
    expect(src('a b', 'orig.jpg')).toBe('/p/media/a%20b/orig.jpg');
  });
  it('meta: clamps focal, defaults consent, keeps only known fields', () => {
    expect(meta({ focal_x: 2, consent: 'nope', extra: 1 })).toEqual({ alt: '', credit: '', licence: '', source_url: '', consent: 'owner_supplied', has_person: false, focal_x: 1, focal_y: 0.5 });
  });
});

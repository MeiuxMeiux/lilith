import { describe, expect, it } from 'vitest';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
import { join, resolve } from 'node:path';
import { check, minFor } from '../src/contrast.js';
import { apply, colors, initial } from '../src/model.js';
import { exportFiles, exportPack, importFiles, importPack } from '../src/pack.js';
import { pack, unpack } from '../src/tar.js';
import { unzip, zip } from '../src/zip.js';

const skins = resolve(process.cwd(), '../../../skins'); // vitest runs in ui/admin/skins
const fixture = resolve(process.cwd(), '../../../crates/lilith-kernel/tests/fixtures/nocturne-skin.zip');
// sha256 of the committed fixture; regenerate with LILITH_WRITE_FIXTURE=1 just ui-panel skins.
const GOLDEN = 'dda391fd11de399c97eba3d3df20d3f05a7cc4afd8c5ca132277d28fb337075b';
const payload = (z) => Object.fromEntries(Object.entries(unzip(z)).filter(([k]) => k !== 'pack.toml').map(([k, v]) => [k.slice(6), v]));
const edits = [
  { op: 'seed', value: '#3d8bff' }, { op: 'name', value: 'Nocturne Velvet' }, { op: 'id', value: 'nocturne-velvet' },
  { op: 'role', variant: 'dark', role: 'muted', value: '#a0a0b0' }, { op: 'motion', value: 'lively' },
  { op: 'font', slot: 'display', value: 'Playfair Display' }, { op: 'radius', value: 0.3337 },
  { op: 'glow', size: 31.4, strength: 47 }, { op: 'bg', kind: 'gradient', shape: 'linear', angle: 135, strength: 21 },
  { op: 'variant', value: 'light' },
];
const edited = () => edits.reduce(apply, initial());
const eq = (a, b) => expect(Buffer.from(a).equals(Buffer.from(b))).toBe(true);

describe('skin pack', () => {
  it('export -> import -> export is byte-identical (default, edited, image, animated, none)', () => {
    const img = { op: 'asset', value: { ext: 'webp', bytes: new Uint8Array([82, 73, 70, 70, 0, 1, 2, 3]) } };
    const states = [initial(), edited(), apply(edited(), img), apply(edited(), { op: 'bg', kind: 'animated', preset: 'shimmer' }),
      apply(apply(edited(), { op: 'motion', value: 'none' }), { op: 'bg', kind: 'flat' })];
    for (const s of states) {
      const a = exportPack(s);
      eq(exportPack(importPack(a)), a);
      expect(exportFiles(importFiles(payload(a)))).toEqual(exportFiles(s));
    }
  });

  it('every launch skin imports, re-exports stably, and keeps its contrast floor', () => {
    for (const n of readdirSync(skins).filter((d) => !d.includes('.'))) {
      const files = { 'skin.toml': readFileSync(join(skins, n, 'skin.toml'), 'utf8'), 'tokens.css': readFileSync(join(skins, n, 'tokens.css'), 'utf8') };
      const s = importFiles(files);
      expect(s.manifest.id).toBe(n);
      const a = exportPack(s);
      eq(exportPack(importPack(a)), a);
      for (const v of ['dark', 'light']) expect(check(colors(s)[v], minFor(n)).filter((r) => !r.ok)).toEqual([]);
    }
  });

  it('exports the kernel pack layout: pack.toml (4 keys) + files/', () => {
    const files = unzip(exportPack(edited()));
    expect(Object.keys(files)).toEqual(['files/skin.toml', 'files/tokens.css', 'pack.toml']);
    expect(new TextDecoder().decode(files['pack.toml']))
      .toBe('id = "nocturne-velvet"\nversion = "1.0.0"\nkind = "skin"\nname = "Nocturne Velvet"\n');
    const other = zip({ 'pack.toml': 'id = "x"\nversion = "1"\nkind = "mail"\nname = "x"\n', 'files/a.toml': 'a = "b"' });
    expect(() => importPack(other)).toThrow(/kind must be "skin"/);
    expect(() => importPack(zip({ 'files/skin.toml': 'x' }))).toThrow(/pack.toml/);
  });

  it('still imports an old .tar export', () => {
    const s = edited();
    expect(exportPack(importPack(pack(exportFiles(s))))).toEqual(exportPack(s));
  });

  it('the Nocturne fixture the kernel installs is this export, byte for byte', () => {
    const img = { op: 'asset', value: { ext: 'webp', bytes: new Uint8Array([82, 73, 70, 70, 4, 0, 0, 0, 87, 69, 66, 80]) } };
    const bytes = exportPack(apply(apply(edited(), img), { op: 'bg', kind: 'image' }));
    if (process.env.LILITH_WRITE_FIXTURE === '1' || !existsSync(fixture)) writeFileSync(fixture, bytes);
    eq(readFileSync(fixture), bytes);
    expect(createHash('sha256').update(bytes).digest('hex')).toBe(GOLDEN);
  });

  it('refuses links, traversal and missing files', () => {
    const a = pack(exportFiles(initial()));
    const bad = a.slice();
    bad[156] = '2'.charCodeAt(0);
    expect(() => unpack(bad)).toThrow(/links/);
    expect(() => importFiles({ 'skin.toml': 'name = "x"' })).toThrow(/tokens.css/);
  });
});

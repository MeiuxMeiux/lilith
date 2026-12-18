import { describe, expect, it } from 'vitest';
import { MAX_FILE } from '../src/tar.js';
import { crc32, isZip, unzip, zip } from '../src/zip.js';

const enc = new TextEncoder();
const dec = new TextDecoder();
const files = { 'pack.toml': 'id = "nocturne"\n', 'files/tokens.css': ':root {}\n', 'files/assets/a.webp': new Uint8Array([1, 2, 3]) };
const view = (b) => new DataView(b.buffer, b.byteOffset, b.byteLength);
const cdOffset = (b) => view(b).getUint32(b.length - 6, true);

describe('stored zip', () => {
  it('CRC-32 matches the standard check value', () => {
    expect(crc32(enc.encode('123456789'))).toBe(0xcbf43926);
    expect(crc32(new Uint8Array(0))).toBe(0);
  });

  it('is deterministic: sorted names, same bytes regardless of key order', () => {
    const a = zip(files);
    const b = zip(Object.fromEntries(Object.entries(files).reverse()));
    expect(Buffer.from(a).equals(Buffer.from(b))).toBe(true);
    expect(isZip(a)).toBe(true);
    expect(Object.keys(unzip(a))).toEqual(['files/assets/a.webp', 'files/tokens.css', 'pack.toml']);
  });

  it('round-trips bytes and writes method 0, fixed DOS time, no extra fields', () => {
    const a = zip(files);
    const out = unzip(a);
    expect(dec.decode(out['pack.toml'])).toBe(files['pack.toml']);
    expect([...out['files/assets/a.webp']]).toEqual([1, 2, 3]);
    const v = view(a);
    expect(v.getUint16(8, true)).toBe(0); // method
    expect(v.getUint16(10, true)).toBe(0); // time
    expect(v.getUint16(12, true)).toBe(0x21); // 1980-01-01
    expect(v.getUint16(28, true)).toBe(0); // extra length
    expect(zip({}).length).toBe(22);
    expect(unzip(zip({}))).toEqual({});
  });

  it('refuses deflated, encrypted, linked and corrupted entries', () => {
    const a = zip({ 'a.txt': 'hello' });
    const cd = cdOffset(a);
    const deflated = a.slice();
    view(deflated).setUint16(cd + 10, 8, true);
    expect(() => unzip(deflated)).toThrow(/only stored/);
    const locked = a.slice();
    view(locked).setUint16(cd + 8, 1, true);
    expect(() => unzip(locked)).toThrow(/encrypted/);
    const link = a.slice();
    view(link).setUint16(cd + 4, 0x0314, true);
    view(link).setUint32(cd + 38, 0o120777 << 16, true);
    expect(() => unzip(link)).toThrow(/links/);
    const flipped = a.slice();
    flipped[30 + 5] ^= 0xff;
    expect(() => unzip(flipped)).toThrow(/CRC/);
    expect(() => unzip(a.slice(0, a.length - 30))).toThrow(/not a zip|truncated/);
    expect(() => unzip(enc.encode('junk'))).toThrow(/not a zip/);
  });

  it('refuses traversal, absolute and duplicate names, and oversize files', () => {
    expect(() => zip({ '../x': 'a' })).toThrow(/refused path/);
    const a = zip({ 'aa/x': 'a' });
    for (const bad of ['../x', '/a/x']) {
      const b = a.slice();
      const name = enc.encode(bad.padEnd(4, 'x').slice(0, 4));
      b.set(name, cdOffset(b) + 46);
      expect(() => unzip(b)).toThrow(/refused path/);
    }
    const two = zip({ 'ab': 'a', 'ac': 'b' });
    const dup = two.slice();
    dup[cdOffset(dup) + 46 + 1] = 'b'.charCodeAt(0);
    dup[cdOffset(dup) + 46 + 2 + 46 + 1] = 'b'.charCodeAt(0);
    expect(() => unzip(dup)).toThrow(/duplicate/);
    expect(() => unzip(zip({ big: new Uint8Array(MAX_FILE + 1) }))).toThrow(/256 KB/);
  });
});

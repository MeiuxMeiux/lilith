// Deterministic stored zip: the transport for a pack (what lilith-kernel packs::unzip reads).
// Method 0 only, CRC-32, a fixed DOS time (1980-01-01 00:00), sorted names, no extra
// fields and no comment, so the same files always give the same bytes. The reader takes
// stored regular files only (no links, encryption, zip64, `..` or absolute paths) under caps.
import { MAX_FILE, MAX_PACK, safeName } from './tar.js';

const enc = new TextEncoder();
const LOCAL = 0x04034b50;
const CENTRAL = 0x02014b50;
const END = 0x06054b50;
const DOS_DATE = (0 << 9) | (1 << 5) | 1;

const CRC = new Uint32Array(256).map((_, n) => {
  let c = n;
  for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
  return c;
});

export function crc32(b) {
  let c = 0xffffffff;
  for (let i = 0; i < b.length; i++) c = CRC[(c ^ b[i]) & 0xff] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

const bytes = (v) => (typeof v === 'string' ? enc.encode(v) : v);

function record(sig, fields, name) {
  const size = fields.reduce((a, [w]) => a + w, 4);
  const out = new Uint8Array(size + name.length);
  const v = new DataView(out.buffer);
  v.setUint32(0, sig, true);
  let at = 4;
  for (const [w, n] of fields) (w === 2 ? v.setUint16(at, n, true) : v.setUint32(at, n, true), (at += w));
  out.set(name, at);
  return out;
}

/** {path: string | Uint8Array} -> stored zip bytes. */
export function zip(files) {
  const parts = [];
  const central = [];
  let at = 0;
  for (const path of Object.keys(files).sort()) {
    if (!safeName(path)) throw new Error(`refused path ${path}`);
    const name = enc.encode(path);
    const data = bytes(files[path]);
    const crc = crc32(data);
    const common = [[2, 0], [2, 0], [2, 0], [2, DOS_DATE], [4, crc], [4, data.length], [4, data.length], [2, name.length], [2, 0]];
    const local = record(LOCAL, [[2, 10], ...common], name);
    central.push(record(CENTRAL, [[2, 20], [2, 10], ...common, [2, 0], [2, 0], [2, 0], [4, 0], [4, at]], name));
    parts.push(local, data);
    at += local.length + data.length;
  }
  const cdSize = central.reduce((a, c) => a + c.length, 0);
  const n = central.length;
  const end = record(END, [[2, 0], [2, 0], [2, n], [2, n], [4, cdSize], [4, at], [2, 0]], new Uint8Array(0));
  const all = [...parts, ...central, end];
  const out = new Uint8Array(all.reduce((a, p) => a + p.length, 0));
  let o = 0;
  for (const p of all) (out.set(p, o), (o += p.length));
  return out;
}

export const isZip = (buf) => buf.length >= 4 && new DataView(buf.buffer, buf.byteOffset, 4).getUint32(0, true) === LOCAL;

/** stored zip bytes -> {path: Uint8Array}; throws on a bad archive, oversize file or pack. */
export function unzip(buf) {
  if (buf.length > MAX_PACK) throw new Error('pack larger than 4 MB');
  const v = new DataView(buf.buffer, buf.byteOffset, buf.byteLength);
  const u16 = (o) => v.getUint16(o, true);
  const u32 = (o) => v.getUint32(o, true);
  let e = buf.length - 22;
  while (e >= 0 && e >= buf.length - 22 - 0xffff && u32(e) !== END) e--;
  if (e < 0 || u32(e) !== END) throw new Error('not a zip pack');
  const count = u16(e + 10);
  const cdOff = u32(e + 16);
  const out = {};
  let total = 0;
  for (let i = 0, p = cdOff; i < count; i++) {
    if (p + 46 > e || u32(p) !== CENTRAL) throw new Error('truncated pack');
    const flags = u16(p + 8);
    const method = u16(p + 10);
    const crc = u32(p + 16);
    const size = u32(p + 20);
    const usize = u32(p + 24);
    const [nl, xl, cl] = [u16(p + 28), u16(p + 30), u16(p + 32)];
    const host = u16(p + 4) >> 8;
    const mode = u32(p + 38) >>> 16;
    const off = u32(p + 42);
    if (p + 46 + nl > e) throw new Error('truncated pack');
    const name = new TextDecoder('utf-8', { fatal: true }).decode(buf.subarray(p + 46, p + 46 + nl));
    p += 46 + nl + xl + cl;
    if (host === 3 && (mode & 0o170000) === 0o120000) throw new Error(`refused entry ${name} (links are not allowed)`);
    if (flags & 1) throw new Error(`${name}: encrypted entries are not allowed`);
    if (name.endsWith('/')) {
      if (!safeName(name.slice(0, -1))) throw new Error(`refused path ${name}`);
      continue;
    }
    if (!safeName(name)) throw new Error(`refused path ${name}`);
    if (method !== 0) throw new Error(`${name}: only stored entries are accepted`);
    if (usize !== size) throw new Error(`${name}: size mismatch`);
    if (size > MAX_FILE) throw new Error(`${name}: file larger than 256 KB`);
    if ((total += size) > MAX_PACK) throw new Error('pack larger than 4 MB');
    if (Object.hasOwn(out, name)) throw new Error(`duplicate entry ${name}`);
    if (off + 30 > buf.length || u32(off) !== LOCAL) throw new Error('truncated pack');
    const start = off + 30 + u16(off + 26) + u16(off + 28);
    if (start + size > buf.length) throw new Error('truncated pack');
    const data = buf.slice(start, start + size);
    if (crc32(data) !== crc) throw new Error(`${name}: CRC mismatch`);
    out[name] = data;
  }
  return out;
}

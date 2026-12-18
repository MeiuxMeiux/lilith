// Deterministic ustar archive: the transport for a skin pack (a pack is a directory).
// Fixed mode/uid/mtime and sorted names, so the same files always give the same bytes.
// The reader takes regular files only (no links, no absolute or `..` paths) under caps.
const enc = new TextEncoder();
const dec = new TextDecoder();
const BLOCK = 512;
export const MAX_FILE = 256 * 1024;
export const MAX_PACK = 4 * 1024 * 1024;

const bytes = (v) => (typeof v === 'string' ? enc.encode(v) : v);
const octal = (n, len) => n.toString(8).padStart(len - 1, '0') + '\0';

function header(name, size) {
  const h = new Uint8Array(BLOCK);
  const put = (s, at) => h.set(enc.encode(s), at);
  put(name, 0);
  put(octal(0o644, 8), 100);
  put(octal(0, 8), 108);
  put(octal(0, 8), 116);
  put(octal(size, 12), 124);
  put(octal(0, 12), 136);
  put('        ', 148);
  put('0', 156);
  put('ustar\u000000', 257);
  const sum = h.reduce((a, b) => a + b, 0);
  put(octal(sum, 7) + ' ', 148);
  return h;
}

/** {path: string | Uint8Array} -> tar bytes. */
export function pack(files) {
  const parts = [];
  for (const name of Object.keys(files).sort()) {
    const data = bytes(files[name]);
    parts.push(header(name, data.length), data, new Uint8Array((BLOCK - (data.length % BLOCK)) % BLOCK));
  }
  parts.push(new Uint8Array(BLOCK * 2));
  const out = new Uint8Array(parts.reduce((a, p) => a + p.length, 0));
  let at = 0;
  for (const p of parts) (out.set(p, at), (at += p.length));
  return out;
}

const field = (b, at, len) => dec.decode(b.subarray(at, at + len)).replace(/\0.*$/s, '');
export const safeName = (n) => /^[a-z0-9._-]+(\/[a-z0-9._-]+)*$/i.test(n) && !n.split('/').some((p) => p === '..' || p === '.');

/** tar bytes -> {path: Uint8Array}; throws on a bad archive, oversize file or pack. */
export function unpack(buf) {
  if (buf.length > MAX_PACK) throw new Error('pack larger than 4 MB');
  const out = {};
  for (let at = 0; at + BLOCK <= buf.length; ) {
    const h = buf.subarray(at, at + BLOCK);
    if (h.every((x) => x === 0)) break;
    const name = field(h, 0, 100);
    const size = parseInt(field(h, 124, 12).trim() || '0', 8);
    const type = String.fromCharCode(h[156] || 48);
    if (!Number.isFinite(size) || size < 0 || at + BLOCK + size > buf.length) throw new Error('truncated pack');
    if (size > MAX_FILE) throw new Error(`${name}: file larger than 256 KB`);
    if (type === '0') {
      if (!safeName(name)) throw new Error(`refused path ${name}`);
      out[name] = buf.slice(at + BLOCK, at + BLOCK + size);
    } else if (type !== '5') throw new Error(`refused entry ${name} (links and specials are not allowed)`);
    at += BLOCK + Math.ceil(size / BLOCK) * BLOCK;
  }
  return out;
}

export const text = (b) => (typeof b === 'string' ? b : dec.decode(b));

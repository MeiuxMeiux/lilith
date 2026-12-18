// Upload precheck: a font is typed by its first bytes (magic), never by its extension or
// the browser's MIME guess. woff2, TrueType and OpenType/CFF are accepted; the server
// re-sniffs, converts to woff2 and subsets (later Rust card), so this is a courtesy only.
export const MAX_FONT = 8 * 1024 * 1024; // 8 MiB before server-side conversion

const MAGIC = [
  ['woff2', [0x77, 0x4f, 0x46, 0x32]], // "wOF2"
  ['ttf', [0x00, 0x01, 0x00, 0x00]], // TrueType 1.0
  ['ttf', [0x74, 0x72, 0x75, 0x65]], // "true" (Apple TrueType)
  ['otf', [0x4f, 0x54, 0x54, 0x4f]], // "OTTO" (CFF outlines)
];

/** First bytes -> 'woff2' | 'ttf' | 'otf' | '' (not a font this form accepts). */
export function sniff(head) {
  const b = head instanceof Uint8Array ? head : new Uint8Array(head ?? []);
  const hit = MAGIC.find(([, m]) => m.every((v, i) => b[i] === v));
  return hit ? hit[0] : '';
}

const mib = (n) => `${(n / 1024 / 1024).toFixed(1)} MB`;

/** File/Blob -> {kind} or {error} with a plain-language reason. */
export async function checkFont(file, max = MAX_FONT) {
  if (!file || typeof file.size !== 'number') return { error: 'Choose a font file to upload.' };
  if (file.size === 0) return { error: `${file.name || 'The file'} is empty.` };
  if (file.size > max) return { error: `${file.name} is ${mib(file.size)}; the limit is ${mib(max)}.` };
  const kind = sniff(new Uint8Array(await file.slice(0, 4).arrayBuffer()));
  if (!kind) return { error: `${file.name} is not a woff2, TTF or OTF font (its contents do not match, whatever its name says).` };
  return { kind };
}

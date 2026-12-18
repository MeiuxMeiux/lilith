// REL-13 hard limits for one splash island's module graph (loader + static imports):
// <= 8 kB gzip, CSP-clean (no eval, no style attribute, no other origin), li-* controls only,
// tokens only (no raw colors in the island).
import { readFileSync } from 'node:fs';
import { dirname, relative, resolve } from 'node:path';
import { gzipSync } from 'node:zlib';
import { expect } from 'vitest';

const ROOT = resolve(process.cwd());
const read = (f) => readFileSync(resolve(ROOT, f), 'utf8');
/** The island's static import closure (as the loader fetches it) and its gzip size. */
export const graph = (f, seen = new Set()) => {
  if (seen.has(f)) return seen;
  seen.add(f);
  for (const [, rel] of read(f).matchAll(/^import (?:.* from )?'(\.[^']+)'/gm)) graph(relative(ROOT, resolve(dirname(resolve(ROOT, f)), rel)), seen);
  return seen;
};
export const limits = (entry) => {
  const files = ['islands.js', ...graph(entry)];
  const gz = files.reduce((n, f) => n + gzipSync(read(f), { level: 9 }).length, 0);
  expect(gz, entry).toBeLessThan(8 * 1024);
  for (const s of files.map((f) => read(f).replaceAll('http://www.w3.org/2000/svg', ''))) { // a namespace, not a fetch
    expect(s).not.toMatch(/\beval\(|new Function\(|setAttribute\(['"]style|innerHTML|https?:\/\//);
    expect(s).not.toMatch(/<(select|input)\b|['"](select|checkbox|radio)['"]/);
  }
  expect(read(entry)).not.toMatch(/#[0-9a-f]{3,6}\b/i); // tokens only
};

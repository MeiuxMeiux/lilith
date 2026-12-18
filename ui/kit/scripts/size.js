// After `vite build`: print the bundle's gzip size against the kit budget and fail on
// anything a strict CSP or the no-third-party rule would reject.
import { readdirSync, readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';

const BUDGET = 60 * 1024; // whole kit, gzip (U3-02)
const files = readdirSync('dist');
const js = files.filter((f) => f.endsWith('.js'));
if (js.length !== 1 || files.some((f) => f.endsWith('.css'))) {
  console.error(`ui-build: expected one ES bundle and no CSS file, got ${files.join(', ')}`);
  process.exit(1);
}
const src = readFileSync(`dist/${js[0]}`, 'utf8');
const bad = [
  [/<style[\s>]/i, 'inline <style> element'],
  [/<script[\s>]/i, 'inline <script> element'],
  [/\sstyle=\\?["']/i, 'inline style attribute'],
  [/\bon[a-z]+=\\?["']/i, 'inline event handler attribute'],
  [/\beval\(|new Function\(/, 'eval / new Function'],
  // w3.org: XML namespaces; svelte.dev/e/: error-doc text in warnings, never fetched
  [/https?:\/\/(?!www\.w3\.org\/|svelte\.dev\/e\/)[a-z0-9.-]+/i, 'third-party origin'],
];
let fail = 0;
for (const [re, what] of bad) {
  const m = src.match(re);
  if (m) {
    console.error(`ui-build: ${what} in dist/${js[0]}: ${src.slice(Math.max(0, m.index - 40), m.index + 60)}`);
    fail = 1;
  }
}
const raw = Buffer.byteLength(src);
const gz = gzipSync(src, { level: 9 }).length;
const kb = (n) => (n / 1024).toFixed(1);
console.log(`ui-build: dist/${js[0]} ${kb(raw)} kB raw, ${kb(gz)} kB gzip (budget ${kb(BUDGET)} kB, ${((gz / BUDGET) * 100).toFixed(0)}% used)`);
if (gz > BUDGET) {
  console.error('ui-build: over the 60 kB gzip budget');
  fail = 1;
}
process.exit(fail);

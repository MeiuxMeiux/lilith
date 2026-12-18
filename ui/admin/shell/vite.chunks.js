// H-01 chunk layout for the admin shell build (imported by vite.config.js).
// - dist/li-admin-shell.js: the entry lilithd links (it re-hashes it as a top-level asset).
// - dist/chunks/core-<hash>.js: kit + svelte + shell, statically imported by the entry.
// - dist/chunks/<pkg>-<hash>.js: one lazy chunk per ui/admin/<pkg> panel (src/panels.js),
//   plus shared pieces rolldown splits out. lilithd serves chunks verbatim (Vite's hash
//   makes them immutable), so nothing may import the entry: its served name differs.
// - dist/size/initial.js and dist/size/lazy-max.js: measuring copies for docs/BUDGETS.md
//   (initial = entry + its static import graph; lazy-max = the largest lazy chunk by gzip).
// - dist/size/lazy/<pkg>.js: a stable-named copy of each panel's lazy chunk (name from the
//   ui/admin/<pkg> id, not the hash) so a docs/BUDGETS.md row can read a literal path.
import { gzipSync } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';

const ENTRY = 'li-admin-shell.js';
const CORE = /[\\/](ui[\\/]kit|node_modules|ui[\\/]admin[\\/]shell)[\\/]/;
// Heavy kit elements the shell does not register (src/kit.js LAZY), their helpers, and the
// full kit index every panel imports: one shared chunk that loads with the first panel.
const LAZY = /[\\/]ui[\\/]kit[\\/](src[\\/]index\.js$|components[\\/](Player|SignaturePad|Share|ColorWheel|ColorPicker)\.svelte|src[\\/](player|session|share)\.js)/;
const PKG = /[\\/]ui[\\/]admin[\\/]([a-z0-9-]+)[\\/]src[\\/]index\.js$/;

export const output = {
  chunkFileNames: (c) => `chunks/${PKG.exec(c.facadeModuleId ?? '')?.[1] ?? c.name}-[hash].js`,
  advancedChunks: {
    groups: [{ name: 'core', test: (id) => CORE.test(id) && !LAZY.test(id) && !/shell[\\/]src[\\/]index\.js$/.test(id) }],
  },
};

const gz = (code) => gzipSync(code, { level: 9 }).length;

/** Fails the build if a chunk imports the entry; writes dist/size/* and prints the split. */
export function sizes() {
  return {
    name: 'li-admin-sizes',
    writeBundle(opts, bundle) {
      const js = Object.values(bundle).filter((c) => c.type === 'chunk');
      const bad = js.filter((c) => c.imports.includes(ENTRY) || c.dynamicImports.includes(ENTRY));
      if (bad.length) this.error(`chunks import the entry (lilithd renames it): ${bad.map((c) => c.fileName)}`);
      const by = new Map(js.map((c) => [c.fileName, c]));
      const initial = new Set();
      const walk = (f) => !initial.has(f) && by.has(f) && (initial.add(f), by.get(f).imports.forEach(walk));
      walk(ENTRY);
      const lazy = js.filter((c) => !initial.has(c.fileName)).sort((a, b) => gz(b.code) - gz(a.code));
      const dir = join(opts.dir, 'size');
      mkdirSync(dir, { recursive: true });
      const init = [...initial].map((f) => by.get(f).code).join('\n');
      writeFileSync(join(dir, 'initial.js'), init);
      writeFileSync(join(dir, 'lazy-max.js'), lazy[0]?.code ?? '');
      mkdirSync(join(dir, 'lazy'), { recursive: true });
      const panels = lazy.map((c) => [PKG.exec(c.facadeModuleId ?? '')?.[1], c]).filter(([p]) => p).sort();
      for (const [p, c] of panels) writeFileSync(join(dir, 'lazy', `${p}.js`), c.code);
      const top = lazy[0] ? `${lazy[0].fileName} ${gz(lazy[0].code)} B` : 'none';
      console.log(`li-admin-shell split: initial ${[...initial].join(' + ')} = ${gz(init)} B gz; ${lazy.length} lazy chunks, largest ${top} gz`);
      console.log(`li-admin-shell lazy panels (dist/size/lazy, B gz): ${panels.map(([p, c]) => `${p} ${gz(c.code)}`).join(', ')}`);
    },
  };
}

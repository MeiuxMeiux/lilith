// The shell's kit subset (src/kit.js) is the kit index minus LAZY; every panel imports the
// full index itself (so LAZY tags upgrade once the panel chunk loads).
import { describe, expect, it } from 'vitest';
import { existsSync, readdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { LAZY } from '../src/kit.js';

const UI = join(__dirname, '../../..');
const names = (src) => [...src.matchAll(/import '[^']*\/(\w+)\.svelte';/g)].map((m) => m[1]);

describe('shell kit subset', () => {
  const all = names(readFileSync(join(UI, 'kit/src/index.js'), 'utf8'));
  const mine = names(readFileSync(join(UI, 'admin/shell/src/kit.js'), 'utf8'));

  it('every panel registers the full kit itself', () => {
    const panels = readdirSync(join(UI, 'admin')).filter((d) => d !== 'shell' && existsSync(join(UI, 'admin', d, 'src/index.js')));
    for (const d of panels) expect(readFileSync(join(UI, 'admin', d, 'src/index.js'), 'utf8'), d).toContain("kit/src/index.js'");
  });

  it('is the kit index minus LAZY', () => {
    expect(mine.sort()).toEqual(all.filter((n) => !LAZY.includes(n)).sort());
    for (const n of LAZY) expect(all).toContain(n);
  });
});

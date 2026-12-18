// Exported packs pass the same shell guards CI runs (contrast.sh, skins/check.sh), in a temp tree.
import { afterAll, describe, expect, it } from 'vitest';
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { check } from '../src/contrast.js';
import { apply, colors, initial } from '../src/model.js';
import { exportFiles } from '../src/pack.js';
import { generate, ROLES } from '../src/palette.js';

const repo = resolve(process.cwd(), '../../..');
const tmp = mkdtempSync(join(tmpdir(), 'li-skin-builder-'));
afterAll(() => rmSync(tmp, { recursive: true, force: true }));
mkdirSync(join(tmp, 'skins'));
copyFileSync(join(repo, 'skins/check.sh'), join(tmp, 'skins/check.sh'));
symlinkSync(join(repo, 'ui'), join(tmp, 'ui'));

const seeds = ['#ff7a3d', '#000000', '#ffffff', '#808080', '#3d8bff', '#ffd400', '#00ff00', '#7a00ff', '#c9a227', '#123456'];

describe('generated palettes and exported packs', () => {
  it('every seed gives #rrggbb roles passing AA (AAA for high-contrast) in both variants', () => {
    for (const seed of seeds)
      for (const min of [4.5, 7]) {
        const g = generate(seed, min);
        for (const v of ['dark', 'light']) {
          for (const r of ROLES) expect(g[v][r]).toMatch(/^#[0-9a-f]{6}$/);
          expect(check(g[v], min).filter((x) => !x.ok).map((x) => `${seed} ${v} ${x.fg}/${x.bg} ${x.ratio}`)).toEqual([]);
        }
      }
  });

  it('exported tokens.css + skin.toml pass contrast.sh and skins/check.sh', () => {
    const states = seeds.flatMap((seed, i) => {
      const s = apply(initial(), { op: 'seed', value: seed });
      const motion = ['none', 'subtle', 'lively'][i % 3];
      return [apply(apply(s, { op: 'id', value: `t${i}` }), { op: 'motion', value: motion }),
        apply(apply(s, { op: 'id', value: 'high-contrast' }), { op: 'bg', kind: 'flat' })];
    });
    for (const s of states) {
      const dir = join(tmp, 'skins', s.manifest.id);
      mkdirSync(dir, { recursive: true });
      for (const [name, body] of Object.entries(exportFiles(s))) writeFileSync(join(dir, name), body);
      const css = exportFiles(s)['tokens.css'];
      for (const r of ROLES) expect(css).toMatch(new RegExp(`--li-${r}: #[0-9a-f]{6};`));
      expect(css).not.toMatch(/url\(|@import|image-set/);
      expect(Object.values(colors(s)).length).toBe(2);
    }
    const run = (cmd, args) => execFileSync('bash', [cmd, ...args], { encoding: 'utf8' });
    expect(run(join(tmp, 'skins/check.sh'), [])).toContain('skins: data ok');
    const files = states.map((s) => join(tmp, 'skins', s.manifest.id, 'tokens.css'));
    // contrast.sh picks AAA from the path (*/high-contrast/*), like CI.
    const out = run(join(repo, 'ui/kit/tokens/contrast.sh'), files);
    expect(out.match(/pairs ok/g).length).toBe(files.length);
    expect(out).toContain('(>= 7)');
  });
});

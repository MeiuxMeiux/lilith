// Source guards for the plugins panel: kit CSS rules apply here too (house rules, notes/ui.md).
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const dir = (d) => readdirSync(d).map((f) => join(d, f));
const comps = dir('components');
const all = [...comps, ...dir('src')];
const read = (f) => readFileSync(f, 'utf8');

describe('plugins panel source guards', () => {
  it('no <style> block, no style= attribute, no inline script, no native select/checkbox/radio', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      const src = read(f);
      expect(src, f).not.toMatch(/<style|\sstyle=|<select|type="(checkbox|radio|color)"|<script\s+src|\son[a-z]+="/);
    }
  });

  it('component CSS and markup use tokens only (no hex, rgb()/hsl(), or named colors)', () => {
    for (const f of comps) {
      const src = read(f);
      expect(src, f).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|oklch|color-mix)\(/i);
      if (f.endsWith('.css')) expect(src, f).not.toMatch(/:\s*(white|black|red|blue|gray|grey)\b/);
    }
  });

  it('no third-party origins anywhere (no http(s) URLs, no font CDN, no @import)', () => {
    for (const f of [...all, 'vite.config.js', 'package.json']) expect(read(f), f).not.toMatch(/https?:\/\/|@import|fonts\.googleapis/);
  });
});

describe('plugins panel size and storage', () => {
  it('files stay <=150 lines and nothing touches web storage', () => {
    for (const f of [...all, ...dir('test')]) expect(read(f).split('\n').length, f).toBeLessThanOrEqual(151);
    for (const f of all) expect(read(f), f).not.toMatch(/localStorage|sessionStorage|indexedDB/);
  });
});

describe('plugins panel at 360 px', () => {
  it('rows wrap, long fingerprints break, and no fixed width exceeds a 360 px screen', () => {
    const css = read('components/plugins.css');
    expect(css).toMatch(/flex-wrap: wrap/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
    for (const [, n, u] of css.matchAll(/(?<![-\w])(\d+(?:\.\d+)?)(px|rem)\b/g)) expect(u === 'rem' ? n * 16 : +n).toBeLessThanOrEqual(320);
  });
});

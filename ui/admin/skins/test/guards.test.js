// Source guards for the builder: kit CSS rules apply here too (house rules, notes/ui.md).
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const dir = (d) => readdirSync(d).map((f) => join(d, f));
const comps = dir('components');
const all = [...comps, ...dir('src')];
const read = (f) => readFileSync(f, 'utf8');

describe('builder source guards', () => {
  it('no <style> block, no style= attribute, no inline script, no native select/checkbox/radio', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      const src = read(f);
      expect(src, f).not.toMatch(/<style|\sstyle=|<select|type="(checkbox|radio|color)"|<script\s+src|\son[a-z]+="/);
    }
  });

  it('no native input anywhere: builder components, src, and the kit li-color-wheel (W3-07d)', () => {
    for (const f of [...all.filter((x) => /\.(svelte|js)$/.test(x)), '../../kit/components/ColorWheel.svelte']) {
      expect(read(f), f).not.toMatch(/<(input|select|textarea)\b|createElement\(['"](input|select|textarea)/);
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

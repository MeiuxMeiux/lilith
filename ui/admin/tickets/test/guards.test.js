// Source guards for the tickets panel: kit rules apply here too (house rules, notes/ui.md).
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';

const dir = (d) => readdirSync(d).map((f) => join(d, f));
const comps = dir('components');
const all = [...comps, ...dir('src')];
const read = (f) => readFileSync(f, 'utf8');

describe('tickets source guards', () => {
  it('no <style> block, no style= attribute, no inline script, no native inputs', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      expect(read(f), f).not.toMatch(/<style|\sstyle=|style:|<select|<input|<textarea|<button|type="(checkbox|radio|color|date|datetime-local)"|<script\s+src|\son[a-z]+="/);
    }
  });
  it('ticket text is text nodes: no innerHTML / {@html}, no live link, no direct fetch', () => {
    for (const f of all) expect(read(f), f).not.toMatch(/contenteditable|innerHTML|outerHTML|insertAdjacentHTML|\{@html|<a\s|\bfetch\(|XMLHttpRequest/);
  });
  it('images come from the same-origin shots route only', () => {
    const imgs = comps.flatMap((f) => read(f).match(/<img[^>]*>/g) ?? []);
    expect(imgs.length).toBe(2);
    for (const i of imgs) expect(i).toMatch(/src=\{shotUrl\(t\.id, /);
  });
  it('component CSS and markup use tokens only (no hex, rgb()/hsl(), or named colors)', () => {
    for (const f of all) {
      const src = read(f);
      expect(src, f).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|oklch|color-mix)\(/i);
      if (f.endsWith('.css')) expect(src, f).not.toMatch(/:\s*(white|black|red|blue|green|gray|grey)\b/);
    }
  });
  it('no third-party origins (no http(s) URLs, no font CDN, no @import)', () => {
    for (const f of [...all, 'vite.config.js', 'package.json']) expect(read(f), f).not.toMatch(/https?:\/\/|@import|fonts\.googleapis/);
  });
  it('same dependency set as the pages package; files within 150 lines', () => {
    const pkg = JSON.parse(read('package.json'));
    expect(pkg.devDependencies).toEqual(JSON.parse(read('../pages/package.json')).devDependencies);
    expect(pkg.dependencies).toBeUndefined();
    for (const f of [...all, ...dir('test')]) expect(read(f).split('\n').length, f).toBeLessThanOrEqual(151);
  });
});

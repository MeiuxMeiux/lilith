// Source guards for the seasons panel: kit rules apply here too (house rules, notes/ui.md).
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { rules } from '../src/preview.js';
import { why } from '../src/words.js';

const dir = (d) => readdirSync(d).map((f) => join(d, f));
const comps = dir('components');
const all = [...comps, ...dir('src')];
const read = (f) => readFileSync(f, 'utf8');

describe('seasons source guards', () => {
  it('no <style> block, no style= attribute, no inline script, no native inputs or date pickers', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      expect(read(f), f).not.toMatch(/<style|\sstyle=|style:|<select|<input|<textarea|type="(checkbox|radio|color|date)"|<script\s+src|\son[a-z]+="/);
    }
  });

  it('component CSS and markup use tokens only (no hex, rgb()/hsl(), or named colors)', () => {
    for (const f of all) {
      const src = read(f);
      expect(src, f).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|oklch|color-mix)\(/i);
      if (f.endsWith('.css')) expect(src, f).not.toMatch(/:\s*(white|black|red|blue|green|gray|grey)\b/);
    }
  });

  it('no third-party origins (no http(s) URLs, no font CDN, no @import); no HTML from the API, no direct fetch', () => {
    for (const f of [...all, 'vite.config.js', 'package.json']) expect(read(f), f).not.toMatch(/https?:\/\/|@import|fonts\.googleapis/);
    for (const f of all) expect(read(f), f).not.toMatch(/\{@html|innerHTML|\bfetch\(|XMLHttpRequest/);
  });

  it('no client-side contrast maths: AA is the server\'s word only', () => {
    for (const f of all) expect(read(f), f).not.toMatch(/luminance|\bcontrast\(|\bratio\(|\b4\.5\b/i);
  });

  it('same dependency set as the sms package', () => {
    const pkg = JSON.parse(read('package.json'));
    expect(pkg.devDependencies).toEqual(JSON.parse(read('../sms/package.json')).devDependencies);
    expect(pkg.dependencies).toBeUndefined();
  });

  it('preview sheet takes only slug ids and #rrggbb values', () => {
    const css = rules([
      { id: 'ok', dark: { accent: '#112233', scrim: 'red;}*{x:y' }, light: { 'bad-token': '#112233' } },
      { id: 'x"]{}', dark: { accent: '#112233' }, light: {} },
    ]);
    expect(css).toBe('[data-preview="ok"][data-variant="dark"] { --pv-accent: #112233; }');
  });

  it('a 403 is No access; network errors keep the shell words', () => {
    expect(why({ kind: 'http', status: 403 }).at).toBe('denied');
    expect(why({ kind: 'network', message: 'offline' })).toEqual({ at: 'general', text: 'offline' });
  });
});

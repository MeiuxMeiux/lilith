// Source guards for the events panel: kit rules apply here too (house rules, notes/ui.md).
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { why } from '../src/words.js';

const dir = (d) => readdirSync(d).map((f) => join(d, f));
const comps = dir('components');
const all = [...comps, ...dir('src')];
const read = (f) => readFileSync(f, 'utf8');

describe('events source guards', () => {
  it('no <style> block, no style= attribute, no inline script, no native inputs or pickers', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      expect(read(f), f).not.toMatch(/<style|\sstyle=|style:|<select|<input|<textarea|type="(checkbox|radio|color|date|time|file|range)"|<script\s+src|\son[a-z]+="/);
    }
  });

  it('component CSS and markup use tokens only (no hex, rgb()/hsl(), or named colours)', () => {
    for (const f of all) {
      const src = read(f);
      expect(src, f).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|oklch|color-mix)\(/i);
      if (f.endsWith('.css')) expect(src, f).not.toMatch(/:\s*(white|black|red|blue|green|gray|grey)\b/);
    }
  });

  it('no third-party origins, no HTML from the API, no direct fetch', () => {
    for (const f of [...all, 'vite.config.js', 'package.json']) expect(read(f), f).not.toMatch(/https?:\/\/[a-z0-9]|@import|fonts\.googleapis/i);
    for (const f of all) expect(read(f), f).not.toMatch(/\{@html|innerHTML|\bfetch\(|XMLHttpRequest/);
  });

  it('same dependency set as the sms package; files stay within 150 lines', () => {
    const pkg = JSON.parse(read('package.json'));
    expect(pkg.devDependencies).toEqual(JSON.parse(read('../sms/package.json')).devDependencies);
    expect(pkg.dependencies).toBeUndefined();
    for (const f of [...all, ...dir('test')]) expect(read(f).split('\n').length, f).toBeLessThanOrEqual(151);
  });

  it('a 403 is No access (venue adds name events.manage); network errors keep the shell words', () => {
    expect(why({ kind: 'http', status: 403 })).toMatch(/^No access/);
    expect(why({ kind: 'http', status: 403 }, 'venue')).toMatch(/events\.manage/);
    expect(why({ kind: 'network', message: 'offline' })).toBe('offline');
    expect(why({ kind: 'http', status: 400, body: { error: 'times' } })).toBe('The end is before the start.');
  });
});

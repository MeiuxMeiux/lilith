// Source guards for the SMS wizard: kit CSS rules apply here too (house rules, notes/ui.md).
import { describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { masked } from '../src/api.js';

const dir = (d) => readdirSync(d).map((f) => join(d, f));
const comps = dir('components');
const all = [...comps, ...dir('src')];
const read = (f) => readFileSync(f, 'utf8');

describe('sms source guards', () => {
  it('no <style> block, no style= attribute, no inline script, no native inputs', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      expect(read(f), f).not.toMatch(/<style|\sstyle=|<select|<input|type="(checkbox|radio|color)"|<script\s+src|\son[a-z]+="/);
    }
  });

  it('component CSS and markup use tokens only (no hex, rgb()/hsl(), or named colors)', () => {
    for (const f of comps) {
      const src = read(f);
      expect(src, f).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|oklch|color-mix)\(/i);
      if (f.endsWith('.css')) expect(src, f).not.toMatch(/:\s*(white|black|red|blue|green|gray|grey)\b/);
    }
  });

  it('no third-party origins anywhere (no http(s) URLs, no font CDN, no @import)', () => {
    for (const f of [...all, 'vite.config.js', 'package.json']) expect(read(f), f).not.toMatch(/https?:\/\/|@import|fonts\.googleapis/);
  });

  it('never renders HTML from the API and never calls fetch directly (shell client only)', () => {
    for (const f of all) expect(read(f), f).not.toMatch(/\{@html|innerHTML|\bfetch\(|XMLHttpRequest/);
  });

  it('same dependency set as the mail package; no cap writes, no live provider path', () => {
    const pkg = JSON.parse(read('package.json'));
    const mail = JSON.parse(read('../mail/package.json'));
    expect(pkg.devDependencies).toEqual(mail.devDependencies);
    expect(pkg.dependencies).toBeUndefined();
    for (const f of all) expect(read(f), f).not.toMatch(/budgets|cap_micros['"]?\s*:|\/caps?\b['"`]/);
  });

  it('resource ids: only the masked form survives', () => {
    expect(masked('***4821')).toBe('***4821');
    for (const v of ['+15550104821', 'PN0123456789abcdef', 'AC1234', '****', 7, null]) expect(masked(v)).toBe('');
  });
});

// Source + render guards: kit house rules (notes/ui.md), no storage of anything, 360 px.
import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import '../src/index.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

const dir = (d) => readdirSync(d).map((f) => join(d, f));
const comps = dir('components');
const all = [...comps, ...dir('src')];
const read = (f) => readFileSync(f, 'utf8');
afterEach(() => (cleanup(), window.happyDOM.setViewport({ width: 1024 })));

describe('keys source guards', () => {
  it('no <style> block, no style= attribute, no inline script, no native select/checkbox/radio, no <form>', () => {
    for (const f of comps.filter((x) => x.endsWith('.svelte'))) {
      expect(read(f), f).not.toMatch(/<style|\sstyle=|<select|<form|type="(checkbox|radio|color)"|<script\s+src|\son[a-z]+="/);
    }
  });

  it('tokens only (no hex, rgb()/hsl(), named colors); no fixed widths above 360 px', () => {
    for (const f of comps) {
      const src = read(f);
      expect(src, f).not.toMatch(/#[0-9a-f]{3,8}\b|\b(rgba?|hsla?|oklch|color-mix)\(/i);
      if (f.endsWith('.css')) expect(src, f).not.toMatch(/:\s*(white|black|red|blue|gray|grey)\b|(min-)?width:\s*\d{3,}px/);
    }
  });

  it('never touches storage or logs, no third-party origins', () => {
    for (const f of [...all, 'vite.config.js', 'package.json']) {
      expect(read(f), f).not.toMatch(/https?:\/\/|@import|localStorage|sessionStorage|indexedDB|document\.cookie|console\./);
    }
  });
});

describe('render at 360 px', () => {
  it('li-* only and every row wraps (grid/flex-wrap, min-width 0)', async () => {
    window.happyDOM.setViewport({ width: 360, height: 740 });
    const el = document.createElement('li-admin-keys');
    el.api = server().api;
    document.body.append(el);
    for (let i = 0; i < 8; i++) await settle();
    const roots = [el.shadowRoot, ...[...el.shadowRoot.querySelectorAll('li-secret-card, li-budget-panel')].map((c) => c.shadowRoot)];
    expect(roots.length).toBe(4);
    for (const r of roots) expect(r.querySelector('style, [style], select, form, input[type=checkbox], input[type=radio]')).toBeNull();
    const css = read('components/keys.css');
    expect(css).toMatch(/\.row \{[^}]*flex-wrap: wrap/);
    expect(css).toMatch(/:host \{[^}]*min-width: 0/);
  });
});

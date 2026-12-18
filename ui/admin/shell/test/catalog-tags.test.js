// W6-07e nav wire parity: every built-in panel tag in lilithd's catalog (BUILTIN in
// apps/lilithd/src/admin_catalog.rs) and every wired plugin panel tag is registered by
// the shell's lazy panel chunk for it (src/panels.js, H-01), so a nav entry never opens an
// unknown element.
import { describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import '../src/index.js';
import { load, pkgOf } from '../src/panels.js';

const SRC = readFileSync(join(__dirname, '../../../../apps/lilithd/src/admin_catalog.rs'), 'utf8');
const BUILTIN = SRC.slice(SRC.indexOf('pub const BUILTIN'), SRC.indexOf('];', SRC.indexOf('pub const BUILTIN')));
// Plugin panels: li-<plugin>-<panel id> (catalog panel_tag), from plugin.toml + panels().
const PLUGIN_TAGS = ['li-sms-setup'];

describe('catalog tags', () => {
  const tags = [...BUILTIN.matchAll(/"(li-[a-z-]+)"/g)].map((m) => m[1]);

  it('reads the built-in table', () => {
    expect(tags).toContain('li-admin-keys');
    expect(tags).toContain('li-admin-seasons');
    expect(tags).toContain('li-admin-pages');
  });

  it.each([...tags, ...PLUGIN_TAGS])('%s is registered by its lazy chunk', async (tag) => {
    expect(pkgOf(tag), tag).not.toBe('');
    expect(await load(tag)).toBe(true);
    expect(customElements.get(tag), tag).toBeDefined();
  });
});

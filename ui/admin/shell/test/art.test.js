// DD-42: every skin.toml [art] slot is painted somewhere in the admin, always with a `none`
// fallback (a pack without art looks unchanged), and never by a project name.
import { readFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { describe, expect, it } from 'vitest';

const ADMIN = join(dirname(fileURLToPath(import.meta.url)), '../..');
const css = (f) => readFileSync(join(ADMIN, f), 'utf8');
const SLOTS = {
  header: 'shell/components/shell.css',
  empty: 'shell/components/shell.css',
  hero: 'shell/components/auth.css',
  welcome: 'onboarding/components/onboarding.css',
};

describe('art slots', () => {
  for (const [slot, file] of Object.entries(SLOTS)) {
    it(`${slot} is painted in ${file} with a none fallback`, () => {
      expect(css(file)).toContain(`var(--li-art-${slot}, none)`);
    });
  }
  it('the hero sits behind the card, not under its text', () => {
    expect(css('shell/components/auth.css')).toMatch(/\.auth \{[^}]*--li-art-hero/);
    expect(css('shell/components/auth.css')).not.toMatch(/\.card \{[^}]*--li-art/);
  });
});

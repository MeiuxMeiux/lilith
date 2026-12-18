import { readFileSync } from 'node:fs';
import { afterEach, describe, expect, it } from 'vitest';
import '../src/profile.js';
import { cleanup } from '../../../kit/test/helpers.js';
import { pick, q, wait } from './helpers.js';
import { profileServer } from './profile_mock.js';

afterEach(() => cleanup());
const read = (p) => readFileSync(new URL(p, import.meta.url), 'utf8');
const NATIVE = 'style, [style], select, button, input, textarea, [type=checkbox], [type=radio], [type=date], [type=time], [type=file]';

describe('profile guards', () => {
  it('renders li-* only in every view: no native controls (file included), no style', async () => {
    const s = profileServer();
    const el = Object.assign(document.createElement('li-admin-profile'), { kind: 'kid', pid: 'k1', api: s.api });
    document.body.append(el);
    await wait();
    for (const v of ['notes', 'files', 'timeline', 'audit']) {
      await pick(q(el, '[data-field="view"]'), v);
      expect(q(el, `[data-${v === 'notes' ? 'notes' : v === 'files' ? 'files' : `log="${v}"`}]`)).not.toBeNull();
      expect(el.shadowRoot.querySelector(NATIVE)).toBeNull();
    }
  });
  it('source: no raw HTML sink, no raw colors, themed thin scrollbars, wraps narrow', () => {
    for (const f of ['Profile', 'ProfileNotes', 'ProfileFiles', 'ProfileLog']) expect(read(`../components/${f}.svelte`)).not.toMatch(/\{@html|innerHTML|style=/);
    const css = read('../components/profile.css');
    expect(css).not.toMatch(/#[0-9a-f]{3,8}\b|rgb\(|hsl\(/i);
    expect(css).toMatch(/\.scroll \{[^}]*scrollbar-width: thin/);
    expect(css).toMatch(/overflow-wrap: anywhere/);
  });
});

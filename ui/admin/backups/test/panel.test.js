// li-backups: key paste is wiped and never rendered; writes prompt for step-up once;
// cancel writes nothing; the drill prints the NEW file path, never the live one.
import { readFileSync } from 'node:fs';
import { describe, expect, it } from 'vitest';
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { LIVE, NEW, server } from './mock.js';

const SECRET = 'AGE-SECRET-KEY-1NOCTURNEFAKETESTVALUE0001';
const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
const q = (el, sel) => el.shadowRoot.querySelector(sel);
const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';
const act = async (el, name) => (q(el, `li-button[data-act="${name}"]`).click(), await wait());

async function mount(opts) {
  const s = server(opts);
  const el = document.createElement('li-backups');
  el.stepUp = s.stepUp;
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

describe('li-backups', () => {
  it('saves the key after one step-up, wipes the field, shows only the last four', async () => {
    const { el, s } = await mount();
    expect(text(el, '[data-key]')).toBe('No backup key yet.');
    q(el, 'li-input').value = SECRET;
    await act(el, 'key');
    expect(s.stepUps).toBe(1);
    expect(s.lines().filter((l) => l.startsWith('POST'))).toEqual(['POST /p/backups/key', 'POST /p/backups/key']);
    expect(text(el, '[data-result]')).toBe('Backup key saved, ends in 0001.');
    expect(q(el, 'li-input').value ?? '').toBe('');
    expect(el.shadowRoot.innerHTML).not.toContain(SECRET.slice(16));
  });

  it('cancelled step-up writes nothing and says so', async () => {
    const { el, s } = await mount({ approve: false });
    q(el, 'li-input').value = SECRET;
    await act(el, 'key');
    expect(s.key).toBeNull();
    expect(text(el, '[data-result]')).toBe('Passkey confirmation was cancelled, so nothing changed.');
  });

  it('run then drill prints the new file path, not the live one', async () => {
    const { el, s } = await mount();
    q(el, 'li-input').value = SECRET;
    await act(el, 'key');
    await act(el, 'run');
    expect(text(el, '[data-runs]')).toBe('1 ok of 1');
    await act(el, 'drill');
    expect(text(el, '[data-result]')).toBe(`Restore drill ok. Restored into a new file: ${NEW}`);
    expect(text(el, '[data-live]')).toBe(LIVE);
    expect(s.stepUps).toBe(1);
  });
});

describe('narrow screens', () => {
  it('wraps long paths in the heading, notes and drill result (no 320 px overflow)', async () => {
    const css = readFileSync('components/backups.css', 'utf8');
    expect(css).toMatch(/\.note, \.err, p \{[^}]*overflow-wrap: anywhere/);
    expect(css).toMatch(/h2 \{ overflow-wrap: anywhere; \}/);
  });
});

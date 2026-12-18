// li-command-palette groups (W4-10b): rank() keeps ungrouped behaviour, grouped commands skip the
// fuzzy filter and follow in document order under a text-only label; `query` fires on input only.
import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/CommandPalette.svelte';
import { rank } from '../src/palette.js';
import { $, cleanup, key, settle } from './helpers.js';

afterEach(cleanup);
const C = (i, text, extra = {}) => ({ i, value: text, text, hint: '', keys: '', group: '', detail: '', ...extra });
const ctrlK = async () => {
  document.body.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: true, bubbles: true, composed: true }));
  await settle();
};
const box = (p) => $(p, '[role=combobox]');
async function type(p, text) {
  box(p).value = text;
  box(p).dispatchEvent(new Event('input', { bubbles: true }));
  await settle();
}

describe('rank', () => {
  it('ungrouped: fuzzy filter + score order, as before; grouped follow in document order', () => {
    const cmds = [C(0, 'Sign out'), C(1, 'Guest list'), C(2, 'Zeta', { group: 'Search' }), C(3, 'Alpha', { group: 'Search' }), C(4, 'Gone', { group: 'Other' })];
    const r = rank(cmds, 'gu');
    expect(r.map((c) => c.text)).toEqual(['Guest list', 'Sign out', 'Zeta', 'Alpha', 'Gone']);
    expect(r.map((c) => c.head)).toEqual(['', '', 'Search', '', 'Other']);
    expect(rank(cmds.slice(0, 2), 'qqq')).toEqual([]);
    expect(rank(cmds.slice(0, 2), '').map((c) => c.text)).toEqual(['Sign out', 'Guest list']);
  });
});

describe('li-command-palette groups', () => {
  it('group label and detail render as text; arrows walk nav then group rows; query on input only', async () => {
    document.body.innerHTML = `<li-command-palette><li-command value="ev">Events</li-command>
      <li-command value="s1" group="<b>Search</b>" detail="<img src=x onerror=alert(1)>">Hit &lt;i&gt;one&lt;/i&gt;</li-command></li-command-palette>`;
    await settle();
    const p = document.querySelector('li-command-palette');
    const onQ = vi.fn();
    const onCmd = vi.fn();
    p.addEventListener('query', onQ);
    p.addEventListener('command', onCmd);
    await ctrlK();
    expect(onQ).not.toHaveBeenCalled();
    await type(p, 'ev');
    expect(onQ.mock.calls.map((c) => c[0].detail)).toEqual([{ q: 'ev' }]);
    const opts = [...p.shadowRoot.querySelectorAll('[role=option]')];
    expect(opts.map((o) => o.firstChild.textContent)).toEqual(['Events', 'Hit <i>one</i>']);
    expect($(p, '.group').textContent).toBe('<b>Search</b>');
    expect($(p, '.detail').textContent).toBe('<img src=x onerror=alert(1)>');
    expect(p.shadowRoot.querySelector('img, b, i')).toBeNull();
    await key(box(p), 'ArrowDown');
    expect(box(p).getAttribute('aria-activedescendant')).toBe('o1');
    await key(box(p), 'Enter');
    expect(onCmd.mock.calls[0][0].detail).toEqual({ value: 's1' });
    expect(onQ).toHaveBeenCalledTimes(1);
  });
});

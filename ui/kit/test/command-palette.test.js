import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/CommandPalette.svelte';
import { score } from '../components/CommandPalette.svelte';
import { $, cleanup, key, settle } from './helpers.js';
import { CAP, cap } from '../src/palette.js';

afterEach(cleanup);
async function setup() {
  document.body.innerHTML = `<button id="before">Before</button>
    <li-command-palette label="Go to"><li-command value="open" hint="O">Open night</li-command>
      <li-command value="guests">Guest list</li-command><li-command value="theme">Toggle theme</li-command>
      <li-command value="out">Sign out</li-command></li-command-palette>`;
  await settle();
  document.getElementById('before').focus();
  return document.querySelector('li-command-palette');
}
const ctrlK = async (target, meta = false) => {
  target.dispatchEvent(new KeyboardEvent('keydown', { key: 'k', ctrlKey: !meta, metaKey: meta, bubbles: true, composed: true, cancelable: true }));
  await settle();
};
const box = (p) => $(p, '[role=combobox]');
const opts = (p) => [...p.shadowRoot.querySelectorAll('[role=option]')].map((o) => o.firstChild.textContent);
async function type(p, text) {
  box(p).value = text;
  box(p).dispatchEvent(new Event('input', { bubbles: true }));
  await settle();
}

describe('li-command-palette', () => {
  it('score ranks word starts and runs; non-subsequence is 0', () => {
    expect(score('Toggle theme', 'tt')).toBeGreaterThan(0);
    expect(score('Toggle theme', 'xyz')).toBe(0);
    expect(score('Guest list', 'gu')).toBeGreaterThan(score('Sign out', 'gu'));
  });

  it('closed renders nothing; Ctrl+K opens a modal dialog with focus in the combobox', async () => {
    const p = await setup();
    expect($(p, '[role=dialog]')).toBeNull();
    await ctrlK(document.getElementById('before'));
    const d = $(p, '[role=dialog]');
    expect(d.getAttribute('aria-modal')).toBe('true');
    expect(d.getAttribute('aria-label')).toBe('Go to');
    expect(p.shadowRoot.activeElement).toBe(box(p));
    const lb = p.shadowRoot.getElementById(box(p).getAttribute('aria-controls'));
    expect(lb.getAttribute('role')).toBe('listbox');
    expect(box(p).getAttribute('aria-expanded')).toBe('true');
    expect(box(p).getAttribute('aria-activedescendant')).toBe('o0');
    expect(opts(p)).toEqual(['Open night', 'Guest list', 'Toggle theme', 'Sign out']);
    expect(p.shadowRoot.querySelector('kbd').textContent).toBe('O');
  });

  it('fuzzy filter ranks matches; no match empties the listbox and says so', async () => {
    const p = await setup();
    await ctrlK(document.body, true);
    await type(p, 'gu');
    expect(opts(p)[0]).toBe('Guest list');
    await type(p, 'tg th');
    expect(opts(p)).toEqual(['Toggle theme']);
    await type(p, 'qqq');
    expect(opts(p)).toEqual([]);
    expect(box(p).getAttribute('aria-expanded')).toBe('false');
    expect(box(p).hasAttribute('aria-activedescendant')).toBe(false);
    expect($(p, '[role=status]').textContent).toBe('No matches');
  });

  it('arrows wrap aria-activedescendant; Enter runs, closes and restores focus', async () => {
    const p = await setup();
    const onCmd = vi.fn();
    p.addEventListener('command', onCmd);
    await ctrlK(document.getElementById('before'));
    await key(box(p), 'ArrowUp');
    expect(box(p).getAttribute('aria-activedescendant')).toBe('o3');
    expect(p.shadowRoot.getElementById('o3').getAttribute('aria-selected')).toBe('true');
    await key(box(p), 'ArrowDown');
    await key(box(p), 'ArrowDown');
    expect(box(p).getAttribute('aria-activedescendant')).toBe('o1');
    await key(box(p), 'Tab');
    expect(p.shadowRoot.activeElement).toBe(box(p));
    await key(box(p), 'Enter');
    expect(onCmd.mock.calls[0][0].detail).toEqual({ value: 'guests' });
    expect(p.open).toBe(false);
    expect($(p, '[role=dialog]')).toBeNull();
    expect(document.activeElement).toBe(document.getElementById('before'));
  });

  it('Esc and Ctrl+K close (close event) and restore focus; reopening starts fresh', async () => {
    const p = await setup();
    const onClose = vi.fn();
    p.addEventListener('close', onClose);
    await ctrlK(document.getElementById('before'));
    await type(p, 'sign');
    await key(box(p), 'Escape');
    expect($(p, '[role=dialog]')).toBeNull();
    expect(document.activeElement).toBe(document.getElementById('before'));
    await ctrlK(document.getElementById('before'));
    expect(box(p).value).toBe('');
    expect(opts(p)).toHaveLength(4);
    await ctrlK(box(p));
    expect(p.open).toBe(false);
    expect(onClose).toHaveBeenCalledTimes(2);
    expect(document.activeElement).toBe(document.getElementById('before'));
  });

  it('hidden keywords match too; focus comes back through a shadow root', async () => {
    document.body.innerHTML = `<div id="host"></div><li-command-palette><li-command value="ev" keywords="gigs shows">Events</li-command>
      <li-command value="gu">Guest list</li-command></li-command-palette>`;
    const host = document.getElementById('host').attachShadow({ mode: 'open' });
    host.innerHTML = '<button id="inner">In</button>';
    await settle();
    const p = document.querySelector('li-command-palette');
    host.getElementById('inner').focus();
    await ctrlK(document.body);
    await type(p, 'gigs');
    expect(opts(p)).toEqual(['Events']);
    await key(box(p), 'Escape');
    expect(host.activeElement).toBe(host.getElementById('inner'));
  });

  it('renders at most CAP scored rows (grouped rows kept); typing narrows the rest', async () => {
    const many = Array.from({ length: CAP + 12 }, (_, i) => `<li-command value="e${i}">Entry ${i}</li-command>`).join('');
    document.body.innerHTML = `<li-command-palette>${many}<li-command value="s" group="Search">Hit</li-command></li-command-palette>`;
    await settle();
    const p = document.querySelector('li-command-palette');
    await ctrlK(document.body);
    expect(opts(p)).toHaveLength(CAP + 1);
    expect(opts(p).at(-1)).toBe('Hit');
    expect($(p, '[role=status]').textContent).toBe('12 more: type to narrow');
    await type(p, 'entry 41');
    expect(opts(p)).toEqual(['Entry 41', 'Hit']);
    expect(cap([{ group: 'S' }, {}, {}], 1)).toHaveLength(2);
  });
});

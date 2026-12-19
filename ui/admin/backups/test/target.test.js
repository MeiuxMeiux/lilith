// HEARTH-08 backup folder: saving a folder needs one step-up, then "Saved to" shows
// <folder>/lilith-backups; a relative path shows the server's reason; empty = back to
// the built-in store (folder: null).
import { describe, expect, it } from 'vitest';
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
const q = (el, sel) => el.shadowRoot.querySelector(sel);
const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';
const folder = (el) => el.shadowRoot.querySelectorAll('li-input')[1];
const save = async (el, v) => ((folder(el).value = v), q(el, 'li-button[data-act="target"]').click(), await wait());

async function mount() {
  const s = server();
  const el = document.createElement('li-backups');
  el.stepUp = s.stepUp;
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

describe('li-backups folder target', () => {
  it('starts on the built-in store, kit input only', async () => {
    const { el } = await mount();
    expect(text(el, '[data-target]')).toBe('Built-in backups store');
    expect(folder(el).label).toBe('Backup folder');
    expect(el.shadowRoot.querySelector('input, select, button')).toBeNull();
  });

  it('saves a folder after one step-up and shows where backups go', async () => {
    const { el, s } = await mount();
    await save(el, '/media/usb ');
    expect(s.stepUps).toBe(1);
    const posts = s.calls.filter((c) => c.method === 'POST');
    expect(posts.map((c) => c.body)).toEqual([{ folder: '/media/usb' }, { folder: '/media/usb' }]);
    expect(text(el, '[data-result]')).toBe('Backups now go to /media/usb/lilith-backups.');
    expect(text(el, '[data-target]')).toBe('/media/usb/lilith-backups');
  });

  it('a relative path shows the reason; empty goes back to the built-in store', async () => {
    const { el, s } = await mount();
    await save(el, 'backups');
    expect(text(el, '[data-result]')).toBe('That folder cannot hold backups: folder must be an absolute path.');
    expect(s.target.kind).toBe('bucket');
    await save(el, '/media/usb');
    await save(el, '');
    expect(s.calls.at(-2).body).toEqual({ folder: null });
    expect(text(el, '[data-target]')).toBe('Built-in backups store');
  });
});

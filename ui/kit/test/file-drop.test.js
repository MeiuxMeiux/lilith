import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/FileDrop.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
const drop = (a = '') => mount(`<li-file-drop accept=".png,image/jpeg,text/*" max-size="10" ${a}></li-file-drop>`);
const zone = (d) => $(d, '[role=button]');
const file = (name, type, size = 4) => new File(['x'.repeat(size)], name, { type });

async function dropFiles(d, files) {
  const e = new Event('drop', { bubbles: true, cancelable: true });
  Object.defineProperty(e, 'dataTransfer', { value: { files } });
  zone(d).dispatchEvent(e);
  await settle();
  return e;
}

describe('li-file-drop', () => {
  it('focusable role=button zone described by a status region; hidden file input', async () => {
    const d = await drop();
    const z = zone(d);
    expect(z.tabIndex).toBe(0);
    expect(z.textContent.trim()).toBe('Drop files here or press Enter to browse');
    const st = d.shadowRoot.getElementById(z.getAttribute('aria-describedby'));
    expect(st.getAttribute('role')).toBe('status');
    const inp = $(d, 'input[type=file]');
    expect(inp.hidden).toBe(true);
    expect(inp.getAttribute('accept')).toBe('.png,image/jpeg,text/*');
  });

  it('Enter, Space and click open the browse dialog', async () => {
    const d = await drop();
    const spy = vi.spyOn($(d, 'input[type=file]'), 'click').mockImplementation(() => {});
    await key(zone(d), 'Enter');
    await key(zone(d), ' ');
    zone(d).click();
    await key(zone(d), 'a');
    expect(spy).toHaveBeenCalledTimes(3);
  });

  it('drop prechecks type and size, announces, emits files + rejected', async () => {
    const d = await drop('multiple');
    const onFiles = vi.fn();
    d.addEventListener('files', onFiles);
    const over = new Event('dragover', { bubbles: true, cancelable: true });
    zone(d).dispatchEvent(over);
    await settle();
    expect(over.defaultPrevented).toBe(true);
    expect(zone(d).classList.contains('over')).toBe(true);
    const e = await dropFiles(d, [file('a.PNG', ''), file('b.jpg', 'image/jpeg'), file('c.txt', 'text/plain'),
      file('d.exe', 'application/x-msdownload'), file('e.png', 'image/png', 50)]);
    expect(e.defaultPrevented).toBe(true);
    expect(zone(d).classList.contains('over')).toBe(false);
    const { files, rejected } = onFiles.mock.calls[0][0].detail;
    expect(files.map((f) => f.name)).toEqual(['a.PNG', 'b.jpg', 'c.txt']);
    expect(rejected).toEqual([{ name: 'd.exe', reason: 'type' }, { name: 'e.png', reason: 'size' }]);
    expect($(d, '[role=status]').textContent).toBe('3 files ready. Rejected d.exe: type not allowed; e.png: too large');
  });

  it('single mode keeps the first file; browse change runs the same precheck', async () => {
    const d = await drop();
    const onFiles = vi.fn();
    d.addEventListener('files', onFiles);
    await dropFiles(d, [file('a.png', 'image/png'), file('b.png', 'image/png')]);
    expect(onFiles.mock.calls[0][0].detail.rejected).toEqual([{ name: 'b.png', reason: 'count' }]);
    const inp = $(d, 'input[type=file]');
    Object.defineProperty(inp, 'files', { value: [file('z.gif', 'image/gif')], configurable: true });
    inp.dispatchEvent(new Event('change', { bubbles: true }));
    await settle();
    expect(onFiles.mock.calls[1][0].detail.rejected).toEqual([{ name: 'z.gif', reason: 'type' }]);
    expect($(d, '[role=status]').textContent).toBe('0 files ready. Rejected z.gif: type not allowed');
  });

  it('paste onto the focused zone runs the same precheck; a text-only paste is left alone', async () => {
    const d = await drop();
    const onFiles = vi.fn();
    d.addEventListener('files', onFiles);
    const paste = (files) => {
      const e = new Event('paste', { bubbles: true, cancelable: true });
      Object.defineProperty(e, 'clipboardData', { value: { files } });
      zone(d).dispatchEvent(e);
      return e;
    };
    expect(paste([]).defaultPrevented).toBe(false);
    expect(paste([file('p.png', 'image/png')]).defaultPrevented).toBe(true);
    await settle();
    expect(onFiles).toHaveBeenCalledTimes(1);
    expect(onFiles.mock.calls[0][0].detail.files.map((f) => f.name)).toEqual(['p.png']);
    expect($(d, 'input[type=file]').getAttribute('aria-label')).toBe('Drop files here or press Enter to browse');
  });

  it('disabled: out of tab order, aria-disabled, ignores keys and drops', async () => {
    const d = await drop('disabled');
    const onFiles = vi.fn();
    d.addEventListener('files', onFiles);
    const spy = vi.spyOn($(d, 'input[type=file]'), 'click').mockImplementation(() => {});
    expect(zone(d).tabIndex).toBe(-1);
    expect(zone(d).getAttribute('aria-disabled')).toBe('true');
    await key(zone(d), 'Enter');
    await dropFiles(d, [file('a.png', 'image/png')]);
    expect(spy).not.toHaveBeenCalled();
    expect(onFiles).not.toHaveBeenCalled();
  });
});

import { afterEach, describe, expect, it, vi } from 'vitest';
import '../src/index.js';
import { mockApi } from './mock.js';
import { cleanup, key, settle } from '../../../kit/test/helpers.js';

afterEach(() => (cleanup(), vi.restoreAllMocks()));
const wait = async () => {
  for (let i = 0; i < 6; i++) await settle();
};
const sr = (el, sel) => el.shadowRoot.querySelector(sel);
const field = (el, path) => {
  const [a, b] = path.split('.');
  const top = [...el.shadowRoot.querySelectorAll('li-plugin-setting')].find((f) => f.field?.path === a);
  return b ? [...top.shadowRoot.querySelectorAll('li-plugin-setting')].find((f) => f.field?.path === path) : top;
};
const change = async (node, detail) => (node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail })), await wait());
async function mount(plugin, api = mockApi()) {
  const el = document.createElement('li-admin-plugin-settings');
  el.api = api;
  if (plugin) el.setAttribute('plugin', plugin);
  document.body.append(el);
  await wait();
  return { el, api };
}
const kinds = (el) => [...el.shadowRoot.querySelectorAll('li-plugin-setting')].map((f) => sr(f, '.field').dataset.kind);
const act = (el, a) => sr(el, `li-button[data-act="${a}"]`);

describe('li-admin-plugin-settings', () => {
  it('two different schemas render with the same code', async () => {
    const a = await mount('nocturne-events');
    expect(kinds(a.el)).toEqual(['string', 'integer', 'string', 'boolean', 'enum', 'multi', 'secret']);
    expect(sr(field(a.el, 'venue'), 'li-input').getAttribute('hint') ?? sr(field(a.el, 'venue'), 'li-input').hint).toMatch(/event page/);
    expect(sr(field(a.el, 'days'), '[role=group]').getAttribute('aria-labelledby')).toBe('g');
    expect(field(a.el, 'days').shadowRoot.querySelectorAll('li-check').length).toBe(3);
    cleanup();
    const b = await mount('nocturne-guests');
    expect(kinds(b.el)).toEqual(['string', 'string', 'number', 'object', 'unsupported']);
    expect(sr(field(b.el, 'mail'), 'fieldset legend').textContent).toBe('Reminder mail');
    expect(sr(field(b.el, 'mail.smtp_password'), 'a[href="#/p/keys"]').textContent).toMatch(/in Keys/);
    expect(sr(field(b.el, 'layout'), '[role=note]').textContent).toMatch(/cannot be edited/);
  });

  it('validation errors show inline and block save', async () => {
    const { el, api } = await mount('nocturne-events');
    const cap = sr(field(el, 'capacity'), 'li-input');
    await change(cap, { value: '0' });
    expect(cap.getAttribute('error') ?? cap.error).toBe('Use 1 or more.');
    const nested = (await mount('nocturne-guests', api)).el;
    const hours = sr(field(nested, 'mail.hours_before'), 'li-input');
    await change(hours, { value: '99' });
    expect(hours.getAttribute('error') ?? hours.error).toBe('Use 72 or less.');
    act(el, 'save').click();
    await wait();
    expect(api.calls.filter((c) => c.method === 'PUT')).toEqual([]);
    expect(el.shadowRoot.querySelector('section > [role=status]:last-child').textContent).toMatch(/Fix the setting/);
    await change(cap, { value: '250' });
    expect(cap.getAttribute('error') ?? cap.error ?? '').toBe('');
    act(el, 'save').click();
    await vi.waitFor(() => expect(api.calls.some((c) => c.method === 'PUT')).toBe(true));
    const put = api.calls.find((c) => c.method === 'PUT');
    expect(put.body.settings).toMatchObject({ capacity: 250, theme: 'midnight' });
    expect(JSON.stringify(put.body)).not.toMatch(/LEAKED|ticketing_key/);
  });

  it('export file has no secret values; import ignores secret keys', async () => {
    const { el } = await mount('nocturne-guests');
    let text = '';
    el.addEventListener('settings-export', (e) => (text = e.detail.text));
    act(el, 'export').click();
    await wait();
    expect(JSON.parse(text).plugin).toBe('nocturne-guests');
    expect(text).not.toMatch(/LEAKED|smtp_password/);
    const file = new File([JSON.stringify({ plugin: 'nocturne-guests', settings: { plus_ones: 2, mail: { hours_before: 6, smtp_password: 'evil' } } })], 'g.json', { type: 'application/json' });
    sr(el, 'li-file-drop').dispatchEvent(new CustomEvent('files', { detail: { files: [file], rejected: [] } }));
    await vi.waitFor(() => expect(sr(el, 'section > [role=status]:last-child').textContent).toMatch(/Ignored 1 key.*mail\.smtp_password/));
    await wait();
    expect(sr(field(el, 'mail.hours_before'), 'li-input').value).toBe('6');
    act(el, 'export').click();
    await wait();
    expect(JSON.parse(text).settings).toMatchObject({ plus_ones: 2, mail: { hours_before: 6 } });
    expect(text).not.toMatch(/evil|smtp_password/);
  });

  it('keyboard: enum select and switch work by keys; plugin picker without an id', async () => {
    const { el, api } = await mount('');
    const pick = sr(el, 'li-select');
    expect(pick.getAttribute('label') ?? pick.label).toBe('Plugin');
    await change(pick, { value: 'nocturne-events' });
    const theme = sr(field(el, 'theme'), 'li-select');
    const box = sr(theme, '[role=combobox]');
    box.focus();
    await key(box, 'ArrowDown');
    expect(box.getAttribute('aria-expanded')).toBe('true');
    await key(box, 'Home');
    await key(box, 'Enter');
    await wait();
    const sw = sr(sr(field(el, 'waitlist'), 'li-switch'), '[role=switch]');
    await key(sw, ' ');
    act(el, 'save').click();
    await vi.waitFor(() => expect(api.calls.some((c) => c.method === 'PUT')).toBe(true));
    expect(api.calls.find((c) => c.method === 'PUT').body.settings).toMatchObject({ theme: 'dusk', waitlist: false });
  });

  it('renders li-* only: no <style>, no style=, no native select/checkbox/radio', async () => {
    const { el } = await mount('nocturne-guests');
    const roots = [el.shadowRoot, ...[...el.shadowRoot.querySelectorAll('li-plugin-setting')].flatMap((f) => [f.shadowRoot, ...[...f.shadowRoot.querySelectorAll('li-plugin-setting')].map((c) => c.shadowRoot)])];
    for (const r of roots) expect(r.querySelector('style, [style], select, input[type=checkbox], input[type=radio]')).toBeNull();
  });
});

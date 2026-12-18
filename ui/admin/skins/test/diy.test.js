// li-skin-diy against a mocked admin API (fixture product "Nocturne"): seeds -> derive
// preview + nudges -> set as default; mode default + visitor switch save as revisions.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { DERIVE, SETTINGS, previewSheet, settingsBody, startSeeds } from '../src/diy.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';

afterEach(cleanup);

const TOKENS = { bg: '#151018', text: '#f2eee6', surface: '#221a26', accent: '#c9a84c' };
function mockApi() {
  const api = { calls: [], rev: 1, settings: { default: { pack: 'vesper' }, mode_default: 'auto', user_choice: 'on' } };
  const log = (method, url, body) => api.calls.push({ method, url, body: structuredClone(body) });
  api.get = async (url) => (log('GET', url), { settings: structuredClone(api.settings), packs: [], rev: api.rev });
  api.post = async (url, body) => {
    log('POST', url, body);
    if (body.seeds.length < 2) throw Object.assign(new Error('Request failed (400).'), { status: 400 });
    const nudges = ['token muted lightened L 0.40->0.55 to reach 4.5:1 against bg'];
    return { dark: { tokens: { ...TOKENS, 'bad key': '#000000', x: 'red' }, nudges }, light: { tokens: { ...TOKENS, bg: '#fbf8f2' }, nudges: [] } };
  };
  api.put = async (url, body) => (log('PUT', url, body), (api.settings = body), { ok: true, rev: ++api.rev, settings: body });
  return api;
}
async function mount(api) {
  const el = document.createElement('li-skin-diy');
  el.api = api;
  document.body.append(el);
  await settle();
  expect(api.calls).toEqual([]); // quiet until opened
  [...el.shadowRoot.querySelectorAll('li-button')].find((b) => b.textContent.trim() === 'Use my own colours').click();
  for (let i = 0; i < 4; i++) await settle();
  return el;
}
const q = (el, sel) => el.shadowRoot.querySelector(sel);
const all = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
const button = (el, label) => all(el, 'li-button').find((b) => b.textContent.trim() === label);
const fire = async (node, detail) => {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail }));
  for (let i = 0; i < 3; i++) await settle();
};
const click = async (b) => {
  b.click();
  for (let i = 0; i < 3; i++) await settle();
};

describe('li-skin-diy', () => {
  it('previews derive() tokens for both modes with the nudge list, kit elements only', async () => {
    const api = mockApi();
    const el = await mount(api);
    expect(api.calls.map((c) => `${c.method} ${c.url}`)).toEqual([`GET ${SETTINGS}`, `POST ${DERIVE}`]);
    expect(all(el, 'li-color-wheel').map((w) => w.value)).toEqual(['#c9a84c', '#151018']);
    expect(all(el, '[data-mode]').length).toBe(2);
    expect(q(el, '[data-nudges="dark"]').textContent).toContain('muted lightened');
    expect(q(el, '[data-nudges="light"]').textContent).toContain('Nothing');
    expect(all(el, '.dark .tokens code:first-of-type').map((c) => c.textContent)).toEqual(['bg', 'text', 'surface', 'accent']);
    expect(el.shadowRoot.querySelector('style, [style], select, input')).toBeNull();
    expect(q(el, '[data-current]').textContent).toContain('vesper');
  });

  it('a wheel change re-derives; add/remove keeps 2..4 seeds', async () => {
    const api = mockApi();
    const el = await mount(api);
    await fire(all(el, 'li-color-wheel')[0], { value: '#3d8bff' });
    expect(api.calls.at(-1).body.seeds).toEqual(['#3d8bff', '#151018']);
    expect(button(el, 'Remove seed 1')).toBeUndefined();
    await click(button(el, 'Add a seed'));
    await click(button(el, 'Add a seed'));
    expect(all(el, 'li-color-wheel').length).toBe(4);
    expect(button(el, 'Add a seed')).toBeUndefined();
    await click(button(el, 'Remove seed 2'));
    expect(api.calls.at(-1).body.seeds).toEqual(['#3d8bff', '#151018', '#151018']);
  });

  it('set as default saves the seeds as a new revision; mode and switch keep the default', async () => {
    const api = mockApi();
    const el = await mount(api);
    await click(button(el, 'Set as default'));
    const put = api.calls.at(-1);
    expect(put).toMatchObject({ method: 'PUT', url: SETTINGS, body: { default: { seeds: ['#c9a84c', '#151018'] }, mode_default: 'auto', user_choice: 'on' } });
    expect(q(el, '[role=status]').textContent).toContain('revision 2');
    expect(q(el, '[data-current]').textContent).toContain('your own colours');
    await fire(q(el, 'li-radio-group'), { value: 'light' });
    expect(api.calls.at(-1).body).toEqual({ default: { seeds: ['#c9a84c', '#151018'] }, mode_default: 'light', user_choice: 'on' });
    await fire(q(el, 'li-switch'), { checked: false });
    expect(api.calls.at(-1).body.user_choice).toBe('off');
    expect(api.rev).toBe(4);
    await fire(q(el, "li-switch"), { checked: false });
    expect(api.rev).toBe(4); // no change, no revision
  });

  it('li-skin-builder shows the DIY panel only when the shell hands it .api', async () => {
    const b = document.createElement('li-skin-builder');
    document.body.append(b);
    await settle();
    expect(b.shadowRoot.querySelector('li-skin-diy')).toBeNull();
    b.api = mockApi();
    for (let i = 0; i < 4; i++) await settle();
    expect(b.shadowRoot.querySelector('li-skin-diy').api).toBe(b.api);
  });

  it('helpers: saved seeds reopen, bodies keep the current default, the sheet drops unsafe values', () => {
    const cur = { default: { seeds: ['#AABBCC', '#112233', 'nope'] }, mode_default: 'dark', user_choice: 'off' };
    expect(startSeeds(cur)).toEqual(['#aabbcc', '#112233']);
    expect(startSeeds({ default: { pack: 'vesper' } })).toEqual(['#c9a84c', '#151018']);
    expect(settingsBody(cur, { choice: true })).toEqual({ default: cur.default, mode_default: 'dark', user_choice: 'on' });
    const sheet = previewSheet({ dark: { tokens: { bg: '#000000', 'x;}': '#111111', y: 'url(a)' } }, light: { tokens: {} } });
    expect(sheet).toBe('.dark{--li-bg:#000000}.dark [data-t="bg"]{background:#000000}.light{}');
  });
});

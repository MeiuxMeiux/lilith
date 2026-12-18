// Waiver signing island (happy-dom, Nocturne fixture): compact SVG path, gating of the Sign
// button, typed-name keyboard path, per-dependent loop, refusals, no native choice controls.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import waiver, { spec } from '../waiver.js';
import { model, pathOf, svgOf } from '../waiver-pad.js';

const FIX = {
  slug: 'nocturne-run', title: 'Nocturne run release', n: 3, sha256: 'ab'.repeat(32), published_ms: 1,
  body_md: 'Runs happen at night along the river path.\n\n[initials] Medical care: staff may call for medical help.\n\n[initials] Photos: no photos without consent.',
};
const DEPS = [{ id: 'd1', name: 'Wren' }, { id: 'd2', name: 'Ash' }, { id: 'd3', name: 'Rook', signed: true, expires_ms: Date.UTC(2027, 5, 1) }];
const ATT = { kind: 'partner', label: 'My runner holds a current club pass', field_label: 'Club pass number', help: 'Shown on the back of the pass.', required: true };
let calls, answer;
const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
beforeEach(() => {
  calls = [];
  answer = () => json({ ok: true, id: 's1', n: 3, expires_ms: Date.UTC(2027, 11, 8) });
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    calls.push({ url, method: init.method || 'GET', headers: init.headers || {}, body: init.body && JSON.parse(init.body) });
    if ((init.method || 'GET') === 'GET') return json(FIX);
    return String(url).endsWith('/attest') ? json({ ok: true, id: 'a1' }) : answer();
  });
  document.body.innerHTML = '<section class="li-waiver" data-island="waiver" data-slug="nocturne-run" data-csrf="tok"><p>Read-only text</p></section>';
  const el = document.querySelector('section');
  el.dataset.dependents = JSON.stringify(DEPS);
  el.dataset.attest = JSON.stringify(ATT);
});
afterEach(() => { document.body.innerHTML = ''; });
// No layout in happy-dom: the text box is 900 tall in a 300 window, so reading needs a scroll.
const tall = (k, v) => Object.defineProperty(HTMLElement.prototype, k, { configurable: true, get() { return this.classList?.contains('li-waiver-text') ? v : 0; } });
tall('scrollHeight', 900);
tall('clientHeight', 300);

const flush = async () => { for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0)); };
const mount = async () => waiver(document.querySelector('[data-island=waiver]'));
const type = (i, v) => { i.value = v; i.dispatchEvent(new Event('input')); };
const scrollEnd = (api) => {
  document.querySelector('.li-waiver-text').scrollTop = 600;
  api.reader.look();
};
const sec = () => document.querySelector('.li-waiver-sign:not([hidden])');
const send = () => sec().querySelector('.li-waiver-send');
const fill = (s = sec()) => {
  for (const i of s.querySelectorAll('.li-waiver-initials')) type(i, 'WR');
  type(s.querySelector('[data-name]'), 'Morgan Vale');
  s.querySelector('.li-waiver-attest [role=switch]').click();
  type(s.querySelector('[data-attest]'), 'NP-0042');
};
const typed = (s = sec()) => s.querySelectorAll('[role=switch]')[0].click();

describe('waiver pad', () => {
  it('emits one compact relative path, never a bitmap', () => {
    expect(pathOf([[[10, 20], [12, 21], [12, 21], [9, 25]], [[40, 40]]])).toBe('M10 20l2 1-3 4M40 40l0 0');
    const m = model();
    m.start(1.4, 2.6); m.add(1.6, 2.4); m.add(5, 2.6);
    expect(m.strokes).toEqual([[[1, 3], [2, 2], [5, 3]]]);
    m.undo();
    expect(m.empty()).toBe(true);
    const svg = svgOf([[[1, 1], [3, 3]]], 600, 200);
    expect(svg).toMatch(/^<svg [^>]*viewBox="0 0 600 200"><path d="M1 1l2 2"/);
    expect(svg).not.toMatch(/data:|base64|<image/);
    expect(svgOf([], 1, 1)).toBe('');
  });
  it('spec: clauses from Markdown, dependents from the GET first, junk dropped', () => {
    expect(spec({ n: 1, body_md: '  ' })).toBeNull();
    const s = spec({ ...FIX, dependents: [{ id: {}, name: 'x' }, ...DEPS] });
    expect(s.deps.map((d) => d.id)).toEqual(['d1', 'd2', 'd3']);
    expect(s.clauses.map((c) => [c.id, c.initials, c.title])).toEqual([['c1', false, 'Runs happen at night along the river path'], ['c2', true, 'Medical care'], ['c3', true, 'Photos']]);
    expect(spec(FIX, { dataset: { dependents: '{bad' } }).deps).toEqual([]);
  });
});

describe('waiver island', () => {
  it('builds the flow: reader, done line, first step only, no native choice controls', async () => {
    const api = await mount();
    expect(api.steps.length).toBe(2);
    expect(document.querySelectorAll('.li-waiver-sign:not([hidden])').length).toBe(1);
    expect(document.querySelector('.li-waiver-done').textContent).toMatch(/Rook, valid until 2027-06-01/);
    expect(document.querySelector('select, input:not([type=text]), [type=checkbox], [type=radio], [style]')).toBeNull();
    for (const i of document.querySelectorAll('input')) expect(document.querySelector(`label[for="${i.id}"]`)).not.toBeNull();
    expect(document.querySelector('input[data-attest]').getAttribute('aria-describedby')).toBeTruthy();
    expect(document.querySelector('.li-waiver-pad').getAttribute('aria-label')).toMatch(/Signature pad/);
  });
  it('Sign stays disabled until read + initials + name + signature + attestation', async () => {
    const api = await mount();
    fill(); typed();
    expect(send().disabled).toBe(true); // not read yet
    scrollEnd(api);
    expect(send().disabled).toBe(false);
    type(sec().querySelector('.li-waiver-initials'), ' ');
    expect(send().disabled).toBe(true);
    type(sec().querySelector('.li-waiver-initials'), 'MV');
    typed(); // back to drawing: the pad is empty
    expect(send().disabled).toBe(true);
    const st = api.steps[0];
    st.pad.m.start(5, 5); st.pad.m.add(30, 9); st.update();
    expect(send().disabled).toBe(false);
    expect(st.body().sig_path).toBe('M5 5l25 4');
  });
  it('typed-name path signs by keyboard, then loops to the next dependent', async () => {
    const api = await mount();
    scrollEnd(api); fill(); typed();
    send().click();
    await flush();
    const [at, p] = calls.filter((c) => c.method === 'POST');
    expect(at.url).toBe('/p/waivers/api/attest');
    expect(at.body).toEqual({ dependent: 'd1', kind: 'partner', value: 'NP-0042' });
    expect(p.url).toBe('/p/waivers/api/docs/nocturne-run/sign');
    expect(p.headers['x-csrf-token']).toBe('tok');
    expect(p.body).toEqual({ n: 3, dependent: 'd1', typed_name: 'Morgan Vale', sig_path: '', initials: { c2: 'WR', c3: 'WR' } });
    expect(document.querySelector('.li-waiver-done').textContent).toMatch(/Wren, valid until 2027-12-08/);
    expect(sec().getAttribute('aria-label')).toBe('Sign for Ash');
    expect(document.activeElement).toBe(sec());
    fill(); typed(); send().click();
    await flush();
    expect(document.activeElement.className).toBe('li-waiver-fin');
  });
  it('a refusal stays on the step in plain words', async () => {
    answer = () => json({ ok: false, error: 'not_latest' }, 409);
    const api = await mount();
    scrollEnd(api); fill(); typed(); send().click();
    await flush();
    expect(sec().querySelector('[role=alert]').textContent).toMatch(/waiver changed/);
    expect(send().disabled).toBe(false);
  });
  it('signed out or a bad slug leaves the read-only markup', async () => {
    globalThis.fetch = vi.fn(async () => json({}, 401));
    expect(await mount()).toBeNull();
    expect(document.body.textContent).toBe('Read-only text');
    document.body.innerHTML = '<section data-island="waiver" data-slug="../x"></section>';
    expect(await mount()).toBeNull();
  });
});

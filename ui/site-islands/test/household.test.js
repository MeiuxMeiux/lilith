// Guardian portal island (happy-dom, Nocturne fixture on the DD-03 household contract):
// flags-only kid cards, birth-year listbox, sealed write-only notes, consented kid photo,
// contacts, pickup code shown once, refusals in plain words, no native choice controls.
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import household from '../household.js';
import { spec, years } from '../household-api.js';

const FIX = () => ({
  dependents: [
    { id: 'k1', display_name: 'Wren', birth_year: 2017, has_allergy: true, dietary: ['vegan', 'bogus'], has_notes: true, photo: null },
    { id: 'bad id!', display_name: 'Junk' },
  ],
  contacts: [{ id: 'c1', name: 'Morgan Vale', phone: '+1 555 010 2000', relation: 'Aunt' }],
  pickups: [{ id: 'p1', name: 'Ash Vale', relation: 'Uncle', has_photo: false, active: true }, { id: 'p2', name: 'Old', active: false }],
});
let calls, routes;
const json = (v, status = 200) => new Response(JSON.stringify(v), { status, headers: { 'content-type': 'application/json' } });
beforeEach(() => {
  calls = [];
  routes = { 'GET me': () => json(FIX()), 'POST dependents': () => json({ id: 'k2' }), 'PUT dependents/k1/notes': () => json({ ok: true }), 'POST contacts': () => json({ id: 'c2' }), 'DELETE contacts/c1': () => json({ ok: true }), 'POST pickups': () => json({ id: 'p3', code: 'NOCT-4821' }), 'POST pickups/p1/revoke': () => json({ ok: true }), 'POST dependents/k1/photo?consent=1': () => json({ ok: true }) };
  globalThis.fetch = vi.fn(async (url, init = {}) => {
    const key = `${init.method || 'GET'} ${String(url).replace('/p/household/api/', '')}`;
    calls.push({ key, headers: init.headers || {}, body: init.body });
    return (routes[key] || (() => json({ error: 'nope' }, 404)))();
  });
  document.body.innerHTML = '<section data-island="household" data-csrf="tok"><p class="li-hh-status">Sign in to manage your household.</p></section>';
});
afterEach(() => { document.body.innerHTML = ''; });
const flush = async () => { for (let i = 0; i < 6; i++) await new Promise((r) => setTimeout(r, 0)); };
const mount = async () => { const api = await household(document.querySelector('[data-island]'), new Date(Date.UTC(2026, 11, 8))); await flush(); return api; };
const $ = (s, r = document) => r.querySelector(s);
const $$ = (s, r = document) => [...r.querySelectorAll(s)];
const click = async (b) => { b.click(); await flush(); };
const type = (label, v, r = document) => { const l = $$('label', r).find((x) => x.textContent === label); const i = document.getElementById(l.htmlFor); i.value = v; return i; };
const btn = (t, r = document) => $$('button', r).find((b) => b.textContent === t);
const posts = () => calls.filter((c) => c.key !== 'GET me');

describe('household contract', () => {
  it('drops junk rows and unknown tags; inactive pickups hidden; birth years newest first', () => {
    const s = spec(FIX());
    expect(s.kids.map((k) => [k.id, k.dietary, k.allergy])).toEqual([['k1', ['vegan'], true]]);
    expect(s.pickups.map((p) => p.id)).toEqual(['p1']);
    expect(spec(null)).toEqual({ kids: [], contacts: [], pickups: [] });
    const y = years(new Date(Date.UTC(2026, 0, 1)));
    expect([y[0], y.at(-1), y.length]).toEqual([2026, 2008, 19]);
  });
});

describe('household island', () => {
  it('renders kid cards with flag chips only and no native choice controls', async () => {
    await mount();
    const card = $('[data-kid=k1]');
    expect($$('.li-hh-tag', card).map((t) => t.textContent)).toEqual(['Allergy', 'vegan', 'Notes on file']);
    expect(card.textContent).toMatch(/Born 2017/);
    expect($('.li-hh-notes', card).value).toBe('');
    expect($('select, input[type=checkbox], input[type=radio], input[type=file], input[type=date], input[type=time], [style]')).toBeNull();
    expect($('[data-pickup=p2]')).toBeNull();
  });

  it('adds a kid with a birth year picked from the listbox (keys + Enter)', async () => {
    await mount();
    type('First name or nickname', 'Rook');
    await click(btn('Add kid'));
    expect(posts()).toEqual([]);
    expect($('.li-hh-form .li-hh-status').textContent).toBe('Pick a birth year.');
    const pick = $('.li-hh-pick');
    await click(pick);
    const ul = $('[role=listbox]');
    expect(ul.hidden).toBe(false);
    for (const key of ['ArrowDown', 'ArrowDown', 'Enter']) ul.dispatchEvent(new KeyboardEvent('keydown', { key }));
    expect(pick.textContent).toBe('2024');
    expect(ul.hidden).toBe(true);
    await click($('.li-hh-chip[value=halal]'));
    await click(btn('Add kid'));
    const c = calls.find((x) => x.key === 'POST dependents');
    expect(JSON.parse(c.body)).toEqual({ display_name: 'Rook', birth_year: 2024, has_allergy: false, dietary: ['halal'] });
    expect(c.headers['x-csrf-token']).toBe('tok');
    expect($('[data-kid=k2]').textContent).toMatch(/Rook/);
  });

  it('sealed notes are write-only: the box clears after a save', async () => {
    await mount();
    const box = $('[data-kid=k1] .li-hh-notes');
    box.value = 'Peanut allergy, epipen in bag';
    await click(btn('Replace notes', $('[data-kid=k1]')));
    expect(JSON.parse(calls.find((x) => x.key === 'PUT dependents/k1/notes').body)).toEqual({ notes: 'Peanut allergy, epipen in bag' });
    expect(box.value).toBe('');
    expect($('[data-kid=k1]').textContent).not.toMatch(/epipen/);
  });

  it('a kid photo is refused until the consent switch is on', async () => {
    await mount();
    const card = $('[data-kid=k1]');
    const f = new File([new Uint8Array(8)], 'w.png', { type: 'image/png' });
    const dropIt = () => { const e = new Event('drop'); e.dataTransfer = { files: [f] }; $('.li-hh-drop', card).dispatchEvent(e); return flush(); };
    await dropIt();
    expect(calls.some((c) => c.key.includes('/photo'))).toBe(false);
    expect($('.li-hh-photo .li-hh-status', card).textContent).toMatch(/consent/);
    await click($('.li-hh-photo [role=switch]', card));
    await dropIt();
    const c = calls.find((x) => x.key === 'POST dependents/k1/photo?consent=1');
    expect(c.headers['content-type']).toBe('image/png');
  });

  it('pickup code is shown once, then gone for good', async () => {
    await mount();
    type('Name', 'Lark Vale', $('[aria-label="Add a pickup person"]'));
    await click(btn('Add pickup person'));
    expect($('[data-code]').textContent).toBe('NOCT-4821');
    expect(document.activeElement).toBe($('.li-hh-code'));
    await click(btn('I have saved it'));
    expect(document.body.textContent).not.toMatch(/NOCT-4821/);
    expect($('[data-pickup=p3]').textContent).toMatch(/Lark Vale/);
  });

  it('contacts: phone checked, add + remove; refusals in plain words', async () => {
    await mount();
    const form = $('[aria-label="Add a contact"]');
    type('Name', 'Sky', form);
    type('Phone', '12', form);
    await click(btn('Add contact'));
    expect(calls.some((c) => c.key === 'POST contacts')).toBe(false);
    type('Phone', '+1 555 010 3000', form);
    await click(btn('Add contact'));
    expect($('[data-contact=c2]').textContent).toMatch(/Sky/);
    await click($('[aria-label="Remove Morgan Vale"]'));
    expect($('[data-contact=c1]')).toBeNull();
    routes['POST pickups/p1/revoke'] = () => json({ error: 'not_guardian' }, 403);
    await click($('[aria-label="Revoke Ash Vale"]'));
    expect($('[data-pickup=p1]').textContent).toMatch(/cannot change that person/);
  });

  it('signed out: the server markup stays with the reason', async () => {
    routes['GET me'] = () => json({}, 401);
    expect(await mount()).toBeNull();
    expect($('.li-hh-status').textContent).toBe('Sign in to manage your household.');
    expect($('[data-island]').dataset.state).toBe('refused');
  });
});

// BURN-DOUBLE-A2-03: kid names in the Signed list, search by name, revoke with a reason,
// create an empty document, CSV of the rows shown, evidence-chain line.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa } from './helpers.js';
import { csvText, match, named, revoke, slug, whyManage } from '../src/manage.js';

afterEach(() => cleanup());
const signedView = async (opts) => {
  const m = await mount(opts);
  await pick(q(m.el, 'li-segmented[data-field="view"]'), 'signed');
  return m;
};
const names = (el) => qa(el, '[data-row] .k').map((n) => n.textContent);

describe('signed list: names, search, revoke', () => {
  it('shows kid names from Families and searches by them', async () => {
    const { el } = await signedView();
    expect(names(el)).toEqual(['Wren', 'Ash <b>x</b>']);
    await pick(q(el, 'li-input[data-field="q"]'), 'ash');
    expect(qa(el, '[data-row]').map((r) => r.dataset.row)).toEqual(['s2']);
    expect(q(el, '[data-names]')).toBeNull();
  });

  it('without the household permission it falls back to the signer and says so', async () => {
    const { el } = await signedView({ families: 403 });
    expect(names(el)).toEqual(['Morgan Vale', 'Morgan Vale']);
    expect(q(el, '[data-names="off"]').textContent).toMatch(/household view permission/);
    await pick(q(el, 'li-input[data-field="q"]'), 'morgan');
    expect(qa(el, '[data-row]').length).toBe(2);
  });

  it('revoke needs a reason; the row stays listed, marked', async () => {
    const { el, s } = await signedView();
    expect(q(el, '[data-row="s2"] [data-act="revoke"]')).toBeNull();
    await act(el, 'revoke', '[data-row="s1"]');
    expect(q(el, 'li-modal').label).toBe('Revoke waiver: Wren');
    expect(q(el, '[data-act="revoke-go"]').hasAttribute('disabled')).toBe(true);
    await pick(q(el, '[data-revoke] li-input[data-field="reason"]'), 'Signed for the wrong kid');
    await act(el, 'revoke-go');
    expect(s.revoked).toEqual([{ id: 's1', reason: 'Signed for the wrong kid' }]);
    expect(s.calls.find((c) => c.path.endsWith('/revoke')).headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, 'li-modal')).toBeNull();
    expect(q(el, '[data-row="s1"]').classList.contains('revoked')).toBe(true);
    expect(q(el, '[data-row="s1"] [data-revoked]')).not.toBeNull();
    expect(qa(el, '[data-row]').length).toBe(2);
  });

  it('api refuses an empty or long reason without a call; 409 has plain words', async () => {
    const { s } = await mount();
    await expect(revoke(s.api, 's1', '  ')).rejects.toThrow(/Say why/);
    await expect(revoke(s.api, 's1', 'x'.repeat(121))).rejects.toThrow(/under 120/);
    expect(s.calls.filter((c) => c.path.endsWith('/revoke'))).toEqual([]);
    const e = await revoke(s.api, 's2', 'again').catch((x) => x);
    expect(whyManage(e)).toBe('That waiver is already revoked.');
  });
});

describe('chain line, CSV, create', () => {
  it('says the chain is intact, broken, or unchecked', async () => {
    let { el } = await signedView();
    expect(q(el, '[data-chain]').dataset.chain).toBe('true');
    cleanup();
    ({ el } = await signedView({ chain: false }));
    expect(q(el, '[data-chain]').textContent).toMatch(/broken/);
    cleanup();
    ({ el } = await signedView({ chain: 403 }));
    expect(q(el, '[data-chain]').dataset.chain).toBe('unknown');
  });

  it('CSV of the rows shown, formula-safe', async () => {
    const { el } = await signedView();
    const a = q(el, 'a[data-act="csv"]');
    expect(a.getAttribute('download')).toBe('waivers-nocturne-run.csv');
    const text = decodeURIComponent(a.getAttribute('href').split(',').slice(1).join(','));
    expect(text.split('\n')[0]).toBe('"Name","Signer","Kid id","Version","Signed","Expires","Revoked"');
    expect(text).toMatch(/"Wren","Morgan Vale","k1","1","2026-10-02","2027-10-02","no"/);
    const evil = named([{ id: 'x', dependent: 'k9', signer: '=HYPERLINK("x")', version: 1, signed: '', expires: '', revoked: false }], null);
    expect(csvText(evil)).toMatch(/"'=HYPERLINK\(""x""\)"/);
    expect(match(evil, 'nobody')).toEqual([]);
  });

  it('empty state creates an empty document by title, no text', async () => {
    const { el, s } = await mount({ data: { docs: [] } });
    expect(q(el, '[data-act="create"]').hasAttribute('disabled')).toBe(true);
    await pick(q(el, 'li-input[data-field="title"]'), 'Trip Release 2027');
    await act(el, 'create');
    expect(s.created).toEqual([{ slug: 'trip-release-2027', title: 'Trip Release 2027', require_latest: true }]);
    expect(q(el, '[data-doc]').textContent).toBe('Trip Release 2027');
    expect(slug('  Été / Night run!! ')).toBe('ete-night-run');
  });
});

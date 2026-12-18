import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, pick, q, qa, wait } from './helpers.js';
import { diff } from '../src/diff.js';
import { docs, expiry } from '../src/api.js';

afterEach(() => cleanup());
const posts = (s) => s.calls.filter((c) => c.method === 'POST');

describe('li-admin-waivers', () => {
  it('lists versions newest first with the live one marked; editor starts from the live text', async () => {
    const { el } = await mount();
    expect(q(el, '[data-doc]').textContent).toBe('Nocturne run release');
    expect(qa(el, '[data-version]').map((r) => r.dataset.version)).toEqual(['2', '1']);
    expect(q(el, '[data-version="1"]').textContent).toMatch(/published 2026-10-01 \(live\), 365 days, a1a1a1/);
    expect(q(el, '[data-version="2"]').textContent).toMatch(/draft, until 2027-03-31/);
    expect(q(el, '[data-version="1"] [data-act="publish"]')).toBeNull();
    expect(q(el, 'textarea').value).toBe('Runs are at night.\nBring a lamp.');
  });

  it('Diff shows the change from the version before', async () => {
    const { el } = await mount();
    await act(el, 'diff', '[data-version="2"]');
    const rows = qa(el, '[data-diff="2"] [role=row]').map((r) => r.textContent);
    expect(rows).toEqual([' Runs are at night.', '-Bring a lamp.', '+Bring a headlamp.', '+[initials] Staff may call for help.']);
    expect(q(el, '[data-diff]').getAttribute('aria-label')).toBe('Changes in v2: 3 lines');
  });

  it('publish asks for a passkey once, then reloads with the new live version', async () => {
    const { el, s } = await mount();
    await act(el, 'publish', '[data-version="2"]');
    expect(s.asked).toBe(1);
    expect(s.published).toEqual([2]);
    expect(posts(s).every((c) => c.headers.get('x-csrf-token') === 'csrf-nocturne')).toBe(true);
    expect(q(el, '[data-version="2"]').textContent).toMatch(/\(live\)/);
  });

  it('a cancelled step-up publishes nothing and says so', async () => {
    const { el, s } = await mount({}, false);
    await act(el, 'publish', '[data-version="2"]');
    expect(s.published).toEqual([]);
    expect(q(el, '[role=alert]').textContent).toMatch(/cancelled, so nothing was published/);
  });

  it('save draft posts a new version with the chosen expiry', async () => {
    const { el, s } = await mount();
    const t = q(el, 'textarea');
    t.value = 'New text.';
    t.dispatchEvent(new Event('input'));
    await pick(q(el, 'li-segmented[data-field="kind"]'), 'season');
    await pick(q(el, 'li-date[data-field="end"]'), '2027-04-30');
    await act(el, 'save');
    expect(s.drafts).toEqual([{ body_md: 'New text.', season_end: '2027-04-30' }]);
    expect(qa(el, '[data-version]').length).toBe(3);
    await pick(q(el, 'li-segmented[data-field="kind"]'), 'days');
    await pick(q(el, 'li-input[data-field="days"]'), '0');
    await act(el, 'save');
    expect(q(el, '[role=alert]').textContent).toMatch(/1 to 3650/);
  });

  it('signed list filters by dependent and expiry and links each PDF', async () => {
    const { el, s } = await mount();
    await pick(q(el, 'li-segmented[data-field="view"]'), 'signed');
    expect(qa(el, '[data-row]').length).toBe(2);
    expect(q(el, '[data-row="s1"] a.pdf').getAttribute('href')).toBe('/p/waivers/api/admin/signatures/s1/pdf');
    expect(q(el, '[data-row="s2"]').classList.contains('revoked')).toBe(true);
    expect(q(el, 'b')).toBeNull();
    await pick(q(el, 'li-input[data-field="q"]'), 'wren');
    expect(qa(el, '[data-row]').map((r) => r.dataset.row)).toEqual(['s1']);
    await pick(q(el, 'li-segmented[data-field="expiry"]'), 'soon');
    expect(s.calls.filter((c) => c.path.endsWith('/signatures')).at(-1).q).toEqual({ doc: 'd1', q: '', expiry: 'soon' });
  });

  it('denied and empty states', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-state="denied"]').textContent).toMatch(/waivers permission/);
    cleanup();
    const e2 = await mount({ data: { docs: [] } });
    expect(q(e2.el, '[data-empty]')).not.toBeNull();
    await wait();
  });
});

describe('waivers data', () => {
  it('diff, docs cleaning and expiry checks', () => {
    expect(diff('a\nb', 'a\nc')).toEqual([{ op: ' ', text: 'a' }, { op: '-', text: 'b' }, { op: '+', text: 'c' }]);
    expect(docs({ docs: [{ id: '../x' }, { id: 'ok', versions: [{ n: 0 }, { n: 2 }, { n: 1 }] }] })[0].versions.map((v) => v.n)).toEqual([2, 1]);
    expect(expiry({ kind: 'days', days: '30' })).toEqual({ valid_days: 30 });
    expect(() => expiry({ kind: 'season', end: '' })).toThrow(/season end/);
  });
});

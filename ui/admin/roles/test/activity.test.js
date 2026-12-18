import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { mount, q, qa, wait } from './helpers.js';
import { csv, details, query } from '../src/audit.js';

afterEach(() => cleanup());
const show = async (el) => {
  const seg = q(el, 'li-segmented[data-field="view"]');
  seg.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value: 'activity' } }));
  await wait();
};
const audits = (s) => s.calls.filter((c) => c.url.startsWith('/admin/api/audit'));

describe('Activity view', () => {
  it('lists who did what with plain words, the chain line and no raw data', async () => {
    const { el } = await mount();
    await show(el);
    const items = qa(el, '[data-activity] li[data-seq]');
    expect(items.length).toBe(50);
    expect(items[0].dataset.seq).toBe('60');
    expect(items[1].textContent).toContain("Nocturne Owner changed someone's role");
    expect(items[1].textContent).toContain('editor -> admin');
    expect(q(el, '[data-chain]').textContent).toContain('all 60 entries check out');
    expect(q(el, 'h2').textContent).toBe('Activity');
  });

  it('Show older follows the cursor and appends without repeats', async () => {
    const { el, s } = await mount();
    await show(el);
    q(el, 'li-button[data-act="older"]').click();
    await wait();
    expect(audits(s).at(-1).url).toBe('/admin/api/audit?before=11');
    const seqs = qa(el, 'li[data-seq]').map((x) => Number(x.dataset.seq));
    expect(seqs.length).toBe(60);
    expect(new Set(seqs).size).toBe(60);
    expect(q(el, 'li-button[data-act="older"]')).toBeNull();
  });

  it('a filter asks the server again from the top', async () => {
    const { el, s } = await mount();
    await show(el);
    q(el, 'li-select[data-field="kind"]').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value: 'waivers.' } }));
    await wait();
    expect(audits(s).at(-1).url).toBe('/admin/api/audit?action=waivers.');
    expect(qa(el, 'li[data-action]').every((x) => x.dataset.action === 'waivers.publish')).toBe(true);
    expect(query({ person: 'p1', from: '2026-12-01', to: 'nope' })).toMatch(/^\/admin\/api\/audit\?person=p1&from=\d+$/);
  });

  it('CSV of the rows shown is formula-safe', async () => {
    const { el } = await mount();
    await show(el);
    const a = q(el, 'a[data-act="csv"]');
    expect(a.getAttribute('download')).toBe('activity.csv');
    const text = decodeURIComponent(a.getAttribute('href').split(',').slice(1).join(','));
    expect(text.split('\n')[0]).toBe('"When","Who","What","Target","Details"');
    expect(text).toContain(`"'=cmd"`);
    expect(details({ version: 3, role: 'x' })).toBe('version: 3, role: x');
    expect(csv({ cols: ['a'], rows: [['+1']] })).toBe(`"a"\n"'+1"\n`);
  });

  it('a 403 says no access', async () => {
    const { el } = await mount({ audit: 403 });
    await show(el);
    expect(q(el, '[data-activity] [data-state="denied"]')).not.toBeNull();
    expect(qa(el, 'li[data-seq]').length).toBe(0);
  });
});

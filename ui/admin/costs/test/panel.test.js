import { afterEach, describe, expect, it } from 'vitest';
import { readFileSync } from 'node:fs';
import '../src/index.js';
import { mockApi } from './mock.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';

afterEach(cleanup);
const NOV16 = Date.UTC(2026, 10, 16);
const wait = async () => {
  for (let i = 0; i < 6; i++) await settle();
};
const q = (el, sel) => el.shadowRoot.querySelector(sel);
const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
async function mount(api = mockApi(), now = NOV16) {
  const el = document.createElement('li-admin-costs');
  el.now = now;
  el.api = api;
  document.body.append(el);
  await wait();
  return { el, api };
}
const meter = (el, id) => q(el, `[data-meter="${id}"]`);
const click = async (el, act) => (q(el, `li-button[data-act="${act}"]`).click(), await wait());
const paste = async (el, text) => {
  const t = q(el, '#ci');
  t.value = text;
  t.dispatchEvent(new Event('input', { bubbles: true }));
  await click(el, 'ci');
};

describe('li-admin-costs', () => {
  it('shows ledger totals, badges and a fixed-clock forecast', async () => {
    const { el, api } = await mount();
    expect(q(el, 'h2').textContent).toBe('Costs: 2026-11');
    expect(q(el, '[data-total]').textContent).toBe('$4.34');
    const ai = meter(el, 'ai');
    expect(ai.querySelector('.big').textContent).toBe('$3.83');
    expect(ai.querySelector('.badge').dataset.level).toBe('70');
    expect(ai.querySelector('[data-forecast]').textContent).toMatch(/\$7\.66 \(on pace for at or over limit\)/);
    expect(meter(el, 'mail').textContent).toMatch(/500.*of 3,000 messages free tier/s);
    expect(meter(el, 'storage-a').querySelector('.badge').textContent).toBe('Reached 90%');
    expect(meter(el, 'storage-b').querySelector('.badge').className).toMatch(/\bover\b/);
    expect(api.calls.every((c) => c.method === 'GET')).toBe(true);
  });

  it('budget numbers link to Keys & budgets; there is no cap input', async () => {
    const { el } = await mount();
    const link = meter(el, 'ai').querySelector('a');
    expect(link.getAttribute('href')).toBe('#/p/keys');
    expect(link.textContent).toBe('$5.00 cap');
    expect(link.getAttribute('aria-label')).toMatch(/AI spend cap \$5\.00, change it in Keys/);
    expect(qa(el, 'li-input, input')).toHaveLength(0);
  });

  it('charts are inline SVG with a table fallback for screen readers', async () => {
    const { el } = await mount();
    const [usage, scopes] = qa(el, 'li-cost-chart');
    expect(q(usage, '.bars').getAttribute('aria-hidden')).toBe('true');
    expect(qa(usage, 'svg')).toHaveLength(5);
    expect(q(usage, 'svg .fill.notice').getAttribute('width')).toBe('76');
    expect(q(usage, 'line.today').getAttribute('x1')).toBe('50');
    const rows = qa(usage, '.sr table tbody tr').map((r) => [...r.children].map((c) => c.textContent));
    expect(rows[0]).toEqual(['AI spend', '$3.83 of $5.00', '76%', '$7.66']);
    expect(q(usage, '.sr table caption').textContent).toMatch(/Share of each limit/);
    expect(qa(scopes, '.sr table th[scope=row]').map((t) => t.textContent)).toEqual(['ai.images', 'ai.text', 'mail.send', 'storage.r2']);
  });

  it('a pasted CI report adds a meter; bad JSON gives a clear error', async () => {
    const { el } = await mount();
    await paste(el, '{"period": "2026-11", "minutes_used": 1800');
    expect(q(el, '#ci-err').textContent).toMatch(/not valid JSON/);
    expect(q(el, '#ci-err').getAttribute('role')).toBe('alert');
    expect(q(el, '#ci').getAttribute('aria-invalid')).toBe('true');
    expect(q(el, '#ci').getAttribute('aria-describedby')).toBe('ci-help ci-err');
    expect(meter(el, 'ci')).toBeNull();
    await paste(el, '{"period": "2026-11", "minutes_used": 1800, "minutes_included": 2000}');
    expect(q(el, '#ci-err').textContent).toBe('');
    const ci = meter(el, 'ci');
    expect(ci.querySelector('.badge').dataset.level).toBe('90');
    expect(ci.textContent).toMatch(/of 2,000 minutes included/);
    await click(el, 'ci-clear');
    expect(meter(el, 'ci')).toBeNull();
  });

  it('a load failure is reported, not thrown', async () => {
    const api = mockApi();
    api.get = async () => {
      throw new Error('The server could not be reached.');
    };
    const { el } = await mount(api);
    expect(q(el, '[role=status]').textContent).toBe('The server could not be reached.');
  });

  it('labels the paste box; 360 px layout collapses bars under their labels', () => {
    const css = readFileSync('components/costs.css', 'utf8');
    expect(css).toMatch(/minmax\(min\(100%, 15rem\), 1fr\)/);
    expect(css).toMatch(/@media \(max-width: 30rem\)[^}]*\.bar-row/);
  });
});

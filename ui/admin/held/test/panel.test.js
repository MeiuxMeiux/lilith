import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, mount, q, qa } from './helpers.js';
import { age } from '../src/api.js';

afterEach(() => cleanup());
const posts = (s) => s.calls.filter((c) => c.method === 'POST');

describe('li-admin-held', () => {
  it('lists open rows oldest first with reason, age and fields', async () => {
    const { el } = await mount();
    const rows = qa(el, '[data-row]');
    expect(rows.map((r) => r.dataset.row)).toEqual(['01A', '01B']);
    expect(rows[0].querySelector('.reason').textContent).toBe('too_fast');
    expect(rows[0].textContent).toMatch(/held 2 days ago/);
    expect(rows[1].textContent).toMatch(/held 3 hours ago/);
    expect([...rows[1].querySelectorAll('dt')].map((d) => d.textContent)).toEqual(['email', 'list']);
  });

  it('field values render as escaped text, never HTML', async () => {
    const { el } = await mount();
    const dd = qa(el, '[data-row="01A"] dd');
    expect(dd[0].textContent).toBe('<img src=x onerror=alert(1)>');
    expect(dd[1].textContent).toBe('<b>bold</b> & <script>x()</script>');
    expect(q(el, 'img, b, script')).toBeNull();
    expect(dd[1].innerHTML).toContain('&lt;b&gt;');
  });

  it('release asks first, posts with the CSRF header and drops the row', async () => {
    const { el, s } = await mount();
    await act(el, '01A', 'release');
    expect(posts(s)).toEqual([]);
    expect(q(el, '[data-row="01A"] [role=group]').textContent).toMatch(/runs once/);
    await act(el, '01A', 'confirm');
    expect(posts(s).map((c) => c.url)).toEqual(['/admin/api/held/01A/release']);
    expect(posts(s)[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(qa(el, '[data-row]').map((r) => r.dataset.row)).toEqual(['01B']);
    expect(q(el, '[role=status]').textContent).toBe('Released.');
  });

  it('discard posts discard-mark; cancel posts nothing', async () => {
    const { el, s } = await mount();
    await act(el, '01B', 'discard');
    await act(el, '01B', 'cancel');
    expect(posts(s)).toEqual([]);
    expect(q(el, '[data-row="01B"] li-button[data-act="discard"]')).not.toBeNull();
    await act(el, '01B', 'discard');
    expect(q(el, '[data-row="01B"] [role=group]').textContent).toMatch(/stays on record/);
    await act(el, '01B', 'confirm');
    expect(posts(s).map((c) => c.url)).toEqual(['/admin/api/held/01B/discard-mark']);
    expect(qa(el, '[data-row]').map((r) => r.dataset.row)).toEqual(['01A']);
  });

  it('a 409 on decide explains and drops the already-reviewed row', async () => {
    const { el } = await mount({ decision: 409 });
    await act(el, '01A', 'release');
    await act(el, '01A', 'confirm');
    expect(q(el, '[data-row="01A"]')).toBeNull();
    expect(q(el, '[role=status]').textContent).toMatch(/already reviewed/);
  });

  it('403 shows the No access state', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[data-state="denied"]').textContent).toMatch(/No access/);
    expect(q(el, '[data-row]')).toBeNull();
  });

  it('empty list shows the empty state', async () => {
    const { el } = await mount({ rows: [] });
    expect(q(el, '[data-state="empty"]').textContent).toMatch(/Nothing is held/);
  });

  it('age reads in plain words', () => {
    expect(age(1000, 1000 + 30_000)).toBe('just now');
    expect(age(0, 60_000)).toBe('1 minute ago');
    expect(age(0, 5 * 60_000)).toBe('5 minutes ago');
  });
});

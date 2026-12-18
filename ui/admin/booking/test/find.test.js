import { afterEach, describe, expect, it } from 'vitest';
import { csvText, find } from '../src/find.js';
import { request } from '../src/api.js';
import { act, change, mount, q, qa, text, type } from './helpers.js';
import { ASK, B, many } from './mock.js';

afterEach(() => document.body.replaceChildren());

const ids = (el) => qa(el, '[data-request]').map((n) => n.dataset.request);
const pick = (el, id) => change(q(el, `[data-request="${id}"] li-switch[data-pick]`), { checked: true });

describe('li-booking search, sort, export and bulk decline', () => {
  it('search (every word, any field) combines with the status filter and both sorts', async () => {
    const { el } = await mount({ extra: many(50) });
    expect(text(el, '[data-count]')).toBe('52 requests');
    await type(el, 'search', 'york hall');
    expect(ids(el)).toHaveLength(25);
    expect(text(el, '[data-count]')).toBe('25 of 52 requests');
    expect(ids(el)[0]).toBe('m1');
    await change(q(el, 'li-segmented[data-sort]'), { value: 'newest' });
    expect(ids(el)[0]).toBe('m49');
    await type(el, 'search', 'vault leeds wedding');
    expect(ids(el)).toEqual(['r1']);
    await change(q(el, 'li-segmented[data-filter]'), { value: 'held' });
    expect(ids(el)).toEqual([]);
    expect(text(el, '[data-empty]')).toContain('No held requests');
    await act(el, 'clear-filters');
    expect(q(el, 'li-input[data-field="search"]').value).toBe('');
    expect(ids(el)).toHaveLength(52);
  });

  it('exports the rows on screen; a cell starting with = is defused', async () => {
    const evil = { ...ASK, id: 'x1', name: '=HYPERLINK("http://x.test")', details: { message: '+1 cmd' } };
    const t = csvText(find([request(evil)], 'hyperlink'));
    expect(t.split('\n')[0]).toMatch(/^"Date","Time","Status","Name","Email","Phone"/);
    expect(t).toContain(`"'=HYPERLINK(""http://x.test"")"`);
    expect(t).toContain(`"'+1 cmd"`);
    const { el } = await mount({ extra: many(3) });
    await type(el, 'search', 'hall 2');
    const a = q(el, 'a[data-csv]');
    expect(a.getAttribute('download')).toBe('booking-requests.csv');
    expect(decodeURIComponent(a.getAttribute('href'))).toContain('"Guest 2"');
    expect(decodeURIComponent(a.getAttribute('href'))).not.toContain('Guest 1"');
  });

  it('Decline selected confirms (no mail), runs one at a time and lists each failure', async () => {
    const { el, s } = await mount({ extra: many(3), fail: ['m1'] });
    expect(q(el, '[data-bulk]')).toBeNull();
    for (const id of ['m0', 'm1', 'm2']) await pick(el, id);
    expect(text(el, '[data-bulk] [data-picked]')).toBe('3 selected');
    await act(el, 'decline-all');
    expect(text(el, '[data-confirm]')).toContain('No mail is sent');
    expect(s.calls.filter((c) => c.method === 'POST')).toHaveLength(0);
    await act(el, 'confirm-decline');
    expect(s.calls.filter((c) => c.method === 'POST').map((c) => c.url)).toEqual([`${B}/m0/decline`, `${B}/m1/decline`, `${B}/m2/decline`]);
    expect(s.sent).toHaveLength(0);
    expect(text(el, '[data-bulk-done]')).toBe('Declined 2. 1 did not move.');
    expect(qa(el, '[data-failed] li').map((n) => n.textContent)).toEqual([expect.stringMatching(/Guest 1.*already moved on/)]);
    expect(ids(el)).not.toContain('m0');
    expect(q(el, '[data-request="m1"] li-switch[data-pick]').checked).toBe(true);
    expect(text(el, '[data-bulk] [data-picked]')).toBe('1 selected');
  });

  it('a 403 on write fails every row with the role words, nothing moves', async () => {
    const { el } = await mount({ readOnly: true });
    await pick(el, 'r1');
    await act(el, 'decline-all');
    await act(el, 'confirm-decline');
    expect(text(el, '[data-failed]')).toContain('needs intake.manage');
    expect(ids(el)).toContain('r1');
  });

  it('accepted rows cannot be picked for decline', async () => {
    const { el } = await mount();
    await change(q(el, 'li-segmented[data-filter]'), { value: 'all' });
    expect(q(el, '[data-request="r3"] li-switch[data-pick]')).toBeNull();
    expect(q(el, '[data-request="r1"] li-switch[data-pick]')).not.toBeNull();
  });
});

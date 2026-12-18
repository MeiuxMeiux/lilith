// Faster triage: Open view by default, sort, Move to with only the moves legal for every
// picked ticket, ten tickets in one pass with a 409 that stays picked, no bulk without
// tickets.triage, and CSV cells that a spreadsheet never runs.
import { afterEach, describe, expect, it, vi } from 'vitest';
import { act, change, mount, q, qa, text, wait } from './helpers.js';
import { B } from './mock.js';
import { common, shown, sorted, table } from '../src/triage.js';
import { csv } from '../../reports/src/csv.js';

afterEach(() => (document.body.replaceChildren(), vi.restoreAllMocks()));
const ids = (el) => qa(el, '[data-row]').map((r) => r.dataset.row);
const tick = (el, id) => change(q(el, `[data-row="${id}"] li-check[data-select]`), { checked: true });
const opts = (el) => qa(el, 'li-select[data-field="to"] li-option').map((o) => o.getAttribute('value')).filter(Boolean);
const c = (n) => Array.from({ length: n }, () => ({ author: 'a', body: 'b', internal: false, at: 0 }));
const MIX = [
  { id: 9, status: 'triaged', created: 300, comments: c(1) },
  { id: 10, status: 'in_progress', created: 200, comments: c(5) },
  { id: 11, status: 'wontfix', created: 400 },
];

describe('triage logic', () => {
  const r = (id, status, created = 0, comments = 0, number = 1) => ({ id, status, created, comments, number });
  it('Open = new, triaged, in progress; sorts newest, oldest, most comments (ties newest)', () => {
    const rows = [r('a', 'new', 1, 2), r('b', 'resolved', 3), r('c', 'in_progress', 2, 2, 5), r('d', 'triaged', 2, 0, 9)];
    expect(shown(rows, 'open').map((x) => x.id)).toEqual(['a', 'c', 'd']);
    expect(sorted(rows).map((x) => x.id)).toEqual(['b', 'd', 'c', 'a']);
    expect(sorted(rows, 'oldest').map((x) => x.id)).toEqual(['a', 'c', 'd', 'b']);
    expect(sorted(rows, 'comments').map((x) => x.id)).toEqual(['c', 'a', 'b', 'd']);
  });
  it('common moves are the ones every picked status allows', () => {
    expect(common([])).toEqual([]);
    expect(common([r(1, 'new'), r(2, 'triaged')])).toEqual(['in_progress', 'resolved', 'wontfix']);
    expect(common([r(1, 'new'), r(2, 'triaged'), r(3, 'in_progress')])).toEqual(['resolved', 'wontfix']);
    expect(common([r(1, 'new'), r(2, 'resolved')])).toEqual(['triaged']);
    expect(common([r(1, 'triaged'), r(2, 'resolved')])).toEqual([]);
  });
});

describe('panel', () => {
  it('sort menu reorders the Open rows; Any status brings back the closed ones', async () => {
    const { el } = await mount({ extra: MIX });
    expect(ids(el)).toEqual(['9', '10', '7']);
    await change(q(el, 'li-select[data-field="sort"]'), { value: 'comments' });
    expect(ids(el)).toEqual(['10', '7', '9']);
    await change(q(el, 'li-select[data-field="sort"]'), { value: 'oldest' });
    expect(ids(el)).toEqual(['7', '10', '9']);
    await change(q(el, 'li-select[data-field="status"]'), { value: '' });
    expect(ids(el)).toEqual(['7', '8', '10', '9', '11']);
  });
  it('Move to offers only the moves legal for every picked ticket', async () => {
    const { el } = await mount({ extra: MIX });
    expect(q(el, 'li-select[data-field="to"]')).toBeNull();
    await tick(el, 7);
    expect(opts(el)).toEqual(['triaged', 'in_progress', 'resolved', 'wontfix']);
    await tick(el, 9);
    expect(opts(el)).toEqual(['in_progress', 'resolved', 'wontfix']);
    await tick(el, 10);
    expect(opts(el)).toEqual(['resolved', 'wontfix']);
    await change(q(el, 'li-select[data-field="status"]'), { value: '' });
    await tick(el, 11);
    expect(q(el, 'li-select[data-field="to"]')).toBeNull();
    expect(text(el, '[data-no-moves]')).toBe('No move fits every selected ticket.');
    expect(text(el, '[data-picked]')).toBe('4 selected');
  });
  it('ten tickets in one pass; the 409 row stays picked with its reason', async () => {
    const extra = Array.from({ length: 9 }, (_, i) => ({ id: 100 + i, created: 100 + i }));
    const { el, s } = await mount({ extra, stuck: [104] });
    await act(el, 'pick-all');
    expect(text(el, '[data-picked]')).toBe('10 selected');
    await change(q(el, 'li-select[data-field="to"]'), { value: 'triaged' });
    await act(el, 'move-all');
    for (let i = 0; i < 20 && !text(el, '[data-bulk-done]'); i++) await wait();
    const posts = s.calls.filter((x) => x.method === 'POST');
    expect(posts.length).toBe(10);
    expect(posts.every((x) => x.body.to === 'triaged' && x.headers.get('x-csrf-token') === 'csrf-nocturne')).toBe(true);
    expect(s.lines().at(-1)).toBe(`GET ${B}`);
    expect(text(el, '[data-bulk-done]')).toBe('Moved 9 of 10 to Triaged. 1 did not move and stay selected.');
    expect(text(el, '[data-failed-row="104"]')).toBe('#104 Ticket 104: It can no longer move to Triaged; it changed elsewhere.');
    expect(text(el, '[data-picked]')).toBe('1 selected');
    expect(qa(el, 'li-check[data-select]').filter((x) => x.checked).map((x) => x.closest('[data-row]').dataset.row)).toEqual(['104']);
    expect(qa(el, '[data-chip="triaged"]').length).toBe(9);
  });
  it('without tickets.triage: no bulk bar and no row picks', async () => {
    const { el } = await mount({ perms: ['tickets.view'], extra: MIX });
    expect(ids(el).length).toBe(3);
    expect(q(el, '[data-bulk-area]')).toBeNull();
    expect(q(el, 'li-check')).toBeNull();
  });
});

describe('csv', () => {
  it('formula titles are defused, quotes doubled; Export saves the rows on screen', async () => {
    const t = table([{ number: 3, title: '=HYPERLINK("http://x")', kind: 'bug', status: 'new', created: 0, comments: 1, shots: 0 }]);
    expect(csv(t)).toBe('"Number","Title","Kind","Status","Created","Comments","Screenshots"\n"3","\'=HYPERLINK(""http://x"")","Bug","New","","1","0"\n');
    const click = vi.spyOn(HTMLAnchorElement.prototype, 'click').mockImplementation(function () {
      click.saved = { href: this.href, download: this.download };
    });
    const { el } = await mount({ extra: [{ id: 12, title: '@SUM(A1)' }] });
    await act(el, 'csv');
    expect(click.saved.download).toBe('tickets.csv');
    const body = decodeURIComponent(click.saved.href.replace(/^data:text\/csv;charset=utf-8,/, ''));
    expect(body.split('\n').length).toBe(4);
    expect(body).toContain('"\'@SUM(A1)"');
    expect(body).not.toContain('Add dark schedule');
  });
});

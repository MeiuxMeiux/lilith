// The list and filter bar against the mock W7-05b server: exact fetch calls for open and
// each filter, rows with chips + counts, 403 = No access, no triage = no action buttons.
import { afterEach, describe, expect, it } from 'vitest';
import { act, change, key, mount, pick, q, qa, text, type } from './helpers.js';
import { B, NAV } from './mock.js';

afterEach(() => document.body.replaceChildren());

describe('list', () => {
  it('open = nav perms then the bare list, shown as Open (resolved 8 left out); chips and counts', async () => {
    const { el, s } = await mount({}, true);
    expect(s.lines()).toEqual([`GET ${NAV}`, `GET ${B}`]);
    expect(qa(el, '[data-row]').map((r) => r.dataset.row)).toEqual(['7']);
    expect(text(el, '[data-row="7"] li-button[data-act="open"]')).toBe('#41 Player stalls at midnight');
    expect(text(el, '[data-row="7"] [data-kind]')).toBe('Bug');
    expect(text(el, '[data-row="7"] [data-chip]')).toBe('New');
    expect(text(el, '[data-row="7"] [data-counts]')).toBe('2 comments, 2 screenshots');
    expect(text(el, '[data-pick]')).toBe('Pick a ticket to read it.');
    await change(q(el, 'li-select[data-field="status"]'), { value: '' });
    expect(s.lines().at(-1)).toBe(`GET ${B}`);
    expect(text(el, '[data-row="8"] [data-chip]')).toBe('Resolved');
  });
  it('status and kind menus refetch at once; search runs on the button and on Enter', async () => {
    const { el, s } = await mount();
    expect(qa(el, 'li-select[data-field="status"] li-option').map((o) => o.getAttribute('value'))).toEqual(['open', '', 'new', 'triaged', 'in_progress', 'resolved', 'wontfix']);
    await change(q(el, 'li-select[data-field="status"]'), { value: 'new' });
    await change(q(el, 'li-select[data-field="kind"]'), { value: 'bug' });
    await type(q(el, 'li-input[data-field="q"]'), ' midnight ');
    expect(s.lines()).toEqual([`GET ${B}?status=new`, `GET ${B}?status=new&kind=bug`]);
    await act(el, 'search');
    await key(q(el, 'li-input[data-field="q"]'), 'Enter');
    expect(s.lines().slice(2)).toEqual([`GET ${B}?status=new&kind=bug&q=midnight`, `GET ${B}?status=new&kind=bug&q=midnight`]);
    expect(qa(el, '[data-row]').map((r) => r.dataset.row)).toEqual(['7']);
    await change(q(el, 'li-select[data-field="status"]'), { value: 'triaged' });
    expect(text(el, '[data-empty]')).toBe('No tickets match.');
  });
  it('a 403 on open is No access', async () => {
    const { el } = await mount({ denied: true });
    expect(q(el, '[data-state="denied"]')).not.toBeNull();
    expect(q(el, '[data-list]')).toBeNull();
    expect(q(el, '[data-filters]')).toBeNull();
  });
});

describe('perms', () => {
  it('without tickets.triage: detail readable, no status, hide or comment controls', async () => {
    const { el, s } = await mount({ perms: ['tickets.view'] });
    await pick(el, s);
    expect(q(el, '[data-detail="7"]')).not.toBeNull();
    expect(q(el, '[data-moves]')).toBeNull();
    expect(q(el, '[data-reply]')).toBeNull();
    const acts = qa(el, '[data-detail] li-button').map((b) => b.dataset.act);
    expect(acts.filter((a) => !['copy', 'shot'].includes(a))).toEqual([]);
  });
  it('with tickets.triage: only the allowed moves for the status, plus Hide', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    expect(qa(el, '[data-moves] li-button').map((b) => b.dataset.act)).toEqual(['to-triaged', 'to-in_progress', 'to-resolved', 'to-wontfix', 'hide']);
    await pick(el, s, 8);
    expect(qa(el, '[data-moves] li-button').map((b) => b.dataset.act)).toEqual(['to-triaged', 'hide']);
  });
});

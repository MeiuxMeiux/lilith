// The panel against the mock W7-04a server: exact fetch calls for open, expand, select,
// publish/schedule and restore; status buttons only with content.publish; the preview
// iframe's exact sandbox; 403 = No access.
import { afterEach, describe, expect, it } from 'vitest';
import { act, change, mount, pick, q, qa, text } from './helpers.js';
import { B, NAV } from './mock.js';

afterEach(() => document.body.replaceChildren());
const page = [`GET ${B}/2`, `GET ${B}/2/history`];

describe('tree', () => {
  it('open = nav perms then the root level; status chips per node', async () => {
    const { el, s } = await mount({}, true);
    expect(s.lines()).toEqual([`GET ${NAV}`, `GET ${B}?parent=`]);
    expect(qa(el, '[data-tree] [data-node]').map((n) => n.dataset.node)).toEqual(['1', '2']);
    expect(text(el, '[data-node="1"] [data-chip]')).toBe('Published');
    expect(text(el, '[data-node="2"] [data-chip]')).toBe('Draft');
    expect(q(el, '[data-node="1"] li-button[data-act="expand"]')).toBeNull();
    expect(text(el, '[data-pick]')).toBe('Pick a page to edit it.');
  });

  it('expand fetches children once; collapse and re-expand reuse them', async () => {
    const { el, s } = await mount();
    await act(el, 'expand', '[data-node="2"]');
    expect(s.lines()).toEqual([`GET ${B}?parent=2`]);
    expect(qa(el, '[data-depth="1"] [data-chip]').map((c) => c.textContent)).toEqual(['Scheduled', 'Archived']);
    await act(el, 'expand', '[data-node="2"]');
    expect(q(el, '[data-depth="1"]')).toBeNull();
    await act(el, 'expand', '[data-node="2"]');
    expect(s.lines()).toEqual([`GET ${B}?parent=2`]);
    expect(qa(el, '[data-depth="1"] [data-node]').length).toBe(2);
  });

  it('a 403 on open is No access', async () => {
    const { el } = await mount({ denied: true });
    expect(q(el, '[data-state="denied"]')).not.toBeNull();
    expect(q(el, '[data-tree]')).toBeNull();
  });
});

describe('page', () => {
  it('select = GET page + history; preview iframe is sandboxed without scripts', async () => {
    const { el, s } = await mount();
    await act(el, 'open', '[data-node="2"]');
    expect(s.lines()).toEqual(page);
    const f = q(el, 'iframe[data-preview]');
    expect(f.getAttribute('sandbox')).toBe('');
    expect(f.getAttribute('src')).toBe(`${B}/2/preview`);
    expect(qa(el, '[data-history] [data-rev]').map((r) => r.dataset.rev)).toEqual(['3', '2']);
    expect(q(el, '[data-rev="3"] [data-current]')).not.toBeNull();
  });

  it('an editor without content.publish sees no status buttons', async () => {
    const { el, s } = await mount({ perms: ['content.view', 'content.edit'] });
    await pick(el, s);
    expect(q(el, '[data-status]')).toBeNull();
    for (const a of ['publish', 'schedule', 'archive', 'draft']) expect(q(el, `li-button[data-act="${a}"]`)).toBeNull();
    expect(q(el, '[data-editor]')).not.toBeNull();
  });

  it('publish and archive: one POST each, chip follows in the tree', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await act(el, 'publish', '[data-status]');
    await act(el, 'archive', '[data-status]');
    expect(s.lines()).toEqual([`POST ${B}/2/status`, `POST ${B}/2/status`]);
    expect(s.calls.map((c) => c.body)).toEqual([{ to: 'published' }, { to: 'archived' }]);
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(text(el, '[data-node="2"] [data-chip]')).toBe('Archived');
    expect(text(el, '[data-status] [data-chip]')).toBe('Archived');
  });

  it('schedule sends at_ms from the day + local time pickers; no day or a past one sends nothing', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await act(el, 'schedule');
    expect(s.lines()).toEqual([]);
    expect(text(el, '[data-err="at"]')).toBe('Pick a day.');
    await change(q(el, 'li-date[data-field="at-date"]'), { value: '2001-01-01' });
    await act(el, 'schedule');
    expect(s.lines()).toEqual([]);
    expect(text(el, '[data-err="at"]')).toMatch(/future/);
    await change(q(el, 'li-date[data-field="at-date"]'), { value: '2099-12-01' });
    await change(q(el, 'li-time[data-field="at-time"]'), { value: '09:30' });
    await act(el, 'schedule');
    expect(s.calls.map((c) => c.body)).toEqual([{ to: 'scheduled', at_ms: new Date(2099, 11, 1, 9, 30).getTime() }]);
    expect(q(el, 'li-input[data-field="at"]')).toBeNull(); // no free-text date field
  });

  it('restore asks first, then POST restore + reload page and history; new preview', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    const before = q(el, 'iframe[data-preview]');
    await act(el, 'restore', '[data-rev="2"]');
    expect(s.lines()).toEqual([]);
    await act(el, 'cancel', '[data-rev="2"]');
    await act(el, 'restore', '[data-rev="2"]');
    await act(el, 'confirm', '[data-rev="2"]');
    expect(s.lines()).toEqual([`POST ${B}/2/restore`, ...page]);
    expect(s.calls[0].body).toEqual({ rev: 2 });
    expect(text(el, '[data-result]')).toBe('Restored revision 2 as revision 4.');
    expect(q(el, '[data-rev="4"] [data-current]')).not.toBeNull();
    expect(text(el, '[data-rev="4"] [data-from]')).toBe('restored from 2');
    expect(q(el, 'iframe[data-preview]')).not.toBe(before);
  });

  it('a refused transition (409 bad_transition) is explained, never treated as stale', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await act(el, 'archive', '[data-status]');
    await change(q(el, 'li-date[data-field="at-date"]'), { value: '2099-01-01' });
    await act(el, 'schedule');
    expect(text(el, '[data-err="general"]')).toBe('A archived page cannot move to scheduled directly.');
    expect(q(el, '[data-err="stale"]')).toBeNull();
    expect(text(el, '[data-status] [data-chip]')).toBe('Archived');
  });
});

import { afterEach, describe, expect, it } from 'vitest';
import { client } from '../../shell/src/api.js';
import { csvText, reason, shown } from '../src/outbox.js';
import { json } from './mock.js';
import { q, qa, wait } from './helpers.js';

afterEach(() => document.body.replaceChildren());

const m = (id, status, error = null, subject = `Mail ${id}`, to = 'a***@n***') => ({ id, stream: 'transactional', status, subject, to, last_error: error, created_ms: id });
const ROWS = [
  m(1, 'sent'),
  m(2, 'held', 'test mode: recipient not on the allowlist', 'Booking confirmed'),
  m(3, 'held', 'ledger refused: over cap'),
  m(4, 'failed', 'suppressed', '=SUM(A1)'),
  m(5, 'failed', '550 mailbox unknown'),
  m(6, 'queued'),
  m(7, 'bouncing', null),
];

async function mount(items = ROWS, status = 200) {
  const api = client({ fetch: async () => (status === 200 ? json({ items }) : json({ error: 'forbidden' }, status)), csrf: () => 'x' });
  const el = document.createElement('li-mail-outbox');
  el.api = api;
  document.body.append(el);
  await wait();
  return el;
}
const rows = (el) => qa(el, '[data-out]').map((n) => n.dataset.out);
const set = async (node, detail, ev = 'change') => {
  if (ev === 'input') (node.value = detail), node.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  else node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail }));
  await wait();
};

describe('outbox words', () => {
  it('explains each status in plain words, unknown ones included', () => {
    expect(reason(ROWS[0])).toBe('');
    expect(reason({ ...ROWS[1], error: ROWS[1].last_error })).toMatch(/^Test mode is on/);
    expect(reason({ ...ROWS[2], error: ROWS[2].last_error })).toMatch(/\$0 cap/);
    expect(reason({ ...ROWS[3], error: 'suppressed' })).toMatch(/asked for no mail or bounced/);
    expect(reason({ ...ROWS[4], error: '550 mailbox unknown' })).toBe('The mail service refused it: 550 mailbox unknown');
    expect(reason({ status: 'queued' })).toMatch(/^Waiting/);
    expect(reason({ status: 'bouncing' })).toBe('This status is not known here.');
  });

  it('CSV keeps addresses masked and defuses formula cells', () => {
    const t = csvText(shown(ROWS.map((r) => ({ ...r, error: r.last_error })), 'failed'));
    expect(t).toContain('"a***@n***"');
    expect(t).toContain(`"'=SUM(A1)"`);
    expect(t.split('\n')).toHaveLength(4);
  });
});

describe('li-mail-outbox', () => {
  it('filters by status, searches subject or address and says why', async () => {
    const el = await mount();
    expect(rows(el)).toEqual(['1', '2', '3', '4', '5', '6', '7']);
    await set(q(el, 'li-segmented[data-state]'), { value: 'held' });
    expect(rows(el)).toEqual(['2', '3']);
    expect(q(el, '[data-out="2"] [data-why]').textContent).toMatch(/Test mode is on/);
    await set(q(el, 'li-input[data-field="search"]'), 'booking', 'input');
    expect(rows(el)).toEqual(['2']);
    await set(q(el, 'li-segmented[data-state]'), { value: 'all' });
    expect(q(el, '[data-out="2"] .addr').textContent).toBe('a***@n***');
    await set(q(el, 'li-input[data-field="search"]'), 'nothing-like-this', 'input');
    expect(q(el, '[data-out-empty]').textContent).toMatch(/No mail matches/);
    expect(q(el, 'a[data-csv]')).toBeNull();
    expect(q(el, '[data-unknown]')).toBeNull();
  });

  it('marks an unknown status, says when the list is partial, and exports', async () => {
    const el = await mount();
    expect(q(el, '[data-out="7"] [data-why]').textContent).toBe('This status is not known here.');
    expect(q(el, '[data-partial]')).toBeNull();
    expect(q(el, 'a[data-csv]').getAttribute('download')).toBe('outbox.csv');
    document.body.replaceChildren();
    const full = await mount(Array.from({ length: 50 }, (_, i) => m(i + 1, 'sent')));
    expect(q(full, '[data-partial]').textContent).toMatch(/latest 50/);
  });

  it('empty and 403', async () => {
    expect(q(await mount([]), '[data-out-empty]').textContent).toBe('Nothing sent yet.');
    document.body.replaceChildren();
    expect(q(await mount(ROWS, 403), '[data-out-err]').textContent).toMatch(/No access/);
  });
});

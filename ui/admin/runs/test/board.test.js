import { afterEach, describe, expect, it } from 'vitest';
import '../src/board.js';
import { cleanup } from '../../../kit/test/helpers.js';
import { csv, board, filter, missing } from '../src/board_api.js';
import { act, pick, q, qa, wait } from './helpers.js';
import { boardServer, ROWS, CHECKS } from './board_mock.js';

afterEach(() => cleanup());
const fire = async (node, detail) => (node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail })), await wait());
async function mount(opts = {}, step = true) {
  const s = boardServer(opts);
  const el = document.createElement('li-runs-board');
  s.asked = 0; s.saved = [];
  Object.assign(el, { run: 'r1', api: s.api, stepUp: async () => (s.asked++, (s.steppedUp = step), step), save: (n, t) => s.saved.push([n, t]) });
  document.body.append(el);
  await wait();
  return { el, s };
}

describe('board contract', () => {
  const b = board({ run: { id: 'r1' }, checks: CHECKS(), rows: ROWS() });
  it('drops junk rows and hidden checks; required checks gate', () => {
    expect(b.rows.map((r) => r.seat)).toEqual(['s1', 's2', 's3', 's4']);
    expect(b.checks.map((c) => c.id)).toEqual(['waiver', 'member', 'contact']);
    expect(missing(b.rows[0], b.checks).map((c) => c.id)).toEqual(['member']);
    expect(filter(b.rows, b.checks, 'checks').map((r) => r.seat)).toEqual(['s1', 's2', 's4']);
    expect(filter(b.rows, b.checks, 'unpaid').map((r) => r.seat)).toEqual(['s1', 's2']);
  });
  it('CSV escapes formulas, quotes and commas', () => {
    const t = csv(b);
    expect(t.split('\r\n')[0]).toBe('Child,Guardian,Status,Paid,Method,Paid cents,Total cents,Our waiver,Membership confirmed,Emergency contact,Override');
    expect(t).toContain(`"'=HYPERLINK(""x"")","Pat, ""Quote"" Lee"`);
  });
});

describe('li-runs-board', () => {
  it('rows are kids, columns paid + each check, with who/when', async () => {
    const { el } = await mount();
    expect(qa(el, '[data-seat]').map((n) => n.dataset.seat)).toEqual(['s1', 's2', 's3', 's4']);
    expect(qa(el, '[data-seat=s1] li-toggle').map((n) => n.dataset.check)).toEqual(['waiver', 'member', 'contact']);
    expect(q(el, '[data-seat=s1] li-toggle[data-check=waiver]').pressed).toBe(true);
    expect(q(el, '[data-seat=s1] [data-by=waiver]').textContent).toContain('Dee Staff');
    expect(q(el, '[data-seat=s1] [data-need]').textContent).toContain('Membership confirmed');
    expect(q(el, '[data-seat=s4] [data-paid]').dataset.paid).toBe('credit');
  });
  it('one tap flips a check and the server row wins', async () => {
    const { el, s } = await mount();
    await fire(q(el, '[data-seat=s1] li-toggle[data-check=member]'), { pressed: true });
    expect(s.calls.at(-1)).toMatchObject({ path: '/p/runs/api/admin/seats/s1/checks/member', method: 'POST', body: { ok: true } });
    expect(s.calls.at(-1).headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[data-seat=s1] [data-by=member]').textContent).toContain('You');
  });
  it('filters, select all shown, bulk set a check', async () => {
    const { el, s } = await mount();
    await pick(q(el, 'li-segmented[data-field=filter]'), 'unpaid');
    expect(qa(el, '[data-seat]').map((n) => n.dataset.seat)).toEqual(['s1', 's2']);
    await fire(q(el, 'li-check[data-field=all]'), { checked: true });
    await pick(q(el, 'li-segmented[data-field=bulk-check]'), 'contact');
    await act(el, 'bulk-on');
    expect(s.calls.find((c) => c.path.endsWith('/board/bulk')).body).toEqual({ seats: ['s1', 's2'], check: 'contact', ok: true });
    expect(q(el, '[role=status]').textContent).toBe('Set Emergency contact for 2 children.');
  });
  it('mark paid and override with a logged reason', async () => {
    const { el, s } = await mount();
    await act(el, 'pay', '[data-seat=s2]');
    expect(q(el, '[data-seat=s2] li-input[data-field=amount]').value).toBe('50');
    await act(el, 'send', '[data-seat=s2]');
    expect(s.calls.find((c) => c.path.endsWith('/s2/paid')).body).toEqual({ method: 'cash', amount: 5000, note: '' });
    expect(q(el, '[data-seat=s2] [data-paid]').dataset.paid).toBe('paid');
    await act(el, 'override', '[data-seat=s1]');
    await act(el, 'send', '[data-seat=s1]');
    expect(q(el, '[data-seat=s1] [role=alert]').textContent).toContain('Say why');
    await pick(q(el, '[data-seat=s1] li-input[data-field=note]'), 'Called the venue, member ok');
    await act(el, 'send', '[data-seat=s1]');
    expect(q(el, '[data-seat=s1] [data-override]').textContent).toContain('Called the venue');
  });
  it('finds by child or guardian name and sorts by name, status or balance', async () => {
    const { el } = await mount();
    const seats = () => qa(el, '[data-seat]').map((n) => n.dataset.seat);
    const box = q(el, 'li-input[data-field=find]');
    box.value = 'morgan'; box.dispatchEvent(new Event('input', { bubbles: true, composed: true })); await wait();
    expect(seats()).toEqual(['s1', 's2']);
    await fire(box, { value: 'sol' });
    expect(seats()).toEqual(['s3']);
    await fire(box, { value: '' });
    await pick(q(el, 'li-segmented[data-field=sort]'), 'name');
    expect(seats()).toEqual(['s4', 's2', 's3', 's1']);
    await pick(q(el, 'li-segmented[data-field=sort]'), 'status');
    expect(seats()).toEqual(['s4', 's2', 's1', 's3']);
    await pick(q(el, 'li-segmented[data-field=sort]'), 'balance');
    expect(seats()).toEqual(['s1', 's2', 's4', 's3']);
    await pick(q(el, 'li-segmented[data-field=filter]'), 'unpaid');
    expect(seats()).toEqual(['s1', 's2']);
  });
  it('names kids and guardians from households; ids stay when that is refused', async () => {
    const { el } = await mount({ named: true });
    expect(q(el, '[data-seat=s5] li-check').label).toBe('Juniper');
    expect(q(el, '[data-seat=s5]').textContent).toContain('Robin Ames');
    await fire(q(el, 'li-input[data-field=find]'), { value: 'junip' });
    expect(qa(el, '[data-seat]').map((n) => n.dataset.seat)).toEqual(['s5']);
    await fire(q(el, '[data-seat=s5] li-toggle[data-check=waiver]'), { pressed: true });
    expect(q(el, '[data-seat=s5] li-check').label).toBe('Juniper');
  });
  it('exports the shown rows (or the picked ones) as CSV', async () => {
    const { el, s } = await mount();
    await pick(q(el, 'li-segmented[data-field=filter]'), 'confirmed');
    await act(el, 'export');
    expect(s.saved[0][0]).toBe('board-r1.csv');
    expect(s.saved[0][1].trim().split('\r\n')).toHaveLength(2);
  });
  it('check editor adds a check and saves the list', async () => {
    const { el, s } = await mount();
    await act(el, 'checks');
    expect(qa(el, '[data-check-row]')).toHaveLength(4);
    await pick(q(el, '[data-checks-editor] li-input[data-field=new]'), 'Photo ID seen');
    await act(el, 'add-check');
    await fire(q(el, '[data-check-row=old] li-switch[data-field=on]'), { checked: true });
    await act(el, 'save-checks');
    const put = s.calls.find((c) => c.method === 'PUT').body.checks;
    expect(put.at(-1)).toEqual({ label: 'Photo ID seen', required: false, on: true });
    expect(put.find((c) => c.id === 'old').on).toBe(true);
    expect(qa(el, '[data-seat=s1] li-toggle')).toHaveLength(5);
  });
  it('a failed load says why', async () => {
    const { el } = await mount({ status: 403 });
    expect(q(el, '[role=alert]').textContent).toBe('You do not have permission for runs.');
  });
});

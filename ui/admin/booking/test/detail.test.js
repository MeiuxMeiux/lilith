import { afterEach, describe, expect, it } from 'vitest';
import { act, mount, q, qa, text, type, wait } from './helpers.js';
import { B } from './mock.js';

afterEach(() => document.body.replaceChildren());

const card = (id) => `[data-request="${id}"]`;
const open = (el, id) => act(el, 'details', card(id));
const rows = (el, sel) => qa(el, `[data-detail] ${sel}`).map((n) => n.textContent.trim());

describe('li-booking request details', () => {
  it('shows every submitted field, the full log, notes, changes and the guest texts', async () => {
    const { el, s } = await mount();
    await open(el, 'r1');
    expect(s.calls.map((c) => c.url)).toEqual([`${B}/r1`, `${B}/r1/changes`, `${B}/r1/thread`]);
    const f = rows(el, '[data-field-row]');
    expect(f.slice(0, 3)).toEqual(['Phone+44 7700 900123', 'VenueThe Vault', 'CityLeeds']);
    expect(f).toContain('Guests120');
    expect(f).toContain('Budget£900');
    expect(f.at(-1)).toBe('MessageWedding, 120 guests.');
    expect(text(el, '[data-detail] [data-contact]')).toContain('ada@nocturne.test');
    const log = rows(el, '[data-log] li');
    expect(log).toHaveLength(2);
    expect(log[0]).toContain('Asked');
    expect(log[0]).toContain('New');
    expect(log[1]).toContain('Note');
    expect(rows(el, '[data-notes] li')).toEqual([expect.stringContaining('<b>Call back</b> after 6')]);
    expect(rows(el, '[data-changes] li')[0]).toContain('Moved');
    expect(rows(el, '[data-changes] li')[0]).toContain('2027-01-08 21:00');
    expect(rows(el, '[data-thread] li')[0]).toContain('Is the 8th ok?');
  });

  it('renders hostile text as text, never as markup', async () => {
    const { el } = await mount();
    await open(el, 'r1');
    expect(q(el, '[data-notes] b')).toBeNull();
    expect(text(el, '[data-notes]')).toContain('<b>Call back</b>');
  });

  it('hides the empty sections: a bare log has no notes, changes or texts', async () => {
    const { el } = await mount();
    await open(el, 'r2');
    expect(rows(el, '[data-log] li')).toHaveLength(1);
    expect(q(el, '[data-notes]')).toBeNull();
    expect(q(el, '[data-changes]')).toBeNull();
    expect(q(el, '[data-thread]')).toBeNull();
  });

  it('a note added in the panel can be read back in Details', async () => {
    const { el } = await mount();
    await act(el, 'note', card('r2'));
    await type(el, 'note', 'Wants the long set');
    await act(el, 'confirm');
    await open(el, 'r2');
    expect(rows(el, '[data-notes] li')).toEqual([expect.stringContaining('Wants the long set')]);
  });

  it('403 says No access; 404 says the request is gone', async () => {
    const a = await mount({ detail: 403 });
    await open(a.el, 'r1');
    expect(text(a.el, '[data-detail-err]')).toMatch(/^No access/);
    expect(q(a.el, '[data-log]')).toBeNull();
    document.body.replaceChildren();
    const b = await mount({ detail: 404 });
    await open(b.el, 'r1');
    expect(text(b.el, '[data-detail-err]')).toBe('That request is gone.');
  });

  it('focus returns to the card Details button on close', async () => {
    const { el } = await mount();
    await open(el, 'r1');
    await act(el, 'close', '[data-detail]');
    await wait();
    expect(q(el, '[data-detail]')).toBeNull();
    expect(el.shadowRoot.activeElement).toBe(q(el, `${card('r1')} li-button[data-act="details"]`));
  });
});

// The detail view: exact calls for open, status, comment and hide; a 409 refetches the
// ticket and the list; ticket text renders as text; screenshots from the shots route.
import { afterEach, describe, expect, it } from 'vitest';
import { act, change, mount, pick, q, qa, text, type, wait } from './helpers.js';

const click = async (el, sel) => (q(el, sel).click(), await wait());
import { B, XSS } from './mock.js';

afterEach(() => document.body.replaceChildren());

describe('detail', () => {
  it('open = one GET; body, page address and user agent are plain text', async () => {
    const { el, s } = await mount();
    await act(el, 'open', '[data-row="7"]');
    expect(s.lines()).toEqual([`GET ${B}/7`]);
    const body = q(el, '[data-body]');
    expect(body.textContent).toBe(`Steps:\n1. open radio\n${XSS}`);
    expect(body.children.length).toBe(0);
    expect(q(el, '[data-detail] script')).toBeNull();
    expect(q(el, '[data-detail] img[src="x"]')).toBeNull();
    expect(text(el, '[data-url]')).toBe('https://nocturne.test/radio?x=1');
    expect(q(el, '[data-detail] a')).toBeNull();
    expect(text(el, '[data-ua]')).toMatch(/^Mozilla\/5\.0/);
  });
  it('copy puts the page address on the clipboard', async () => {
    const put = [];
    Object.defineProperty(navigator, 'clipboard', { configurable: true, value: { writeText: async (v) => put.push(v) } });
    const { el, s } = await mount();
    await pick(el, s);
    await act(el, 'copy');
    expect(put).toEqual(['https://nocturne.test/radio?x=1']);
    expect(text(el, '[data-result]')).toBe('Page address copied.');
    expect(s.lines()).toEqual([]);
  });
  it('screenshots: thumbnails from the shots route; one opens full size inline', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    expect(qa(el, '[data-shots] .thumb').map((i) => i.getAttribute('src'))).toEqual([`${B}/7/shots/a1`, `${B}/7/shots/a2`]);
    expect(q(el, '[data-full]')).toBeNull();
    await click(el, 'li-button[data-shot="a2"]');
    expect(q(el, '[data-full] img').getAttribute('src')).toBe(`${B}/7/shots/a2`);
    expect(q(el, 'li-button[data-shot="a2"]').pressed).toBe(true);
    await act(el, 'close-shot');
    expect(q(el, '[data-full]')).toBeNull();
    expect(s.lines()).toEqual([]);
  });
  it('comments: internal notes are marked; posting sends {body, internal} then refetches', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    expect(qa(el, '[data-comment]').map((c) => c.hasAttribute('data-internal'))).toEqual([false, true]);
    expect(text(el, '[data-comment="1"] .tag')).toBe('Internal note');
    expect(q(el, '[data-comment="1"]').classList.contains('internal')).toBe(true);
    await type(q(el, 'li-input[data-field="comment"]'), ' Fixed in the next build. ');
    await change(q(el, 'li-switch[data-field="internal"]'), { checked: false });
    await act(el, 'comment');
    expect(s.lines()).toEqual([`POST ${B}/7/comments`, `GET ${B}/7`]);
    expect(s.calls[0].body).toEqual({ body: 'Fixed in the next build.', internal: false });
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(qa(el, '[data-comment]').length).toBe(3);
    expect(text(el, '[data-row="7"] [data-counts]')).toBe('3 comments, 2 screenshots');
    await act(el, 'comment');
    expect(s.lines().length).toBe(2);
    expect(q(el, 'li-input[data-field="comment"]').error).toBe('Write something first.');
  });
  it('status: POST {to} then GET; chips follow in detail and list', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await act(el, 'to-in_progress');
    expect(s.lines()).toEqual([`POST ${B}/7/status`, `GET ${B}/7`]);
    expect(s.calls[0].body).toEqual({ to: 'in_progress' });
    expect(s.calls[0].headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(text(el, '[data-detail] [data-chip]')).toBe('In progress');
    expect(text(el, '[data-row="7"] [data-chip]')).toBe('In progress');
    expect(text(el, '[data-result]')).toBe('Status: In progress.');
  });
  it('409 bad_transition: explained, then the ticket and the list are refetched', async () => {
    const { el, s } = await mount({ race: true });
    await pick(el, s);
    await act(el, 'to-in_progress');
    expect(s.lines()).toEqual([`POST ${B}/7/status`, `GET ${B}/7`, `GET ${B}`]);
    expect(text(el, '[data-result]')).toMatch(/can no longer move to In progress/);
    expect(text(el, '[data-detail] [data-chip]')).toBe('Resolved');
    expect(q(el, '[data-row="7"]')).toBeNull(); // resolved now: out of the Open view
    expect(qa(el, '[data-moves] li-button').map((b) => b.dataset.act)).toEqual(['to-triaged', 'hide']);
  });
  it('hide asks inline first; confirm = POST hide then GET; Cancel sends nothing', async () => {
    const { el, s } = await mount();
    await pick(el, s);
    await act(el, 'hide');
    await act(el, 'cancel', '[data-confirm]');
    expect(s.lines()).toEqual([]);
    expect(el.shadowRoot.activeElement).toBe(q(el, 'li-button[data-act="hide"]'));
    await act(el, 'hide');
    expect(el.shadowRoot.activeElement).toBe(q(el, '[data-confirm] li-button[data-act="confirm"]'));
    await act(el, 'confirm', '[data-confirm]');
    expect(s.lines()).toEqual([`POST ${B}/7/hide`, `GET ${B}/7`]);
    expect(q(el, '[data-hidden]')).not.toBeNull();
    expect(text(el, '[data-detail] [data-chip]')).toBe("Won't fix");
    expect(q(el, 'li-button[data-act="hide"]')).toBeNull();
    expect(q(el, '[data-confirm]')).toBeNull();
  });
});

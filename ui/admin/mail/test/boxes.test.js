// Mailboxes admin UI on the boxes contract (boxmock.js): addresses, the address rail and
// windowed thread list, the thread view (sandboxed HTML, remote images off by default,
// held badge), reply and compose-from, and the flat-inbox fallback without the routes.
import '../../../kit/test/setup.js';
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { q, qa, wait } from './helpers.js';
import { boxServer } from './boxmock.js';
import { addresses } from '../src/boxes.js';

afterEach(cleanup);

async function boxes(opts) {
  const s = boxServer(opts);
  const el = document.createElement('li-mail-boxes');
  el.api = s.api;
  el.data = await addresses(s.api);
  document.body.append(el);
  await wait();
  return { el, s };
}
const inner = (el, tag) => q(el, tag);
const press = async (root, sel) => (root.shadowRoot.querySelector(sel).click(), await wait());
const field = async (root, sel, v) => {
  const f = root.shadowRoot.querySelector(sel);
  f.value = v;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
};
const segment = async (root, sel, value) => {
  root.shadowRoot.querySelector(sel).dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } }));
  await wait();
};

describe('li-mail-boxes', () => {
  it('shows the test-mode banner, the rail with unread counts and the first page', async () => {
    const { el } = await boxes();
    expect(q(el, '[data-testmode]').textContent).toMatch(/held, not sent/);
    expect(qa(el, '[data-rail]').map((b) => b.textContent.trim())).toEqual(['All', 'booking@nocturne.test2', 'hello@nocturne.test']);
    expect(qa(el, '[data-thread]')).toHaveLength(25);
  });

  it('filters by address and pages older threads on scroll', async () => {
    const { el, s } = await boxes();
    await press(el, '[data-rail="2"]');
    expect(s.calls.at(-1).url).toBe('/p/mail/admin/boxes/threads?address=2');
    expect(qa(el, '[data-thread]')).toHaveLength(10);
    await press(el, '[data-rail="0"]');
    q(el, '[data-threads]').dispatchEvent(new Event('scroll'));
    await wait();
    expect(s.calls.at(-1).url).toBe('/p/mail/admin/boxes/threads?before=125');
    expect(qa(el, '[data-thread]')).toHaveLength(40);
  });

  it('reads a thread: HTML in a sandboxed frame, remote images off until asked, held badge', async () => {
    const { el } = await boxes();
    await press(el, '[data-thread="101"]');
    const t = inner(el, 'li-mail-thread');
    await wait();
    const f = q(t, 'iframe[data-frame]');
    expect(f.getAttribute('sandbox')).toBe('');
    expect(f.getAttribute('srcdoc')).toMatch(/img-src data:;/);
    expect(q(t, '[data-att="3"]').textContent).toBe('rider.pdf (20 KB)');
    expect(q(t, '[data-message="901"] [data-state]').textContent).toBe('Held');
    expect(q(t, '[data-held]').textContent).toMatch(/not on the test allowlist/);
    expect(q(t, '[data-message="901"] pre').textContent).toBe('Yes, holding the date.');
    await press(t, 'li-button[data-act="remote"]');
    expect(q(t, 'iframe[data-frame]').getAttribute('srcdoc')).toMatch(/img-src data: https:;/);
    expect(q(t, 'li-button[data-act="remote"]')).toBeNull();
  });

  it('replies from the thread address and says when it is held', async () => {
    const { el, s } = await boxes();
    await press(el, '[data-thread="101"]');
    const t = inner(el, 'li-mail-thread');
    await wait();
    expect(q(t, '[data-reply] label').textContent).toMatch(/booking@nocturne\.test/);
    await press(t, 'li-button[data-act="reply"]');
    expect(q(t, '[data-reply-status]').textContent).toBe('Write a reply first.');
    const box = q(t, 'textarea[data-field="reply"]');
    box.value = 'See you there.';
    box.dispatchEvent(new Event('input', { bubbles: true }));
    await press(t, 'li-button[data-act="reply"]');
    expect(s.sent.at(-1)).toMatchObject({ text: 'See you there.' });
    expect(s.sent.at(-1).idem_key).toBeTruthy();
    expect(q(t, '[data-reply-status]').textContent).toMatch(/^Held, not sent: not on the test allowlist/);
  });

  it('composes from the filtered address; allowlisted mail queues', async () => {
    const { el, s } = await boxes();
    await press(el, '[data-rail="1"]');
    await press(el, 'li-button[data-act="new"]');
    const c = inner(el, 'li-mail-box-compose');
    await field(c, 'li-input[data-field="to"]', 'desk@nocturne.test');
    await field(c, 'li-input[data-field="subject"]', 'Set list');
    await press(c, 'li-button[data-act="send-new"]');
    expect(s.sent.at(-1)).toMatchObject({ address_id: 1, to: 'desk@nocturne.test', subject: 'Set list' });
    expect(q(c, '[data-compose-status]').textContent).toBe('Queued to send.');
  });
});

describe('li-mail-addresses', () => {
  it('creates an address, switches a mode and adds an unverified forward', async () => {
    const { el, s } = await boxes();
    await segment(el, 'li-segmented[data-field="view"]', 'addresses');
    const a = inner(el, 'li-mail-addresses');
    await field(a, 'li-input[data-field="local"]', 'Bad Name');
    await press(a, 'li-button[data-act="create"]');
    expect(q(a, 'li-input[data-field="local"]').error).toMatch(/lower-case/);
    await field(a, 'li-input[data-field="local"]', 'press');
    await press(a, 'li-button[data-act="create"]');
    await wait();
    expect(s.addresses.items.at(-1)).toMatchObject({ local_part: 'press', mode: 'inbox' });
    const a2 = inner(el, 'li-mail-addresses');
    expect(qa(a2, '[data-address]')).toHaveLength(3);
    await segment(a2, '[data-address="2"] li-segmented', 'forward');
    expect(s.calls.find((c) => c.url.endsWith('/addresses/2') && c.method === 'POST').body).toEqual({ mode: 'forward' });
    await field(a2, '[data-address="2"] li-input[data-field="forward"]', 'friend@nocturne.test');
    await press(a2, '[data-address="2"] li-button[data-act="forward"]');
    expect(q(a2, '[data-forward="friend@nocturne.test"] .chip').textContent).toBe('Unverified');
    expect(q(a2, '[data-addr-status]').textContent).toMatch(/confirmation link/);
    expect(q(a2, '[data-address="1"] [data-verified="true"]').textContent).toBe('Verified');
  });
});

describe('li-mail-inbox with mailboxes', () => {
  it('hosts li-mail-boxes when the routes exist', async () => {
    const s = boxServer();
    const el = document.createElement('li-mail-inbox');
    el.api = s.api;
    document.body.append(el);
    await wait();
    expect(q(el, 'li-mail-boxes')).not.toBeNull();
    expect(q(el, '[data-msg]')).toBeNull();
  });
});

import { afterEach, describe, expect, it, vi } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { act, choose, mount, q, qa, type, wait } from './helpers.js';

afterEach(cleanup);

describe('li-admin-mail', () => {
  it('renders four tabbed panels, each fed the shell client', async () => {
    const { el, s } = await mount('li-admin-mail');
    expect(qa(el, 'li-tab').map((t) => t.textContent)).toEqual(['Inbox', 'Outbox', 'Compose', 'Broadcasts', 'Deliverability']);
    for (const t of ['li-mail-inbox', 'li-mail-outbox', 'li-mail-compose', 'li-mail-broadcasts', 'li-mail-deliver']) expect(q(el, t).api).toBe(s.api);
  });
});

describe('li-mail-inbox', () => {
  it('lists masked addresses as returned and pages older mail', async () => {
    const { el, s } = await mount('li-mail-inbox');
    expect(qa(el, '[data-msg]').map((r) => r.dataset.msg)).toEqual(['12', '11']);
    expect(q(el, '[data-msg="12"] .addr').textContent).toBe('r***@n***');
    expect(q(el, '[data-out]')).toBeNull();
    await act(el, 'older');
    expect(qa(el, '[data-msg]').map((r) => r.dataset.msg)).toEqual(['12', '11', '4']);
    expect(q(el, 'li-button[data-act="older"]')).toBeNull();
    expect(s.calls.every((c) => c.method === 'GET')).toBe(true);
  });

  it('reads stored text as text, never HTML', async () => {
    const { el } = await mount('li-mail-inbox');
    q(el, '[data-msg="12"] li-button').click();
    await wait();
    const body = q(el, '[data-reader] pre');
    expect(body.textContent).toContain('<script>alert(1)</script> <b>bold?</b>');
    expect(body.children).toHaveLength(0);
    expect(el.shadowRoot.activeElement).toBe(q(el, '#read-h'));
  });

  it('a load failure is reported, not thrown', async () => {
    const el = document.createElement('li-mail-inbox');
    el.api = { get: async () => Promise.reject(new Error('The server could not be reached.')), post: async () => null };
    document.body.append(el);
    await wait();
    expect(q(el, '[role=status]').textContent).toBe('The server could not be reached.');
  });
});

describe('li-mail-compose', () => {
  it('template picker builds a variables form and previews from the API as text', async () => {
    const { el, s } = await mount('li-mail-compose');
    expect(qa(el, 'li-option').map((o) => o.textContent)).toEqual(['Plain text (no template)', 'Welcome', 'Receipt']);
    await choose(el, '[data-field="template"]', 'welcome');
    expect(qa(el, '[data-var]').map((v) => v.dataset.var)).toEqual(['name', 'plan']);
    await type(el, '[data-var="name"]', 'Robin');
    await type(el, '[data-var="plan"]', 'Moonlight');
    await act(el, 'preview');
    const pv = s.calls.find((c) => c.url.endsWith('/preview'));
    expect(pv.body).toEqual({ template: 'welcome', vars: { name: 'Robin', plan: 'Moonlight' }, theme: 'dark' });
    expect(q(el, '[data-preview] pre').textContent).toBe('Hi Robin, you are on the Moonlight plan. <i>not html</i>');
    expect(q(el, '[data-preview] pre').children).toHaveLength(0);
    await type(el, '[data-field="to"]', 'robin@nocturne.example');
    await act(el, 'send');
    const c = s.calls.find((x) => x.url.endsWith('/compose'));
    expect(c.body).toMatchObject({ to: 'robin@nocturne.example', template: 'welcome', vars: { name: 'Robin', plan: 'Moonlight' } });
    expect(c.body.idem_key).toMatch(/\S{8,}/);
    expect(c.headers.get('x-csrf-token')).toBe('csrf-nocturne');
    expect(q(el, '[role=status]').textContent).toBe('Queued as mail #31.');
  });

  it('plain text compose; a suppressed address is held and said so', async () => {
    const { el, s } = await mount('li-mail-compose', { templates: false });
    expect(qa(el, 'li-option')).toHaveLength(1);
    await type(el, '[data-field="to"]', 'blocked@nocturne.example');
    await type(el, '[data-field="subject"]', 'Your Nocturne invite');
    await type(el, '[data-field="text"]', 'Come in, the lights are low.');
    await act(el, 'send');
    expect(s.calls.find((x) => x.url.endsWith('/compose')).body).toMatchObject({ subject: 'Your Nocturne invite', text: 'Come in, the lights are low.' });
    expect(q(el, '[role=status]').textContent).toBe('Held, not sent: suppressed.');
  });
});

describe('li-mail-deliver', () => {
  it('shows SPF/DKIM/Return-Path/DMARC as instructions with copy buttons; no DNS calls', async () => {
    const writeText = vi.fn(async () => {});
    Object.defineProperty(navigator, 'clipboard', { value: { writeText }, configurable: true });
    const { el, s } = await mount('li-mail-deliver');
    expect(qa(el, '[data-check] h4').map((h) => h.firstChild.textContent.trim())).toEqual(['SPF', 'DKIM', 'Return-Path', 'DMARC']);
    expect(q(el, '[data-note]').textContent).toMatch(/never resolves, checks or changes DNS/);
    q(el, '[data-check="dmarc"] li-button[data-act="copy-value"]').click();
    await wait();
    expect(writeText).toHaveBeenCalledWith('v=DMARC1; p=none; rua=mailto:dmarc@nocturne.example');
    expect(q(el, '[role=status]').textContent).toBe('Copied the DMARC value.');
    expect(s.calls.map((c) => c.url)).toEqual(['/p/mail/admin/deliverability']);
  });
});

// MSG-04 registration help in li-sms-setup: closed by default (the panel load stays one GET),
// opening loads the guides once, Check sends the sender URL-encoded and marks its guide,
// text only (an HTML-looking string stays text), a failed load says so.
import { afterEach, describe, expect, it } from 'vitest';
import { client } from '../../shell/src/api.js';
import { q, qa, text, wait } from './helpers.js';
import { B, C, json, server } from './mock.js';
import { HELP, verdict } from '../src/help.js';

const WHO = 'The client registers, in their own provider account. We never register.';
const G = [
  { id: 'local', title: '10-digit local number: A2P 10DLC', applies: 'SMS and MMS <b>x</b>', steps: ['Brand.', 'Campaign.'] },
  { id: 'toll_free', title: 'Toll-free 8XX number: toll-free verification', applies: '8XX.', steps: ['Verify.'] },
];

async function mount({ fail = false } = {}) {
  const s = server();
  const kinds = { '+18885550134': 'toll_free', '+17275550134': 'local' };
  const fetch = async (url, init) => {
    const u = String(url);
    if (!u.startsWith(HELP)) return s.fetch(url, init);
    s.calls.push({ url: u, method: 'GET' });
    if (fail) return json({ error: 'sms.failed' }, 500);
    const sender = new URL(u, 'http://x').searchParams.get('sender');
    return json({ who: WHO, kind: sender ? kinds[sender] ?? 'other' : null, guides: G });
  };
  const el = document.createElement('li-sms-setup');
  el.api = client({ fetch, csrf: () => 'csrf-nocturne' });
  document.body.append(el);
  await wait();
  return { el, s };
}
const press = async (el, name) => (q(el, `li-button[data-act="${name}"]`).click(), await wait());
afterEach(() => document.body.replaceChildren());

describe('registration help', () => {
  it('is closed on load: the panel still makes one GET', async () => {
    const { el, s } = await mount();
    expect(s.lines().sort()).toEqual([`GET ${B}`, `GET ${C}`].sort());
    expect(q(el, '[data-guides]')).toBeNull();
    expect(q(el, 'li-button[data-act="help"]').getAttribute('aria-expanded')).toBe('false');
  });

  it('opens with who registers and every guide, as text', async () => {
    const { el, s } = await mount();
    await press(el, 'help');
    expect(s.lines().filter((l) => l !== `GET ${C}`)).toEqual([`GET ${B}`, `GET ${HELP}`]);
    expect(text(el, '[data-who]')).toBe(WHO);
    expect(qa(el, '[data-guide]').map((g) => g.dataset.guide)).toEqual(['local', 'toll_free']);
    expect(q(el, '[data-guide="local"] b')).toBeNull();
    expect(text(el, '[data-guide="local"] .note')).toBe('SMS and MMS <b>x</b>');
    expect(qa(el, '[data-match]')).toEqual([]);
    await press(el, 'help');
    await press(el, 'help');
    expect(s.lines().length).toBe(3); // help loaded once (+ setup and key status)
  });

  it('Check marks the sender\'s guide and says it', async () => {
    const { el, s } = await mount();
    await press(el, 'help');
    const input = q(el, 'li-input[data-field="sender"]');
    input.value = ' +18885550134 ';
    input.shadowRoot.querySelector('input').dispatchEvent(new Event('input', { bubbles: true, composed: true }));
    await press(el, 'check');
    expect(s.lines().at(-1)).toBe(`GET ${HELP}?sender=%2B18885550134`);
    expect(qa(el, '[data-match]').map((g) => g.dataset.guide)).toEqual(['toll_free']);
    expect(text(el, '[data-verdict]')).toBe('This sender needs: Toll-free 8XX number: toll-free verification.');
    expect(el.shadowRoot.activeElement).toBe(q(el, '[data-verdict]'));
  });

  it('a failed load says so; an unknown kind is no match', async () => {
    const { el } = await mount({ fail: true });
    await press(el, 'help');
    expect(q(el, '[data-verdict]').className).toBe('err');
    expect(text(el, '[data-verdict]')).not.toBe('');
    expect(verdict({ kind: '', guides: G })).toMatch(/Type a sender/);
  });
});

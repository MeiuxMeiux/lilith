import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { direction, dollars, parseDollars, row } from '../src/budget.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

afterEach(cleanup);
const wait = async (n = 8) => { for (let i = 0; i < n; i++) await settle(); };
async function mount(s = server()) {
  const el = document.createElement('li-budget-panel');
  el.api = s.api;
  document.body.append(el);
  await wait();
  const card = (scope) => el.shadowRoot.querySelector(`[data-scope="${scope}"]`);
  return { s, el, card };
}
const status = (el) => el.shadowRoot.querySelector('[role=status]').textContent;
async function setCapTo(c, amount) {
  c.querySelector('li-input').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value: amount } }));
  await wait(2);
  c.querySelector('li-button').click();
  await wait();
}
const puts = (s) => s.calls.filter((r) => r.method === 'PUT');

describe('budget helpers', () => {
  it('micro-dollars round-trip; missing cap is $0; direction', () => {
    expect(dollars(1_234_567)).toBe('$1.23');
    expect(parseDollars('12.5')).toBe(12_500_000);
    expect(parseDollars('$3')).toBe(3_000_000);
    expect(parseDollars('1e3')).toBeNull();
    expect(parseDollars('-1')).toBeNull();
    expect(row({ scope: 'nocturne.mail' }).cap).toBe(0);
    expect(direction(0, 1)).toBe('raise');
    expect(direction(5, 1)).toBe('lower');
  });
});

describe('li-budget-panel', () => {
  it('shows cap and month-to-date spend per provider, $0 by default', async () => {
    const { el, card } = await mount();
    expect(el.shadowRoot.textContent).toMatch(/2026-11, UTC/);
    expect(card('nocturne.mail').querySelector('[data-spend]').textContent).toBe('Spent $0.00 of $0.00 this month.');
    expect(card('nocturne.art').querySelector('[data-spend]').textContent).toBe('Spent $1.23 of $2.00 this month.');
  });

  it('raising a cap triggers step-up, then retries once and saves', async () => {
    const { s, el, card } = await mount();
    await setCapTo(card('nocturne.mail'), '5');
    expect(s.stepUps).toBe(1);
    expect(puts(s).length).toBe(2);
    expect(JSON.parse(puts(s)[1].body)).toEqual({ period: 'month', cap_micros: 5_000_000 });
    expect(s.caps['nocturne.mail']).toBe(5_000_000);
    expect(status(el)).toMatch(/now \$5\.00/);
  });

  it('lowering a cap does not need step-up', async () => {
    const { s, el, card } = await mount();
    await setCapTo(card('nocturne.art'), '0.50');
    expect(s.stepUps).toBe(0);
    expect(puts(s).length).toBe(1);
    expect(s.caps['nocturne.art']).toBe(500_000);
    expect(card('nocturne.art').querySelector('[data-spend]').textContent).toMatch(/of \$0\.50/);
    expect(status(el)).toMatch(/now \$0\.50/);
  });

  it('a cancelled passkey prompt leaves the cap unchanged; bad amounts never send', async () => {
    const s = server();
    s.cancel = true;
    const { el, card } = await mount(s);
    await setCapTo(card('nocturne.mail'), '9');
    expect(s.stepUps).toBe(1);
    expect(s.caps['nocturne.mail']).toBe(0);
    expect(status(el)).toMatch(/cancelled/);
    await setCapTo(card('nocturne.mail'), 'lots');
    expect(puts(s).length).toBe(1);
    expect(card('nocturne.mail').querySelector('li-input').getAttribute('error') ?? card('nocturne.mail').querySelector('li-input').error).toMatch(/dollars/);
  });
});

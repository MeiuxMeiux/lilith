import { afterEach, describe, expect, it } from 'vitest';
import { cleanup, key } from '../../../kit/test/helpers.js';
import { button, card, click, confirmStepUp, flip, mount, status, sw, wait } from './helpers.js';

afterEach(() => (cleanup(), localStorage.clear(), sessionStorage.clear()));
const puts = (s) => s.calls.filter((c) => c.method === 'PUT');

describe('li-admin-plugins catalog', () => {
  it('lists compiled plugins with capabilities in plain words, keys links and dependency hints', async () => {
    const { el } = await mount();
    expect(el.shadowRoot.querySelectorAll('li-plugin-card')).toHaveLength(3);
    const mail = card(el, 'nocturne-mail');
    const caps = [...mail.querySelectorAll('[data-cap]')].map((li) => li.textContent);
    expect(caps).toContain('Sends email on your behalf. It may only connect to api.mail.example.');
    expect(caps).toContain('Stores files in the “mail” storage bucket.');
    const link = mail.querySelector('a.keys');
    expect(link.getAttribute('href')).toBe('#/p/keys');
    expect(link.dataset.secret).toBe('mail_api_token');
    expect(link.textContent).toBe('Set mail_api_token in Keys');
    expect(mail.querySelector('[data-deps]').textContent).toBe('Needs: nocturne-events.');
    expect(card(el, 'nocturne-posters').querySelector('[data-hint="off"]').textContent).toBe('Turn on Guest mail first.');
    expect(card(el, 'nocturne-events').querySelector('[data-hint="users"]')).toBeNull();
    expect(card(el, 'nocturne-posters').querySelector('a.keys').textContent).toBe('Replace art_api_key in Keys');
  });

  it('disable goes through the endpoint and the copy says data is kept', async () => {
    const { el, s } = await mount();
    await flip(card(el, 'nocturne-events'));
    expect(puts(s)).toHaveLength(1);
    expect(puts(s)[0].body).toEqual({ enabled: false });
    expect(puts(s)[0].headers.get('x-csrf-token')).toBe('tok-1');
    const ev = card(el, 'nocturne-events');
    expect(status(ev)).toMatch(/off\. Its data is kept/);
    expect(ev.querySelector('[data-state]').textContent).toMatch(/data is kept; nothing is deleted/);
    expect(sw(ev).checked).toBe(false);
  });

  it('enable is an install: step-up prompt, then the request is retried once', async () => {
    const { el, s } = await mount();
    flip(card(el, 'nocturne-mail'));
    await confirmStepUp(s);
    await wait();
    expect(puts(s).map((c) => c.body)).toEqual([{ enabled: true }, { enabled: true }]);
    expect(s.plugins[1].enabled).toBe(true);
    const mail = card(el, 'nocturne-mail');
    expect(status(mail)).toBe('Guest mail is on.');
    expect(sw(mail).checked).toBe(true);
    expect(card(el, 'nocturne-events').querySelector('[data-hint="users"]').textContent).toMatch(/Guest mail depends on this one/);
  });

  it('a refused dependency order names what to do', async () => {
    const { el, s } = await mount((x) => (x.stepped = true));
    await flip(card(el, 'nocturne-events'));
    await flip(card(el, 'nocturne-mail')); // events now off -> 409
    expect(status(card(el, 'nocturne-mail'))).toBe('Enable Events first; Guest mail needs it.');
    expect(s.plugins[1].enabled).toBe(false);
  });

  it('a paid plugin asks first, showing its budget at $0 and what it would cost', async () => {
    const { el, s } = await mount((x) => (x.stepped = true));
    s.plugins[1].enabled = true;
    await el.shadowRoot.querySelector('li-plugin-card').dispatchEvent(new CustomEvent('plugin-changed', { bubbles: true, composed: true }));
    await wait();
    const p = card(el, 'nocturne-posters');
    expect(p.querySelector('[data-budget]').textContent).toBe('Paid plugin. Budget: $0.00. About $0.04 per generated poster.');
    await flip(p);
    expect(puts(s)).toHaveLength(0);
    const box = p.querySelector('.confirm');
    expect(box.getAttribute('role')).toBe('group');
    expect(box.textContent).toMatch(/Enable Poster art with a \$0\.00 budget\?/);
    expect(box.textContent).toMatch(/About \$0\.04 per generated poster\. With the budget at \$0\.00, nothing paid runs/);
    expect(sw(p).checked).toBe(false);
    await key(box, 'Escape');
    expect(p.querySelector('.confirm')).toBeNull();
    expect(status(p)).toBe('Poster art stays off.');
    await flip(p);
    await click(button(p, 'confirm'));
    expect(puts(s).map((c) => c.body)).toEqual([{ enabled: true }]);
    expect(s.plugins[2].enabled).toBe(true);
    expect(status(card(el, 'nocturne-posters'))).toBe('Poster art is on.');
  });

  it('switches are keyboard reachable and labelled; nothing lands in web storage', async () => {
    const { el } = await mount();
    const track = sw(card(el, 'nocturne-events')).shadowRoot.querySelector('[role="switch"]');
    expect(track.getAttribute('tabindex')).toBe('0');
    expect(track.getAttribute('aria-labelledby')).toBe('l');
    expect(sw(card(el, 'nocturne-events')).shadowRoot.querySelector('#l').textContent).toBe('Enable Events');
    const art = card(el, 'nocturne-events').querySelector('article');
    expect(art.getAttribute('aria-labelledby')).toBe('plugin-nocturne-events');
    expect(localStorage.length + sessionStorage.length).toBe(0);
  });
});

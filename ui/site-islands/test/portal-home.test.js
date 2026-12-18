// Portal home (REL-18, happy-dom): draws the server's entries as same-origin links, a 401
// says sign in, an empty list says so, hostile hrefs and labels never reach the page.
import { beforeEach, describe, expect, it, vi } from 'vitest';
import home, { API, clean } from '../portal-home.js';

let answer;
beforeEach(() => {
  answer = () => new Response(JSON.stringify({ entries: [
    { plugin: 'runs', id: 'seats', label: 'Your seats', href: '/me', blurb: 'Trips you booked' },
    { plugin: 'releases', id: 'downloads', label: 'Downloads', href: '/downloads' },
  ] }), { status: 200 });
  globalThis.fetch = vi.fn(async () => answer());
  document.body.innerHTML = '<div data-island="portal-home"><p>Loading</p></div>';
});
const el = () => document.querySelector('[data-island="portal-home"]');

describe('portal-home', () => {
  it('lists each entry as a link card, in the order given', async () => {
    await home(el());
    expect(fetch).toHaveBeenCalledWith(API, expect.objectContaining({ credentials: 'same-origin' }));
    const a = [...el().querySelectorAll('a.li-portal-card')];
    expect(a.map((x) => x.getAttribute('href'))).toEqual(['/me', '/downloads']);
    expect(a[0].textContent).toContain('Trips you booked');
    expect(el().dataset.state).toBe('listed');
  });

  it('signed out (401) offers the sign-in', async () => {
    answer = () => new Response('{}', { status: 401 });
    await home(el());
    expect(el().dataset.state).toBe('signed-out');
    expect(el().querySelector('a').getAttribute('href')).toBe('/admin');
  });

  it('an empty list says so plainly', async () => {
    answer = () => new Response(JSON.stringify({ entries: [] }), { status: 200 });
    await home(el());
    expect(el().dataset.state).toBe('empty');
    expect(el().textContent).toMatch(/Nothing here yet/);
  });

  it('drops off-origin, script and traversal hrefs; labels stay text', async () => {
    const bad = ['https://elsewhere.example/', '//elsewhere.example', 'javascript:alert(1)', '/a/../admin', '/a?x=1', ''];
    const out = clean([...bad.map((href) => ({ label: 'X', href })), { label: '<img src=x onerror=1>', href: '/ok' }]);
    expect(out.map((e) => e.href)).toEqual(['/ok']);
    answer = () => new Response(JSON.stringify({ entries: out }), { status: 200 });
    await home(el());
    expect(el().querySelector('img')).toBeNull();
    expect(el().textContent).toContain('<img');
  });

  it('a server error or bad JSON keeps a plain note, no list', async () => {
    answer = () => new Response('nope', { status: 500 });
    await home(el());
    expect(el().querySelector('ul')).toBeNull();
    expect(el().textContent).toMatch(/Could not load/);
  });
});

// Header nav sheet island (happy-dom): Menu opens a modal sheet with focus inside, Tab is
// trapped, Esc / Close / scrim / a link close it, focus returns to Menu, scroll locks.
import { beforeEach, describe, expect, it } from 'vitest';
import nav from '../nav.js';

const MARKUP = '<header class="li-site-header"><a class="li-site-name" href="/">Nocturne</a>' +
  '<nav class="li-site-nav" id="li-nav" aria-label="Main" data-island="nav">' +
  '<a class="li-nav-open" href="#li-nav" aria-controls="li-nav-sheet" aria-expanded="false">Menu</a>' +
  '<div class="li-nav-sheet" id="li-nav-sheet"><a class="li-nav-close" href="#">Close</a>' +
  '<ul><li><a href="/">Home</a></li><li><a href="/gigs" aria-current="page">Gigs</a></li>' +
  '<li><a href="/book">Book</a></li></ul></div></nav></header><main><a href="/x">x</a></main>';
let el, api, open;
const tab = (shiftKey = false) => {
  const e = new KeyboardEvent('keydown', { key: 'Tab', shiftKey, bubbles: true, cancelable: true });
  document.activeElement.dispatchEvent(e);
  return e;
};
const esc = () => document.dispatchEvent(new KeyboardEvent('keydown', { key: 'Escape', bubbles: true }));
beforeEach(() => {
  document.body.innerHTML = MARKUP;
  document.documentElement.removeAttribute('data-li-nav-open');
  el = document.querySelector('.li-site-nav');
  open = el.querySelector('.li-nav-open');
  api = nav(el);
});

describe('nav sheet', () => {
  it('opens as a modal dialog with focus on the current page link', () => {
    open.click();
    const sheet = el.querySelector('.li-nav-sheet');
    expect(el.hasAttribute('data-open')).toBe(true);
    expect(open.getAttribute('aria-expanded')).toBe('true');
    expect(open.getAttribute('role')).toBe('button');
    expect(sheet.getAttribute('role')).toBe('dialog');
    expect(sheet.getAttribute('aria-modal')).toBe('true');
    expect(document.activeElement.getAttribute('href')).toBe('/gigs');
    expect(document.documentElement.hasAttribute('data-li-nav-open')).toBe(true);
  });
  it('traps Tab inside the sheet both ways', () => {
    open.click();
    el.querySelector('a[href="/book"]').focus();
    expect(tab().defaultPrevented).toBe(true);
    expect(document.activeElement.className).toBe('li-nav-close');
    expect(tab(true).defaultPrevented).toBe(true);
    expect(document.activeElement.getAttribute('href')).toBe('/book');
  });
  it('Esc closes and returns focus to Menu', () => {
    open.click();
    esc();
    expect(api.isOpen()).toBe(false);
    expect(open.getAttribute('aria-expanded')).toBe('false');
    expect(el.querySelector('.li-nav-sheet').hasAttribute('role')).toBe(false);
    expect(document.activeElement).toBe(open);
    expect(document.documentElement.hasAttribute('data-li-nav-open')).toBe(false);
  });
  it('Close, the scrim and Menu again all close it', () => {
    open.click();
    el.querySelector('.li-nav-close').click();
    expect(api.isOpen()).toBe(false);
    open.click();
    el.click();
    expect(api.isOpen()).toBe(false);
    open.click();
    open.click();
    expect(api.isOpen()).toBe(false);
  });
  it('following a link closes the sheet; keys do nothing once closed', () => {
    open.click();
    el.querySelector('a[href="/book"]').click();
    expect(api.isOpen()).toBe(false);
    document.querySelector('main a').focus();
    expect(tab().defaultPrevented).toBe(false);
  });
  it('Space on Menu opens it; a second mount is a no-op; broken markup is left alone', () => {
    open.dispatchEvent(new KeyboardEvent('keydown', { key: ' ', bubbles: true, cancelable: true }));
    expect(api.isOpen()).toBe(true);
    expect(nav(el)).toBe(null);
    document.body.innerHTML = '<nav class="li-site-nav"><ul><li><a href="/">Home</a></li></ul></nav>';
    expect(nav(document.querySelector('nav'))).toBe(null);
  });
});

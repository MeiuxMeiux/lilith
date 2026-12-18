import { afterEach, describe, expect, it, vi } from 'vitest';
import '../components/Modal.svelte';
import { $, cleanup, key, mount, settle } from './helpers.js';

afterEach(cleanup);
async function setup() {
  document.body.innerHTML = `<button id="opener">Open</button><main id="page"><a href="#x">x</a></main>
    <div id="host"><li-modal label="Delete night?"><p>Sure?</p>
      <button id="a">Cancel</button><button id="b">Delete</button></li-modal></div>`;
  await settle();
  const m = document.querySelector('li-modal');
  document.getElementById('opener').focus();
  m.open = true;
  await settle();
  return m;
}

describe('li-modal', () => {
  it('closed renders nothing; open is a labelled modal dialog', async () => {
    const m = await mount('<li-modal label="Hi"><p>x</p></li-modal>');
    expect($(m, '[role=dialog]')).toBeNull();
    const o = await setup();
    const d = $(o, '[role=dialog]');
    expect(d.getAttribute('aria-modal')).toBe('true');
    expect(o.shadowRoot.getElementById(d.getAttribute('aria-labelledby')).textContent).toBe('Delete night?');
    expect($(o, '.close').getAttribute('aria-label')).toBe('Close');
  });

  it('inerts the background, focuses first focusable, traps Tab both ways', async () => {
    const m = await setup();
    expect(document.getElementById('page').hasAttribute('inert')).toBe(true);
    expect(document.getElementById('opener').hasAttribute('inert')).toBe(true);
    expect(document.getElementById('host').hasAttribute('inert')).toBe(false);
    const a = document.getElementById('a');
    expect(document.activeElement).toBe(a);
    await key(a, 'Tab'); // mid-list: native order, no interception
    expect(document.activeElement).toBe(a);
    document.getElementById('b').focus();
    await key(document.getElementById('b'), 'Tab');
    expect(m.shadowRoot.activeElement).toBe($(m, '.close'));
  });

  it('Shift+Tab from the close button wraps to the last focusable', async () => {
    const m = await setup();
    const x = $(m, '.close');
    x.focus();
    x.dispatchEvent(new KeyboardEvent('keydown', { key: 'Tab', shiftKey: true, bubbles: true, composed: true, cancelable: true }));
    await settle();
    expect(document.activeElement).toBe(document.getElementById('b'));
  });

  it('Esc closes, emits close, restores inert and returns focus', async () => {
    const m = await setup();
    const onClose = vi.fn();
    m.addEventListener('close', onClose);
    document.getElementById('page').setAttribute('data-keep', '');
    await key(document.getElementById('a'), 'Escape');
    expect(m.open).toBe(false);
    expect(m.hasAttribute('open')).toBe(false);
    expect(onClose).toHaveBeenCalledTimes(1);
    expect(document.getElementById('page').hasAttribute('inert')).toBe(false);
    expect(document.activeElement).toBe(document.getElementById('opener'));
  });

  it('keeps pre-existing inert; backdrop and close button close', async () => {
    document.body.innerHTML = '<aside inert></aside><li-modal open><button>ok</button></li-modal>';
    await settle();
    const m = document.querySelector('li-modal');
    $(m, '.backdrop').click();
    await settle();
    expect(m.open).toBe(false);
    expect(document.querySelector('aside').hasAttribute('inert')).toBe(true);
    m.open = true;
    await settle();
    $(m, '.close').click();
    await settle();
    expect(m.open).toBe(false);
  });

  it('a modal inside a shadow host does not inert its own host', async () => {
    document.body.innerHTML = '<main id="page"></main><div id="outer"></div>';
    const outer = document.getElementById('outer');
    const root = outer.attachShadow({ mode: 'open' });
    root.innerHTML = '<li-modal label="Confirm"><button id="ok">OK</button></li-modal>';
    await settle();
    const m = root.querySelector('li-modal');
    m.open = true;
    await settle();
    expect(outer.hasAttribute('inert')).toBe(false);
    expect(document.getElementById('page').hasAttribute('inert')).toBe(true);
    m.open = false;
    await settle();
    expect(document.getElementById('page').hasAttribute('inert')).toBe(false);
  });
});

// Test helpers: mount an li-* element and wait for Svelte to render its shadow tree.
import { tick } from 'svelte';

export async function mount(html) {
  const wrap = document.createElement('div');
  wrap.innerHTML = html;
  document.body.append(wrap);
  await settle();
  return wrap.firstElementChild;
}

export async function settle() {
  await Promise.resolve();
  await tick();
  await Promise.resolve();
}

export const $ = (el, sel) => el.shadowRoot.querySelector(sel);

export async function key(target, k) {
  target.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, composed: true, cancelable: true }));
  await settle();
}

export function cleanup() {
  document.body.innerHTML = '';
}

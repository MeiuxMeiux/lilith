// Mount helpers for the mail panels: each panel is its own element fed the shell client.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];

export async function mount(tag, opts = {}) {
  const s = server(opts);
  const el = document.createElement(tag);
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

export const act = async (el, name) => (q(el, `li-button[data-act="${name}"]`).click(), await wait());

/** Type into an li-input (value + bubbling, composed input event, as the kit emits). */
export async function type(el, sel, v) {
  const f = q(el, sel);
  f.value = v;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}

export async function choose(el, sel, value) {
  const f = q(el, sel);
  f.value = value;
  f.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } }));
  await wait();
}

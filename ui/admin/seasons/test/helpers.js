// Mount helpers for the seasons panel: the element is fed the shell client.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
export const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';

export async function mount(opts = {}, keep = false) {
  const s = server(opts);
  const el = document.createElement('li-admin-seasons');
  el.api = s.api;
  document.body.append(el);
  await wait();
  if (!keep) s.calls.length = 0; // the initial GET is asserted on its own
  return { el, s };
}

export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
/** Type into an li-input (delegated, so the event bubbles). */
export async function type(el, field, value) {
  const f = q(el, `li-input[data-field="${field}"]`);
  f.value = value;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
/** Pick an li-select / flip an li-switch / move an li-color-wheel via its change event. */
export async function change(node, detail) {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail }));
  await wait();
}

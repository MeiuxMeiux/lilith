// Mount helpers for li-tickets: the element is fed the shell client over the mock server.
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
  const el = document.createElement('li-tickets');
  el.api = s.api;
  document.body.append(el);
  await wait();
  if (!keep) s.calls.length = 0; // the open calls are asserted on their own
  return { el, s };
}
export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
/** Open ticket `id` from the list (Any status when Open hides it); clears the calls. */
export async function pick(el, s, id = 7) {
  if (!q(el, `[data-row="${id}"]`)) await change(q(el, 'li-select[data-field="status"]'), { value: '' }); // past the Open view
  await act(el, 'open', `[data-row="${id}"]`);
  s.calls.length = 0;
}
/** Type into an li-input (delegated, so the event bubbles). */
export async function type(node, value) {
  node.value = value;
  node.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
export async function change(node, detail) {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail }));
  await wait();
}
export async function key(node, k) {
  node.dispatchEvent(new KeyboardEvent('keydown', { key: k, bubbles: true, composed: true, cancelable: true }));
  await wait();
}

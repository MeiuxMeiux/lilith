// Mount helpers: li-admin-curtain fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { NOW, server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];

export async function mount(opts = {}) {
  const s = server(opts);
  const el = document.createElement('li-admin-curtain');
  Object.assign(el, { api: s.api, now: () => NOW, origin: 'https://nocturne.test' });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click the li-button with data-act `name` (inside `scope` when given). */
export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
/** Type into an li-input (delegated, so the event bubbles). */
export async function type(el, field, value) {
  const f = q(el, `li-input[data-field="${field}"]`);
  f.value = value;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
/** Pick an li-segmented option via its change event. */
export async function change(node, detail) {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail }));
  await wait();
}

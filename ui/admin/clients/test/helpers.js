// Mount helpers: li-admin-clients fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 10; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
export const form = (el) => q(el, 'li-client-form');
export const card = (el, id) => q(el, `[data-client="${id}"]`);

export async function mount(opts = {}) {
  const s = server(opts);
  const el = document.createElement('li-admin-clients');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}
export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
export async function type(el, field, value) {
  const f = q(el, `li-input[data-field="${field}"]`);
  f.value = value;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
export async function channel(el, value) {
  q(el, 'li-segmented').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } }));
  await wait();
}

// Mount helpers: li-admin-funnels fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 12; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
export const view = (el) => q(el, 'li-funnel-view');
export const words = (el) => q(view(el), 'li-funnel-words');

export async function mount(opts = {}) {
  const s = server(opts);
  const el = document.createElement('li-admin-funnels');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click the li-button with data-act `name` inside `root` (a shadow host). */
export const act = async (root, name, scope = '') => (q(root, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
export async function type(root, field, value) {
  const f = q(root, `li-input[data-field="${field}"]`);
  f.value = value;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
export async function choose(root, sel, value) {
  q(root, sel).dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } }));
  await wait();
}
export const said = (root) => q(root, '[role="status"]').textContent.trim();

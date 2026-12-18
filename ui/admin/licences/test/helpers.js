// Mount helpers: li-admin-licences fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 10; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
export const form = (el) => q(el, 'li-licence-issue');
export const card = (el, id) => q(el, `[data-licence="${id}"]`);

/** `step` answers the step-up prompt (and steps the mock up when true). */
export async function mount(opts = {}, step = true, copy = async () => {}) {
  const s = server(opts);
  const el = document.createElement('li-admin-licences');
  s.asked = 0;
  Object.assign(el, { api: s.api, copy, stepUp: async () => (s.asked++, (s.steppedUp = step), step) });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click the li-button with data-act `name` (inside `scope` when given). */
export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
export async function type(el, field, value) {
  const f = q(el, `li-input[data-field="${field}"]`);
  f.value = value;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
export async function pick(el, value) {
  q(el, 'li-date').dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } }));
  await wait();
}
/** Open the form and fill it in. */
export async function fill(el, v = {}) {
  await act(el, 'new');
  for (const [k, x] of Object.entries({ product: 'Nocturne', plan: 'studio', seats: '3', label: 'Order 9', ...v })) if (k !== 'until') await type(form(el), k, x);
  await pick(form(el), v.until ?? '2099-12-31');
}

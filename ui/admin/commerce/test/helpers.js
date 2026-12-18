// Mount helpers: an li-commerce-* panel fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { NOW, server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];

/** Mount `tag` over a mock server; `props` are set on the element (stepUp, ...). */
export async function mount(tag, opts = {}, props = {}) {
  const s = server(opts);
  const el = document.createElement(tag);
  Object.assign(el, { api: s.api, now: () => NOW, ...props });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click an li-button by data-act inside an order/variant row. */
export const act = async (el, row, name) => (q(el, `${row} li-button[data-act="${name}"]`).click(), await wait());

/** Type into an li-input by data-field (as its inner input would). */
export async function type(el, field, v, scope = '') {
  const f = q(el, `${scope} li-input[data-field="${field}"]`.trim());
  f.value = v;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}

export const posts = (s) => s.calls.filter((c) => c.method === 'POST');

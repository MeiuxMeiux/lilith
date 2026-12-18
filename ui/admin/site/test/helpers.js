// Mount helpers: li-admin-site fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);

export async function mount(opts = {}) {
  const s = server(opts);
  const el = document.createElement('li-admin-site');
  Object.assign(el, { api: s.api });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click an li-button by data-act. */
export const act = async (el, name) => (q(el, `li-button[data-act="${name}"]`).click(), await wait());

/** Type into the contact li-input (as its inner input would). */
export async function type(el, v) {
  const f = q(el, 'li-input[data-field="contact"]');
  f.value = v;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}

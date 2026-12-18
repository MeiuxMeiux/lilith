// Mount helpers: li-admin-notify fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];

export async function mount(opts = {}) {
  const s = server(opts);
  const el = document.createElement('li-admin-notify');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Fire a kit `change` with `detail` on a li-* control. */
export async function fire(node, detail) {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail }));
  await wait();
}
export const sw = (el, kind) => q(el, `[data-kind="${kind}"] li-switch`);

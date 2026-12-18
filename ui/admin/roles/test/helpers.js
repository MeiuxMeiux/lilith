// Mount helpers: li-admin-roles fed the shell client over the mock server.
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
  const el = document.createElement('li-admin-roles');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { el, s };
}

export const click = async (el, sel) => (q(el, sel).click(), await wait());
export const cell = (el, role, perm) => q(el, `[data-cell="${role}/${perm}"]`);

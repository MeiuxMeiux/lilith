// Mount helpers: li-admin-held fed the shell client over the mock server.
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
  const el = document.createElement('li-admin-held');
  Object.assign(el, { api: s.api, now: () => NOW });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click a row's li-button by data-act. */
export const act = async (el, id, name) => (q(el, `[data-row="${id}"] li-button[data-act="${name}"]`).click(), await wait());

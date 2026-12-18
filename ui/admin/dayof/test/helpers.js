// Mount helpers: li-admin-dayof fed the shell client over the mock day-of server, an in-memory
// queue store, "today" pinned.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { memStore } from '../src/queue.js';
import { server } from './mock.js';

export const NOW = '2027-01-10';
export const wait = async () => {
  for (let i = 0; i < 10; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];

export async function mount(opts = {}, store = memStore()) {
  const s = server(opts);
  const el = document.createElement('li-admin-dayof');
  Object.assign(el, { now: NOW, api: s.api, store });
  document.body.append(el);
  await wait();
  return { el, s, store };
}

/** Click the li-* node matching `sel` inside the panel. */
export async function tap(el, sel) {
  const n = q(el, sel);
  (n.shadowRoot?.querySelector('button') ?? n).click();
  await wait();
}
export async function pick(node, value) {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } }));
  await wait();
}
export const posts = (s) => s.calls.filter((c) => c.method === 'POST');

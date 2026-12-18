// Mount helpers for the media panel and picker: each is fed the shell client.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 16; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
export const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';

export async function mount(opts = {}, tag = 'li-admin-media', props = {}) {
  const s = server(opts);
  const el = document.createElement(tag);
  Object.assign(el, { api: s.api, ...props });
  document.body.append(el);
  await wait();
  return { el, s };
}
export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
export async function type(node, value) {
  node.value = value;
  node.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
export async function fire(node, name, detail) {
  node.dispatchEvent(new CustomEvent(name, { bubbles: true, composed: true, detail }));
  await wait();
}

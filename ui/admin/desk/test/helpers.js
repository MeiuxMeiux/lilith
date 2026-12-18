// Mount helpers: li-admin-desk fed the shell client over the mock server.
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
  const el = document.createElement('li-admin-desk');
  Object.assign(el, { api: s.api });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click an li-button by data-act, inside `scope` (a selector) when given. */
export async function act(el, name, scope = '') {
  q(el, `${scope} li-button[data-act="${name}"]`.trim()).click();
  await wait();
}

/** Type into an li-input by data-field (as its inner input would). */
export async function type(el, field, v, scope = '') {
  const f = q(el, `${scope} li-input[data-field="${field}"]`.trim());
  f.value = v;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}

/** Mount and open the first listed story. */
export async function opened(opts = {}) {
  const m = await mount(opts);
  await act(m.el, 'open', '[data-story="s1"]');
  return m;
}

/** Click any element by selector, then let the panel settle. */
export async function click(el, sel) {
  q(el, sel).click();
  await wait();
}

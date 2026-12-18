// Mount helpers: li-admin-coin fed the shell client over the mock server.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];

/** `step` answers the step-up prompt (and steps the mock up when true). */
export async function mount(opts = {}, step = true) {
  const s = server(opts);
  const el = document.createElement('li-admin-coin');
  s.asked = 0;
  Object.assign(el, { api: s.api, stepUp: async () => (s.asked++, (s.steppedUp = step), step) });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click the li-button with data-act `name` (inside `scope` when given). */
export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
/** Type into an li-input (delegated, so the event bubbles). */
export async function type(el, sel, value) {
  const f = q(el, sel);
  f.value = value;
  f.dispatchEvent(new Event('input', { bubbles: true, composed: true }));
  await wait();
}
/** Flip an li-switch via its change event. */
export async function flip(node, checked) {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { checked } }));
  await wait();
}

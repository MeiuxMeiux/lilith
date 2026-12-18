// Mount helpers: li-admin-runs fed the shell client over the mock runs server, "today" pinned.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const NOW = '2027-01-04';
export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];

/** `step` answers the step-up prompt (and steps the mock up when true). */
export async function mount(opts = {}, step = true) {
  const s = server(opts);
  const el = document.createElement('li-admin-runs');
  s.asked = 0;
  Object.assign(el, { now: NOW, api: s.api, stepUp: async () => (s.asked++, (s.steppedUp = step), step) });
  document.body.append(el);
  await wait();
  return { el, s };
}

/** Click the li-button with data-act `name` (inside `scope` when given). */
export const act = async (el, name, scope = '') => (q(el, `${scope} li-button[data-act="${name}"]`.trim()).click(), await wait());
/** Fire a kit `change` {value} on a li-* control. */
export async function pick(node, value) {
  node.dispatchEvent(new CustomEvent('change', { bubbles: true, composed: true, detail: { value } }));
  await wait();
}

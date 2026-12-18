// Mount helpers for the SMS wizard: the element is fed the shell client and a stepUp stand-in.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async () => {
  for (let i = 0; i < 8; i++) await settle();
};
export const q = (el, sel) => el.shadowRoot.querySelector(sel);
export const qa = (el, sel) => [...el.shadowRoot.querySelectorAll(sel)];
export const text = (el, sel) => q(el, sel)?.textContent.trim() ?? '';

export async function mount(opts = {}) {
  const s = server(opts);
  const el = document.createElement('li-sms-setup');
  el.stepUp = s.stepUp;
  el.api = s.api;
  document.body.append(el);
  await wait();
  s.calls.length = 0; // the initial GET is asserted on its own
  return { el, s };
}

export const act = async (el, name) => (q(el, `li-button[data-act="${name}"]`).click(), await wait());

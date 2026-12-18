// Mount li-admin-account against the mock server and reach into its screens.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async (n = 6) => {
  for (let i = 0; i < n; i++) await settle();
};

export async function mount(setup = () => {}) {
  const s = server();
  setup(s);
  const el = document.createElement('li-admin-account');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { s, el };
}

/** Shadow root of one screen (`devices`, `sessions`, `roles`, `invites`, `recovery`). */
export const screen = (el, name) => el.shadowRoot.querySelector(`li-account-${name}`).shadowRoot;
export const buttons = (root, re) => [...root.querySelectorAll('li-button')].filter((b) => re.test(b.textContent));
export const click = async (b) => (b.shadowRoot.querySelector('button').click(), await wait());
export const confirmStepUp = async (s) => {
  await wait();
  const b = [...s.prompt.shadowRoot.querySelectorAll('li-button')].find((x) => /passkey/.test(x.textContent));
  await click(b);
};
export const storageEmpty = () => localStorage.length === 0 && sessionStorage.length === 0;

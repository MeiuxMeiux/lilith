// Mount li-admin-plugins against the mock kernel and reach into its parts.
import '../src/index.js';
import { settle } from '../../../kit/test/helpers.js';
import { server } from './mock.js';

export const wait = async (n = 8) => {
  for (let i = 0; i < n; i++) await settle();
};

export async function mount(setup = () => {}) {
  const s = server();
  setup(s);
  const el = document.createElement('li-admin-plugins');
  el.api = s.api;
  document.body.append(el);
  await wait();
  return { s, el };
}

export const card = (el, id) => [...el.shadowRoot.querySelectorAll('li-plugin-card')].find((c) => c.plugin?.id === id).shadowRoot;
export const packs = (el) => el.shadowRoot.querySelector('li-admin-packs').shadowRoot;
export const sw = (root) => root.querySelector('li-switch');
export const flip = async (root) => (sw(root).shadowRoot.querySelector('[role="switch"]').click(), await wait());
export const button = (root, act) => root.querySelector(`li-button[data-act="${act}"]`);
export const click = async (b) => (b.shadowRoot.querySelector('button').click(), await wait());
export const status = (root) => root.querySelector('[role="status"][aria-live]').textContent;
export const confirmStepUp = async (s) => {
  await wait();
  const b = [...s.prompt.shadowRoot.querySelectorAll('li-button')].find((x) => /passkey/i.test(x.textContent));
  await click(b);
};
export const drop = async (root, file) => {
  const fd = root.querySelector('li-file-drop');
  fd.dispatchEvent(new CustomEvent('files', { bubbles: true, composed: true, detail: { files: file ? [file] : [], rejected: [] } }));
  await wait();
};
export const zip = (name = 'dusk.zip') => new File([new Uint8Array([0x50, 0x4b, 3, 4])], name, { type: 'application/zip' });

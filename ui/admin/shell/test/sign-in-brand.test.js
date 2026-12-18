// UI review 12-15 #14: the sign-in card names the product (prop, else the page's
// <meta name="application-name">, which the server writes before anyone signs in) and links
// back to the site root.
import { afterEach, describe, expect, it } from 'vitest';
import '../src/index.js';
import { cleanup, settle } from '../../../kit/test/helpers.js';

const meta = (v) => {
  const m = document.createElement('meta');
  m.name = 'application-name';
  m.content = v;
  document.head.append(m);
};
async function mount(product) {
  const el = document.createElement('li-admin-sign-in');
  if (product) el.setAttribute('product', product);
  document.body.append(el);
  for (let i = 0; i < 4; i++) await settle();
  return el.shadowRoot;
}
afterEach(() => (cleanup(), document.head.querySelectorAll('meta[name="application-name"]').forEach((m) => m.remove())));

describe('sign-in brand', () => {
  it('names the product from the page meta and links back to the site', async () => {
    meta('Nocturne');
    const root = await mount();
    expect(root.querySelector('.brand').textContent).toBe('Nocturne');
    expect(root.querySelector('main').getAttribute('aria-labelledby')).toBe('b t');
    const back = root.querySelector('a.back');
    expect(back.getAttribute('href')).toBe('/');
    expect(back.textContent).toBe('Back to Nocturne');
  });

  it('the product prop wins over the meta', async () => {
    meta('Page Name');
    const root = await mount('Prop Name');
    expect(root.querySelector('.brand').textContent).toBe('Prop Name');
  });

  it('with no name: no brand line, a plain way back', async () => {
    const root = await mount();
    expect(root.querySelector('.brand')).toBeNull();
    expect(root.querySelector('a.back').textContent).toBe('Back to the site');
  });
});

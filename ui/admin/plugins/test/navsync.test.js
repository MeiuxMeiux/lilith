// A plugin turned on or off changes which panels the admin nav lists: the panel tells the
// shell (document `li-nav-changed`, which the shell answers with a nav refresh), so a new
// panel shows without a page reload. A refused toggle changes nothing and says nothing.
import { afterEach, describe, expect, it } from 'vitest';
import { cleanup } from '../../../kit/test/helpers.js';
import { card, flip, mount } from './helpers.js';

afterEach(() => (cleanup(), localStorage.clear(), sessionStorage.clear()));

describe('plugins panel -> admin nav', () => {
  it('a toggle that lands fires li-nav-changed once; a refused one does not', async () => {
    let n = 0;
    const on = () => n++;
    document.addEventListener('li-nav-changed', on);
    try {
      const { el } = await mount();
      await flip(card(el, 'nocturne-events'));
      expect(n).toBe(1);
      await flip(card(el, 'nocturne-mail')); // events now off -> 409
      expect(n).toBe(1);
    } finally {
      document.removeEventListener('li-nav-changed', on);
    }
  });
});

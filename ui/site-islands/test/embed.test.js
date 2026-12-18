// DS-05 embed island (happy-dom): nothing third-party before the click; one click swaps the
// facade button for the provider iframe (focused); unknown provider/media = facade stays.
// The player URLs match embed_providers::player via the shared vectors (Rust reads them too).
import { beforeEach, describe, expect, it } from 'vitest';
import embed, { player } from '../embed.js';

import vectors from './embed-vectors.json';
const facade = (p, m) => {
  document.body.innerHTML = `<div class="li-embed li-facade" data-island="embed" data-provider="${p}" ` +
    `data-media="${m}"><button type="button" class="li-facade-play" aria-label="Play: Late set">` +
    '<span class="li-facade-art" aria-hidden="true"></span><span class="li-facade-title">Late set</span></button></div>';
  return document.body.firstElementChild;
};
beforeEach(() => { document.body.innerHTML = ''; });

describe('player', () => {
  it.each(vectors)('%s %s mirrors the server builder', (p, m, url) => {
    expect(player(p, m)).toBe(url);
  });
  it('refuses unknown providers and unsafe media', () => {
    for (const [p, m] of [['vimeo', '123'], ['toString', 'x'], ['__proto__', 'x'], ['youtube', ''],
      ['youtube', '../x'], ['soundcloud', 'a/b?c'], ['spotify', 'a"b'], ['bandcamp', 'album=x'],
      ['soundcloud', 'a/b/c/d/e'], ['youtube', undefined]]) expect(player(p, m)).toBeNull();
  });
});

describe('embed island', () => {
  it('loads nothing before the click', () => {
    const el = facade('soundcloud', 'nocturne/after-hours-01');
    embed(el);
    expect(el.querySelector('iframe')).toBeNull();
    expect(el.innerHTML).not.toMatch(/soundcloud\.com|https?:/);
  });
  it('one click swaps in the focused player', () => {
    const el = facade('soundcloud', 'nocturne/after-hours-01');
    embed(el);
    el.querySelector('button').click();
    const f = el.querySelector('iframe');
    expect(el.querySelector('button')).toBeNull();
    expect(f.src).toBe(vectors[0][2]);
    expect(f.title).toBe('Play: Late set');
    expect(f.getAttribute('allow')).toContain('autoplay');
    expect(document.activeElement).toBe(f);
    expect(el.hasAttribute('data-playing')).toBe(true);
  });
  it('keyboard: Enter/Space on the real button is a click', () => {
    const el = facade('youtube', 'dQw4w9WgXcQ');
    embed(el);
    const b = el.querySelector('button');
    expect(b.type).toBe('button');
    b.focus();
    b.dispatchEvent(new MouseEvent('click', { bubbles: true }));
    expect(el.querySelector('iframe').src).toBe(vectors[2][2]);
  });
  it('unknown provider or bad media: the facade is left alone', () => {
    for (const [p, m] of [['vimeo', '1'], ['youtube', 'bad id']]) {
      const el = facade(p, m);
      embed(el);
      el.querySelector('button').click();
      expect(el.querySelector('iframe')).toBeNull();
    }
  });
});

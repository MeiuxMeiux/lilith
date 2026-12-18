// DS-25 mixes island (happy-dom): genre keys in first-seen order; nothing third-party before
// a press; the chip row is an aria-pressed filter; one card player at a time (the other
// card gets its button back); with data-bar the player sits in the mini bar, the widget
// script is the only extra script, and a fresh page offers Resume without loading anything.
import { beforeEach, describe, expect, it } from 'vitest';
import mixes, { genres, KEY, mark, saved } from '../mixes.js';

const card = (slug, title, keys) => `<li class="li-mix" data-genres="${keys}"><div class="li-mix-body">` +
  `<h3 class="li-mix-title">${title}</h3></div><button type="button" class="li-mix-play" ` +
  `data-provider="soundcloud" data-media="nocturne/${slug}" aria-label="Play: ${title}"></button></li>`;
const list = (bar = false) => {
  document.body.innerHTML = `<section class="li-mixes" data-island="mixes"${bar ? ' data-bar' : ''}>` +
    `<ul class="li-mix-list">${card('late-set', 'Late Set', 'house|disco')}${card('warm-up', 'Warm Up', 'disco')}` +
    `${card('dawn', 'Dawn', 'techno')}</ul></section>`;
  const root = document.body.firstElementChild;
  mixes(root);
  return root;
};
const cards = () => [...document.querySelectorAll('.li-mix')];
const play = (i) => cards()[i].querySelector('button.li-mix-play').click();
beforeEach(() => {
  document.body.innerHTML = '';
  document.head.querySelectorAll('script').forEach((s) => s.remove());
  sessionStorage.clear();
});

describe('genres', () => {
  it('collects keys once, in first-seen order', () => {
    const els = ['house|disco', '', 'disco|techno'].map((g) => ({ dataset: { genres: g } }));
    expect(genres(els)).toEqual(['house', 'disco', 'techno']);
  });
});

describe('cards', () => {
  it('loads nothing third-party before a press', () => {
    list();
    expect(document.querySelector('iframe')).toBeNull();
    expect(document.head.querySelector('script')).toBeNull();
  });
  it('builds an aria-pressed chip filter', () => {
    const root = list();
    const chips = [...root.querySelectorAll('.li-mix-filter button')];
    expect(chips.map((b) => b.textContent)).toEqual(['All', 'house', 'disco', 'techno']);
    expect(root.querySelector('.li-mix-filter').getAttribute('role')).toBe('group');
    chips[3].click();
    expect(cards().map((c) => c.hidden)).toEqual([true, true, false]);
    expect(chips[3].getAttribute('aria-pressed')).toBe('true');
    expect(chips[0].getAttribute('aria-pressed')).toBe('false');
    chips[0].click();
    expect(cards().every((c) => !c.hidden)).toBe(true);
  });
  it('plays one card at a time, without the widget script', () => {
    list();
    play(0);
    expect(cards()[0].querySelector('iframe').src).toContain('w.soundcloud.com/player/');
    play(1);
    expect(document.querySelectorAll('iframe')).toHaveLength(1);
    expect(cards()[1].querySelector('iframe')).not.toBeNull();
    expect(cards()[0].querySelector('button.li-mix-play')).not.toBeNull();
    expect(document.head.querySelector('script')).toBeNull();
    expect(saved()).toBeNull();
  });
});

describe('mini bar', () => {
  it('puts the player in the bar, loads only the widget script, saves the mix', () => {
    list(true);
    play(0);
    expect(document.querySelector('.li-mixbar iframe')).not.toBeNull();
    expect(document.querySelector('.li-mix iframe')).toBeNull();
    const s = [...document.head.querySelectorAll('script')].map((x) => x.src);
    expect(s).toEqual(['https://w.soundcloud.com/player/api.js']);
    expect(saved()).toMatchObject({ provider: 'soundcloud', media: 'nocturne/late-set', title: 'Late Set', at: 0 });
    document.querySelector('.li-mixbar button').click(); // Close
    expect(document.querySelector('.li-mixbar')).toBeNull();
    expect(saved()).toBeNull();
  });
  it('offers Resume on a fresh page and waits for the press', () => {
    sessionStorage.setItem(KEY, JSON.stringify({ provider: 'soundcloud', media: 'nocturne/dawn', title: 'Dawn', at: 30 }));
    list(true);
    const resume = document.querySelector('.li-mixbar button');
    expect(resume.textContent).toBe('Resume: Dawn');
    expect(document.querySelector('iframe')).toBeNull();
    resume.click();
    expect(document.querySelector('.li-mixbar iframe')).not.toBeNull();
  });
  it('ignores a saved mix it cannot play', () => {
    sessionStorage.setItem(KEY, JSON.stringify({ provider: 'vimeo', media: '1', title: 'X' }));
    list(true);
    expect(document.querySelector('.li-mixbar')).toBeNull();
  });
});

describe('mark', () => {
  it('sets state and clamps position on bar and card', () => {
    const b = document.createElement('div');
    const c = document.createElement('li');
    mark(b, c, 'playing', 1.7);
    expect([b.dataset.state, c.dataset.state]).toEqual(['playing', 'playing']);
    expect(b.style.getPropertyValue('--li-pos')).toBe('1');
    mark(b, null, null, -2);
    expect(b.style.getPropertyValue('--li-pos')).toBe('0');
    expect(b.dataset.state).toBe('playing');
  });
});

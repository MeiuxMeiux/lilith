import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../components/Player.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

const TRACKS = [0, 1, 2].map((i) => ({ src: `/media/t${i}.m4a`, title: `Song ${i}`, artist: 'Nocturne' }));
let handlers;
const session = () => ({ setActionHandler: (a, f) => (f ? (handlers[a] = f) : delete handlers[a]), setPositionState() {}, metadata: null, playbackState: 'none' });

beforeEach(() => {
  handlers = {};
  sessionStorage.clear();
  Object.defineProperty(navigator, 'mediaSession', { value: session(), configurable: true, writable: true });
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function () {
    Object.defineProperty(this, 'paused', { value: false, configurable: true });
    this.dispatchEvent(new Event('play'));
    return Promise.resolve();
  });
  vi.spyOn(HTMLMediaElement.prototype, 'pause').mockImplementation(function () {
    Object.defineProperty(this, 'paused', { value: true, configurable: true });
    this.dispatchEvent(new Event('pause'));
  });
});
afterEach(() => (cleanup(), vi.restoreAllMocks()));

async function player(attrs = '') {
  const w = await mount(`<div class="shell"><li-player ${attrs}></li-player></div>`);
  const p = w.querySelector('li-player');
  p.tracks = TRACKS;
  await settle();
  return p;
}
const press = async (p, act) => ($(p, `button[data-act=${act}]`).click(), settle());
const src = (p) => p.media.getAttribute('src');

describe('li-player', () => {
  it('shows the first track, plays, and preloads the next', async () => {
    const p = await player();
    expect($(p, '[data-now]').textContent).toBe('Song 0');
    expect(src(p)).toBe('/media/t0.m4a');
    expect($(p, 'audio.ahead').getAttribute('src')).toBe('/media/t1.m4a');
    const states = [];
    p.addEventListener('playstate', (e) => states.push(e.detail.playing));
    await press(p, 'play');
    expect($(p, 'button[data-act=play]').getAttribute('aria-label')).toBe('Pause');
    expect(navigator.mediaSession.playbackState).toBe('playing');
    expect(navigator.mediaSession.metadata.title).toBe('Song 0');
    await press(p, 'next');
    expect(src(p)).toBe('/media/t1.m4a');
    expect(states.every(Boolean)).toBe(true); // next while playing keeps playing
    expect(HTMLMediaElement.prototype.play).toHaveBeenCalledTimes(2);
  });

  it('MediaSession next/prev/pause drive the player', async () => {
    const p = await player();
    handlers.nexttrack();
    await settle();
    expect($(p, '[data-now]').textContent).toBe('Song 1');
    handlers.previoustrack();
    await settle();
    expect($(p, '[data-now]').textContent).toBe('Song 0');
    handlers.play();
    handlers.pause();
    await settle();
    expect(navigator.mediaSession.playbackState).toBe('paused');
    expect(Object.keys(handlers)).toEqual(expect.arrayContaining(['seekto', 'seekforward', 'stop']));
  });

  it('the queue survives navigation: a new page restores track and mode', async () => {
    let p = await player();
    await press(p, 'next');
    await press(p, 'repeat');
    cleanup(); // full page load: the element is gone, sessionStorage stays
    p = await player();
    expect($(p, '[data-now]').textContent).toBe('Song 1');
    expect($(p, 'button[data-act=repeat]').getAttribute('aria-label')).toBe('Repeat: one');
    // A different list on the next page replaces the queue.
    p.tracks = [{ src: '/media/other.m4a', title: 'Other' }];
    await settle();
    expect($(p, '[data-now]').textContent).toBe('Other');
  });

  it('persist="" keeps nothing; full layout lists the queue and jumps on click', async () => {
    const p = await player('persist="" layout="full"');
    expect(sessionStorage.length).toBe(0);
    const rows = p.shadowRoot.querySelectorAll('.queue .row');
    expect(rows).toHaveLength(3);
    rows[2].click();
    await settle();
    expect(src(p)).toBe('/media/t2.m4a');
    expect(rows[2].getAttribute('aria-current')).toBe('true');
    expect($(p, 'button[data-act=play]').getAttribute('aria-label')).toBe('Pause');
  });

  it('track end: repeat off stops after the last track', async () => {
    const p = await player();
    await press(p, 'repeat');
    await press(p, 'repeat');
    expect(p.shadowRoot.querySelector('.queue')).toBeNull();
    for (let i = 0; i < 2; i++) await press(p, 'next');
    p.media.dispatchEvent(new Event('ended'));
    await settle();
    expect(src(p)).toBe('/media/t2.m4a');
    expect(HTMLMediaElement.prototype.play).not.toHaveBeenCalled();
  });

  it('empty player: controls disabled, no native controls rendered', async () => {
    const w = await mount('<li-player persist=""></li-player>');
    expect($(w, '[data-now]').textContent).toBe('Nothing queued');
    expect($(w, 'button[data-act=play]').disabled).toBe(true);
    expect(w.shadowRoot.querySelector('audio[controls], input, select')).toBeNull();
  });
});

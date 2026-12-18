import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import '../components/Player.svelte';
import '../components/Viz.svelte';
import { $, cleanup, mount, settle } from './helpers.js';

// No Web Audio or WebGL in happy-dom: a fake AudioContext and a fake VizeiuxLite global
// stand in, so the test covers the wiring (graph once, loader, settings, failure path).
let made, decks, attachOk;
class FakeCtx {
  constructor() { made.ctx++; this.destination = { dest: true }; this.resume = vi.fn(() => Promise.resolve()); }
  createMediaElementSource(el) { made.src++; return { el, connect: vi.fn() }; }
}
const fakeLite = () => ({
  version: '9.9.9',
  create: vi.fn((o) => {
    const d = { o, set: vi.fn(), attach: vi.fn(async () => attachOk) };
    decks.push(d);
    return d;
  }),
});

beforeEach(() => {
  made = { ctx: 0, src: 0 }; decks = []; attachOk = true;
  globalThis.AudioContext = FakeCtx;
  globalThis.VizeiuxLite = fakeLite();
  sessionStorage.clear();
  vi.spyOn(HTMLMediaElement.prototype, 'play').mockImplementation(function () {
    Object.defineProperty(this, 'paused', { value: false, configurable: true });
    this.dispatchEvent(new Event('play'));
    return Promise.resolve();
  });
});
afterEach(() => {
  cleanup(); vi.restoreAllMocks();
  delete globalThis.AudioContext; delete globalThis.VizeiuxLite;
  document.head.querySelectorAll('script[data-li-viz]').forEach((s) => s.remove());
});

async function rig(vizAttrs = '') {
  const w = await mount(`<div><li-player id="pl"></li-player><li-viz for="pl" ${vizAttrs}></li-viz></div>`);
  const p = w.querySelector('li-player');
  p.tracks = [{ src: '/media/a.m4a', title: 'A' }];
  await settle();
  return { p, v: w.querySelector('li-viz') };
}
const halt = (p) => { Object.defineProperty(p.media, 'paused', { value: true, configurable: true }); p.media.dispatchEvent(new Event('pause')); };
const play = async (p) => { $(p, 'button[data-act=play]').click(); await settle(); await settle(); };

describe('li-viz', () => {
  it('stays idle until the player plays, then attaches once to player.media', async () => {
    const { p, v } = await rig('src="/v/" mode="locked" preset="Nocturne one" seconds="20"');
    expect($(v, 'canvas').getAttribute('aria-hidden')).toBe('true');
    expect(made.ctx).toBe(0);
    const states = [];
    v.addEventListener('vizstate', (e) => states.push(e.detail));
    await play(p);
    expect(made).toEqual({ ctx: 1, src: 1 });
    const d = decks[0];
    expect(d.o.vendorBase).toBe('/v/vendor/');
    expect(d.o.canvas).toBe($(v, 'canvas'));
    expect(d.set).toHaveBeenCalledWith(expect.objectContaining({ mode: 'locked', preset: 'Nocturne one', seconds: 20, calm: 'auto' }));
    const [ctx, node] = d.attach.mock.calls[0];
    expect(node.el).toBe(p.media);
    expect(node.connect).toHaveBeenCalledWith(ctx.destination); // the sound still reaches the speakers
    expect(v.dataset.state).toBe('on');
    expect(states).toEqual([{ on: true, version: '9.9.9' }]);
    halt(p);
    await play(p);
    expect(made).toEqual({ ctx: 1, src: 1 });
    expect(decks).toHaveLength(1);
  });

  it('passes prop changes to the deck', async () => {
    const { p, v } = await rig();
    await play(p);
    v.mode = 'off';
    v.calm = 'on';
    await settle();
    expect(decks[0].set).toHaveBeenLastCalledWith(expect.objectContaining({ mode: 'off', calm: true }));
    v.mode = 'bogus';
    await settle();
    expect(decks[0].set).toHaveBeenLastCalledWith(expect.objectContaining({ mode: 'auto' }));
  });

  it('fails closed: no Web Audio, refused attach or missing player = state off, no throw', async () => {
    delete globalThis.AudioContext;
    const a = await rig();
    await play(a.p);
    expect(a.v.dataset.state).toBe('off');
    expect(decks).toHaveLength(0);
    cleanup();
    const lone = await mount('<li-viz for="nobody"></li-viz>');
    expect(lone.dataset.state).toBeUndefined();
  });

  it('a refused attach is off, and the next play retries', async () => {
    attachOk = false;
    const { p, v } = await rig();
    await play(p);
    expect(v.dataset.state).toBe('off');
    attachOk = true;
    halt(p);
    await play(p);
    expect(v.dataset.state).toBe('on');
    expect(made.src).toBe(1); // the graph is per media element, built once
  });

  it('loads the engine from src with a plain script tag when it is not loaded yet', async () => {
    delete globalThis.VizeiuxLite;
    let s = null;
    vi.spyOn(document.head, 'append').mockImplementation((el) => (s = el)); // happy-dom runs no scripts
    const { p, v } = await rig('src="/vendor/vizeiux/"');
    await play(p);
    expect(s.getAttribute('src')).toBe('/vendor/vizeiux/vizeiux-lite.js');
    globalThis.VizeiuxLite = fakeLite();
    s.onload();
    await settle(); await settle();
    expect(v.dataset.state).toBe('on');
  });
});

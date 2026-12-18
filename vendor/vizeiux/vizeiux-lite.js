/*
 * vizeiux-lite.js — the lite tier: one Milkdrop deck on any Web Audio node.
 *
 * For hosts that own their own audio graph and page (a radio stream, a kiosk,
 * an attract loop) and want the visualizer without the full engine's DOM,
 * Lab and mixer. Self-contained: no globals besides window.VizeiuxLite, no
 * host config, no storage. Butterchurn and the preset packs load lazily from
 * `vendorBase` (the dist's vendor/ folder, copied next to this file).
 *
 *   const lite = VizeiuxLite.create({ canvas, vendorBase: 'vendor/' });
 *   await lite.load();                 // preset names, before any audio
 *   await lite.attach(ctx, sourceNode); // the node driver: any AudioNode
 *   lite.set({ mode: 'auto', seconds: 32, blend: 2.7, chaos: 0.4 });
 *
 * Modes: 'auto' rotates a shuffled bag every `seconds` (chaos > 0 lets a bass
 * hit cut early), 'locked' holds `preset`, 'off' stops rendering.
 *
 * calm ('auto' | true | false, default 'auto' = on under prefers-reduced-motion):
 * the photosensitivity guard (WCAG 2.3.1, same code as core/calm.js): no early
 * bass cuts, blends of at least CALM_BLEND seconds, and a luminance limiter that
 * holds the last calm frame rather than swing more than 3 times a second.
 */
(() => {
  'use strict';
  const BASE_PACK = ['butterchurnPresets.min.js', 'butterchurnPresets'];
  const DEFAULT_PACKS = [['butterchurnPresetsExtra.min.js', 'butterchurnPresetsExtra'], ['butterchurnPresetsBaron.min.js', 'butterchurnPresetsBaron']];
  const DEFAULTS = { mode: 'auto', preset: '', seconds: 32, blend: 2.7, chaos: 0, calm: 'auto' };
  const BEAT_RATIO = 1.45;
  const CALM_BLEND = 5.4;

  // calm-limiter:begin
  // A swing is a change of mean luminance (0..1) by more than `threshold` from
  // the last turning point; a slow fade in one direction is a single swing, a
  // strobe is one swing per edge. step() returns true when the frame would be
  // swing number maxSwings + 1 inside windowMs: the caller keeps showing the
  // previous frame instead, so the shown picture never swings more often.
  function createCalmLimiter(opts) {
    const o = opts || {};
    const threshold = o.threshold ?? 0.1;
    const maxSwings = o.maxSwings ?? 3;
    const windowMs = o.windowMs ?? 1000;
    let dir = 0;        // direction of the current run: +1 brighter, -1 darker, 0 none yet
    let ext = NaN;      // the extreme of the current run (the anchor while dir is 0)
    let swings = [];    // times of the counted swings, oldest first
    const prune = (t) => { while (swings.length && t - swings[0] >= windowMs) swings.shift(); };
    function step(lum, t) {
      if (!Number.isFinite(lum) || !Number.isFinite(t)) return false;
      if (!Number.isFinite(ext)) { ext = lum; return false; }
      prune(t);
      let turn = 0;
      if (dir === 0) {
        if (Math.abs(lum - ext) > threshold) turn = lum > ext ? 1 : -1;
      } else if ((lum - ext) * dir >= 0) {
        ext = lum;                        // the run goes on: no new swing
        return false;
      } else if (Math.abs(lum - ext) > threshold) {
        turn = -dir;
      }
      if (!turn) return false;
      if (swings.length >= maxSwings) return true;
      swings.push(t);
      dir = turn;
      ext = lum;
      return false;
    }
    return {
      step,
      swingsIn: (t) => { prune(t); return swings.length; },
      reset() { dir = 0; ext = NaN; swings = []; },
    };
  }

  // The guard on a live canvas: call frame(t) right after each render (the
  // readback needs the drawing buffer of this frame). Holding = a copy of the
  // last calm frame laid over `source` at its opacity, faded out on release.
  function createCalmGuard(source, opts) {
    const o = opts || {};
    const limiter = createCalmLimiter(o);
    const FADE_MS = 300;
    const probe = document.createElement('canvas');
    probe.width = 16; probe.height = 16;
    const pctx = probe.getContext('2d', { willReadFrequently: true });
    const held = document.createElement('canvas');
    held.className = 'viz-calm-hold';
    held.setAttribute('aria-hidden', 'true');
    held.style.cssText = 'position:fixed;inset:0;width:100%;height:100%;pointer-events:none;opacity:0';
    const hctx = held.getContext('2d');
    source.after(held);
    let holding = false, fadeUntil = 0, holds = 0, frames = 0, costMs = 0;
    function frame(t) {
      const t0 = performance.now();
      try {
        pctx.drawImage(source, 0, 0, 16, 16);
        const d = pctx.getImageData(0, 0, 16, 16).data;
        let sum = 0;
        for (let i = 0; i < d.length; i += 4) sum += 0.2126 * d[i] + 0.7152 * d[i + 1] + 0.0722 * d[i + 2];
        if (limiter.step(sum / (256 * 255), t)) {
          if (!holding) {
            const cs = getComputedStyle(source);
            held.style.transition = 'none';
            held.style.zIndex = cs.zIndex;
            held.style.filter = cs.filter;
            held.style.transform = cs.transform;
            held.style.opacity = cs.opacity;
            holding = true;
            holds++;
          }
        } else if (holding) {
          holding = false;
          fadeUntil = t0 + FADE_MS;
          held.style.transition = `opacity ${FADE_MS}ms linear`;
          held.style.opacity = '0';
        } else if (t0 >= fadeUntil) {
          const w = Math.min(source.width, 480);
          const h = Math.max(1, Math.round(source.height * w / Math.max(1, source.width)));
          if (held.width !== w) held.width = w;
          if (held.height !== h) held.height = h;
          hctx.drawImage(source, 0, 0, w, h);
        }
      } catch (_) { /* lost context or tainted canvas: no guard this frame */ }
      costMs += performance.now() - t0;
      frames++;
    }
    function stop() {
      holding = false;
      held.style.transition = 'none';
      held.style.opacity = '0';
      limiter.reset();
    }
    function remove() { stop(); held.remove(); }
    const state = () => ({ holding, holds, frames, avgMs: frames ? +(costMs / frames).toFixed(3) : 0 });
    return { frame, stop, remove, state, limiter };
  }
  // calm-limiter:end

  function calmWanted(mode) {
    if (mode === true || mode === 'on') return true;
    if (mode === false || mode === 'off') return false;
    try { return matchMedia('(prefers-reduced-motion: reduce)').matches; } catch { return false; }
  }

  const scripts = new Map();
  function loadScript(src) {
    if (!scripts.has(src)) {
      scripts.set(src, new Promise((ok, fail) => {
        const s = document.createElement('script');
        s.src = src; s.onload = ok; s.onerror = () => { scripts.delete(src); fail(new Error(`could not load ${src}`)); };
        document.head.append(s);
      }));
    }
    return scripts.get(src);
  }

  function create(opts = {}) {
    let canvas = opts.canvas || null;
    const vendor = opts.vendorBase ?? 'vendor/';
    const extraPacks = opts.packs || DEFAULT_PACKS;
    const maxDpr = opts.maxDpr || 1.5;
    let cur = { ...DEFAULTS };
    let viz = null, pool = {}, bag = [], timer = 0, since = 0, loaded = '', raf = 0;
    let analyser = null, bins = null, bassAvg = 0, packs = null, guard = null;
    const calm = () => calmWanted(cur.calm);

    const addPack = (p) => { const g = p?.default || p; if (g?.getPresets) { Object.assign(pool, g.getPresets()); bag = []; } };
    const names = () => Object.keys(pool).sort((a, b) => a.localeCompare(b));

    // every pack, without audio, so a control surface can list names early
    function load() {
      packs = packs || (async () => {
        await loadScript(vendor + 'butterchurn.min.js');
        await loadScript(vendor + BASE_PACK[0]);
        addPack(window[BASE_PACK[1]]);
        const extras = Promise.allSettled(extraPacks.map(async ([file, global]) => {
          await loadScript(vendor + file);
          addPack(window[global]);
          if (cur.mode === 'locked') hold();
        }));
        return { extras };
      })();
      return packs.then(async ({ extras }) => { await extras; return names(); });
    }

    function resize() {
      if (!canvas) return;
      const dpr = Math.min(window.devicePixelRatio || 1, maxDpr);
      canvas.width = Math.round(innerWidth * dpr); canvas.height = Math.round(innerHeight * dpr);
      if (viz) viz.setRendererSize(canvas.width, canvas.height);
    }

    function show(name, blend = cur.blend) {
      if (!viz || !pool[name]) return false;
      if (calm()) blend = Math.max(Number(blend) || 0, CALM_BLEND);
      try { viz.loadPreset(pool[name], blend); loaded = name; return true; } catch { return false; } // a broken preset is skipped next time
    }
    function schedule() {
      clearTimeout(timer);
      since = performance.now();
      if (cur.mode === 'auto') timer = setTimeout(() => next(), cur.seconds * 1000);
    }
    function next(blend = cur.blend) {
      const all = Object.keys(pool);
      if (!viz || !all.length || cur.mode !== 'auto') return;
      if (!bag.length) bag = all.slice().sort(() => Math.random() - 0.5);
      show(bag.pop(), blend);
      schedule();
    }
    function hold() {
      if (viz && cur.preset && loaded !== cur.preset) show(cur.preset, cur.blend);
    }

    // chaos shortens the wait, then the next bass hit changes the picture
    function onBeat() {
      if (!analyser || cur.mode !== 'auto' || cur.chaos <= 0 || calm()) return;
      analyser.getByteFrequencyData(bins);
      const bass = (bins[1] + bins[2] + bins[3]) / 3;
      const hit = bass > 40 && bass > bassAvg * BEAT_RATIO;
      bassAvg = bassAvg * 0.95 + bass * 0.05;
      if (hit && performance.now() - since > cur.seconds * 1000 * (1 - 0.9 * cur.chaos)) next();
    }
    function frame(t) {
      raf = 0;
      if (!viz || cur.mode === 'off') return;
      viz.render();
      if (calm() && canvas) {
        if (!guard) guard = createCalmGuard(canvas);
        guard.frame(t);
      } else if (guard) guard.stop();
      onBeat();
      raf = requestAnimationFrame(frame);
    }

    function set(next_) {
      const before = cur;
      cur = { ...DEFAULTS, ...(next_ || {}) };
      cur.seconds = Math.max(1, Number(cur.seconds) || DEFAULTS.seconds);
      cur.chaos = Math.min(1, Math.max(0, Number(cur.chaos) || 0));
      if (!viz) return;
      if (cur.mode === 'off') { clearTimeout(timer); return; }
      if (before.mode === 'off' && !raf) raf = requestAnimationFrame(frame);
      if (cur.mode === 'locked') { clearTimeout(timer); hold(); return; }
      if (before.mode !== 'auto') next();
      else if (before.seconds !== cur.seconds) schedule();
    }

    // the node driver: any AudioNode in the host's graph feeds the deck
    async function attach(ctx, source, cv = canvas) {
      if (guard && cv !== canvas) { guard.remove(); guard = null; }
      canvas = cv;
      load().catch(() => {});
      try { await packs; } catch { return false; } // no visualizer; the host's audio is untouched
      const bc = window.butterchurn?.default || window.butterchurn;
      if (!bc || !canvas) return false;
      resize();
      viz = bc.createVisualizer(ctx, canvas, { width: canvas.width, height: canvas.height, pixelRatio: 1, textureRatio: 1 });
      viz.connectAudio(source);
      analyser = ctx.createAnalyser();
      analyser.fftSize = 512;
      bins = new Uint8Array(analyser.frequencyBinCount);
      source.connect(analyser);
      if (cur.mode === 'locked') hold();
      else next(0);
      raf = requestAnimationFrame(frame);
      return true;
    }

    return {
      load, names, attach, set, show, next, resize,
      current: () => loaded,
      calm: () => ({ on: calm(), mode: cur.calm, guard: guard ? guard.state() : null }),
      get settings() { return { ...cur }; },
      get attached() { return !!viz; },
      setCanvas(cv) { if (guard && cv !== canvas) { guard.remove(); guard = null; } canvas = cv; },
    };
  }

  window.VizeiuxLite = { create, version: '0.1.1' };
})();

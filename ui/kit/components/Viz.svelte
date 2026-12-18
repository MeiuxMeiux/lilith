<svelte:options
  customElement={{
    tag: 'li-viz',
    shadow: 'open',
    props: {
      for: { type: 'String' },
      src: { type: 'String' },
      mode: { type: 'String' },
      preset: { type: 'String' },
      seconds: { type: 'Number' },
      blend: { type: 'Number' },
      chaos: { type: 'Number' },
      calm: { type: 'String' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-viz: the vendored Vizeiux lite tier (one Milkdrop deck) driven by an li-player.
  // `for` = the player's id; on its first `playstate {playing:true}` (a user gesture, so the
  // AudioContext may start) li-viz routes `player.media` through Web Audio, loads
  // `${src}vizeiux-lite.js` + packs from `${src}vendor/` and attaches. Modes auto|locked|off,
  // calm auto|on|off (auto = on under prefers-reduced-motion: WCAG 2.3.1 limiter in lite).
  // The canvas is decorative (aria-hidden). Any failure leaves the audio playing and sets
  // data-state="off". The engine compiles presets with `new Function`: a page that mounts
  // li-viz needs 'unsafe-eval' in its script-src (opt-in, that page only); everything else
  // stays strict. Media must be same-origin (Web Audio silences cross-origin sources).
  // Events: vizstate {on, version?}.
  import { emit, kit } from '../src/host.js';
  import { graphFor, loadLite, playerOf, settings } from '../src/viz.js';
  import css from './viz.css?inline';

  let { for: target = '', src = '/vendor/vizeiux/', mode = 'auto', preset = '', seconds = 32, blend = 2.7, chaos = 0, calm = 'auto' } = $props();
  const me = $host();
  let canvas = $state();
  let deck = null;
  let busy = false;
  const opts = $derived(settings({ mode, preset, seconds, blend, chaos, calm }));

  function mark(on, version) {
    me.dataset.state = on ? 'on' : 'off';
    emit(me, 'vizstate', on ? { on, version } : { on });
  }

  async function start() {
    const media = playerOf(target)?.media;
    if (deck) return void (media && graphFor(media)?.ctx.resume?.());
    if (busy) return;
    if (!media || !canvas) return mark(false);
    busy = true;
    try {
      const graph = graphFor(media);
      if (!graph) throw new Error('no Web Audio');
      await graph.ctx.resume?.();
      const VL = await loadLite(src);
      const d = VL.create({ canvas, vendorBase: `${src}vendor/` });
      d.set(opts);
      if (!(await d.attach(graph.ctx, graph.node))) throw new Error('attach refused');
      deck = d;
      mark(true, VL.version);
    } catch {
      mark(false); // the sound keeps playing; a later play retries
    } finally {
      busy = false;
    }
  }

  // follow the player's playstate (bubbling + composed, so order of definition does not matter)
  $effect(() => {
    const on = (e) => e.detail?.playing && e.target === playerOf(target) && start();
    document.addEventListener('playstate', on);
    const m = playerOf(target)?.media;
    if (m && !m.paused) start();
    return () => document.removeEventListener('playstate', on);
  });
  $effect(() => {
    const s = opts;
    deck?.set(s);
  });
  $effect(() => () => deck?.set({ ...opts, mode: 'off' }));
</script>

<div class="viz" part="viz">
  <canvas bind:this={canvas} part="canvas" aria-hidden="true"></canvas>
</div>

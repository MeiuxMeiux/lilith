<svelte:options
  customElement={{
    tag: 'li-textfx',
    shadow: 'open',
    props: {
      text: { type: 'String' },
      effect: { type: 'String' },
      seed: { type: 'String' },
      duration: { type: 'Number' },
      loop: { type: 'Boolean' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-textfx: seeded, deterministic text animation (textfx/: frame(text, effect, t, seed)).
  // effect chains with '+', e.g. "type+dust". The real text stays in the shadow DOM (readers,
  // selection, search); the canvas is aria-hidden and only paints. Off-screen = paused clock;
  // prefers-reduced-motion = the final frame drawn once, no rAF. No canvas = plain text.
  import { kit } from '../src/host.js';
  import css from './textfx.css?inline';
  import { watchReduced, watchVisible } from '../motion/gate.js';
  import { player } from '../textfx/player.js';
  import '../textfx/effects.js';

  let { text = '', effect: fx = 'type', seed = '0', duration = 1600, loop: looping = false } = $props();
  const me = $host();
  let reduced = $state(false);
  let visible = $state(false);
  let live = $state(false);
  let run = $state(null);
  let canvas = $state();
  let label = $state();
  let clip = $state();
  const full = $derived(String(text || me.textContent || '').trim());

  $effect(() => {
    const a = watchReduced((r) => (reduced = r));
    const b = watchVisible(me, (v) => (visible = v));
    return () => {
      a();
      b();
    };
  });

  $effect(() => {
    if (!canvas || !label) return;
    const cs = getComputedStyle(label);
    const box = label.getBoundingClientRect?.() ?? {};
    const p = player(canvas, {
      text: full, effect: fx, seed, duration, loop: looping, still: reduced,
      font: `${cs.fontStyle || 'normal'} ${cs.fontWeight || '400'} ${cs.fontSize || '16px'} ${cs.fontFamily || 'sans-serif'}`,
      size: parseFloat(cs.fontSize) || 16,
      width: box.width, height: box.height,
      ink: cs.color, accent: getComputedStyle(me).getPropertyValue('--li-accent').trim(),
    });
    live = !!p;
    run = p;
    return () => p?.pause();
  });

  // Trim each side's overhang to the room before the viewport edge (textfx.css .fx).
  $effect(() => {
    if (!clip || !label || !full) return; // re-fit when the text changes
    const fit = () => {
      const vw = document.documentElement.clientWidth || innerWidth;
      const r = me.getBoundingClientRect?.();
      if (!r || !vw) return;
      const pad = (parseFloat(getComputedStyle(label).fontSize) || 16) * 0.75;
      const side = (n) => `${Math.max(0, Math.min(pad, n))}px`;
      clip.parentElement.style.setProperty('--fx-l', side(r.left));
      clip.parentElement.style.setProperty('--fx-r', side(vw - r.right));
    };
    fit();
    addEventListener('resize', fit);
    return () => removeEventListener('resize', fit);
  });

  $effect(() => {
    if (!run) return;
    if (visible) run.play();
    else run.pause();
  });
</script>

<span class="root" class:live part="root">
  <span class="text" part="text" bind:this={label}>{full}</span>
  <span class="fx" bind:this={clip}><canvas bind:this={canvas} aria-hidden="true" part="canvas"></canvas></span>
</span>

<svelte:options customElement={{ tag: 'li-motion', shadow: 'open', extend: kit(css) }} />

<script>
  // li-motion: presets reveal | typewriter | shimmer | gradient-drift | parallax | particle-field.
  // CSS keyframes first (transform/opacity only); canvas only for particle-field. Everything
  // pauses off-screen (IntersectionObserver). prefers-reduced-motion or level none renders the
  // final static state: no animation, no rAF loop. Level: `motion` attr, else the nearest
  // [data-li-motion] ancestor (the skin's skin.toml preset), else subtle.
  import { kit } from '../src/host.js';
  import css from './motion.css?inline';
  import { levelOf, watchReduced, watchVisible, loop } from './gate.js';
  import { typer } from './typer.js';
  import { field } from './particles.js';

  let { preset = 'reveal', text = '', motion = '', count = 48 } = $props();
  const me = $host();
  let reduced = $state(false);
  let visible = $state(false);
  let seen = $state(false);
  let typed = $state(0);
  let done = $state(false);
  let root = $state();
  let canvas = $state();
  let inner = $state();
  const level = $derived(levelOf(me, motion));
  const still = $derived(reduced || level === 'none');
  const full = $derived(text || me.textContent.trim());
  const scale = $derived(level === 'lively' ? 2 : 1);
  const tw = $derived(preset === 'typewriter');
  const layered = $derived(preset === 'shimmer' || preset === 'gradient-drift');
  const cls = $derived(
    [preset === 'gradient-drift' ? 'drift' : preset, 'lvl-' + level, still && 'static',
     !visible && 'paused', seen && 'in', preset === 'reveal' && !still && 'arm'].filter(Boolean).join(' '),
  );

  $effect(() => {
    const a = watchReduced((r) => (reduced = r));
    const b = watchVisible(me, (v) => { visible = v; if (v) seen = true; });
    return () => { a(); b(); };
  });

  // typewriter: aria-label carries the full text; visuals are aria-hidden while typing
  $effect(() => {
    if (!tw) return;
    typed = 0; done = false;
    const t = typer(full, (n) => (typed = n), { onDone: () => (done = true) });
    if (still) { t.finish(); return; }
    if (visible) t.start();
    return () => t.stop();
  });

  $effect(() => {
    if (preset !== 'parallax' || still || !visible || !inner) return;
    const l = loop(() => {
      const r = root.getBoundingClientRect();
      const mid = r.top + r.height / 2 - (globalThis.innerHeight || 800) / 2;
      const y = Math.max(-40, Math.min(40, mid * -0.08 * scale));
      inner.style.setProperty('--li-parallax-y', y.toFixed(1) + 'px');
    });
    l.start();
    return () => l.stop();
  });

  $effect(() => {
    if (preset !== 'particle-field' || still || !canvas) return;
    const f = field(canvas, {
      count, scale: scale / 2 + 0.5,
      color: () => getComputedStyle(me).getPropertyValue('--li-accent').trim(),
    });
    if (visible) f.start();
    return () => f.stop();
  });
</script>

<div class="root {cls}" bind:this={root}
  role={tw && !done ? 'group' : undefined} aria-label={tw && !done ? full : undefined}>
  {#if layered}<div class="layer" aria-hidden="true"></div>{/if}
  {#if preset === 'particle-field' && !still}<canvas class="layer" bind:this={canvas} aria-hidden="true"></canvas>{/if}
  {#if tw}
    <span class="tw"><span class="ghost" aria-hidden="true">{full}</span>
      <span class="typed" aria-hidden={done ? undefined : 'true'}>{full.slice(0, still || done ? full.length : typed)}</span></span>
  {:else}
    <div class="content"><div class="inner" bind:this={inner}><slot></slot></div></div>
  {/if}
</div>

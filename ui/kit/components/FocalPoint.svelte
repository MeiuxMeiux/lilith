<svelte:options
  customElement={{
    tag: 'li-focal-point',
    shadow: 'open',
    props: {
      src: { type: 'String' },
      x: { type: 'Number', reflect: true },
      y: { type: 'Number', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-focal-point: pick the point of an image that must stay in view when it is cropped.
  // Click the image, or focus the marker and use the arrow keys (Shift = 10x step,
  // Home = centre). x and y are fractions 0..1 from the top left; the preview's
  // object-position follows them, set through CSSOM (never a style string).
  // `focal` event: {x, y}.
  import { emit, kit } from '../src/host.js';
  import css from './focal-point.css?inline';

  let { src = '', x = 0.5, y = 0.5, label = 'Focal point', disabled = false } = $props();
  const me = $host();
  const clamp = (v) => Math.round(Math.min(1, Math.max(0, Number.isFinite(+v) ? +v : 0.5)) * 1000) / 1000;
  const fx = $derived(clamp(x));
  const fy = $derived(clamp(y));
  const pct = (v) => `${Math.round(v * 100)}%`;
  let frame;
  let img = $state();

  $effect(() => {
    frame.style.setProperty('--li-fx', pct(fx));
    frame.style.setProperty('--li-fy', pct(fy));
    img?.style.setProperty('object-position', `${pct(fx)} ${pct(fy)}`);
  });

  function set(nx, ny) {
    const a = clamp(nx);
    const b = clamp(ny);
    if (disabled || (a === fx && b === fy)) return;
    x = a;
    y = b;
    me.x = a;
    me.y = b;
    emit(me, 'focal', { x: a, y: b });
  }

  function onkeydown(e) {
    const s = e.shiftKey ? 0.1 : 0.01;
    const d = { ArrowLeft: [-s, 0], ArrowRight: [s, 0], ArrowUp: [0, -s], ArrowDown: [0, s] }[e.key];
    if (e.key === 'Home') set(0.5, 0.5);
    else if (d) set(fx + d[0], fy + d[1]);
    else return;
    e.preventDefault();
  }

  function onclick(e) {
    const r = frame.getBoundingClientRect();
    if (r.width > 0 && r.height > 0) set((e.clientX - r.left) / r.width, (e.clientY - r.top) / r.height);
    frame.querySelector('[data-focus]')?.focus();
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<div bind:this={frame} class="frame" part="frame" {onclick}>
  {#if src}<img bind:this={img} class="img" part="image" {src} alt="" />{/if}
  <span
    data-focus
    class="mark"
    part="marker"
    role="slider"
    tabindex={disabled ? -1 : 0}
    aria-label={label}
    aria-roledescription="2D picker"
    aria-valuemin="0"
    aria-valuemax="100"
    aria-valuenow={Math.round(fx * 100)}
    aria-valuetext={`${pct(fx)} across, ${pct(fy)} down`}
    aria-disabled={disabled ? 'true' : undefined}
    {onkeydown}
  ></span>
</div>

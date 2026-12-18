<svelte:options
  customElement={{
    tag: 'li-slider',
    shadow: 'open',
    props: {
      value: { type: 'Number', reflect: true },
      min: { type: 'Number' },
      max: { type: 'Number' },
      step: { type: 'Number' },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-slider: role=slider thumb (no native range input). Arrows step, PageUp/PageDown
  // move a tenth of the range, Home/End jump to the ends; pointer drag on the track.
  // Thumb and fill position come from --li-pct set through CSSOM, never a style string.
  import { emit, formValue, kit } from '../src/host.js';
  import css from './slider.css?inline';

  let { value = 0, min: rawMin = 0, max: rawMax = 100, step = 1, label = '', name = '', valuetext = '', disabled = false } = $props();
  const me = $host();
  let track;
  let thumb;
  let drag = false;
  // A static attribute in a Svelte template arrives as a STRING prop (min="0"), so every
  // number is coerced here; NaN (or an empty string) falls back to the default (UI-02-F7).
  const num = (v, d) => (v === '' || v === null || v === undefined || Number.isNaN(Number(v)) ? d : Number(v));
  const min = $derived(num(rawMin, 0));
  const max = $derived(num(rawMax, 100));
  const size = $derived(num(step, 1) > 0 ? num(step, 1) : 1);
  const snap = (v) => Math.min(max, Math.max(min, +(Math.round((v - min) / size) * size + min).toFixed(10)));
  const now = $derived(snap(num(value, min)));

  $effect(() => track.style.setProperty('--li-pct', `${max > min ? ((now - min) / (max - min)) * 100 : 0}%`));
  $effect(() => formValue(me, String(now)));

  function set(v) {
    const next = snap(v);
    if (disabled || next === now) return;
    value = next;
    me.value = next;
    emit(me, 'change', { value: next, name });
  }

  function onkeydown(e) {
    const big = Math.max(size, (max - min) / 10);
    const map = { ArrowRight: size, ArrowUp: size, ArrowLeft: -size, ArrowDown: -size, PageUp: big, PageDown: -big };
    const to = e.key === 'Home' ? min : e.key === 'End' ? max : map[e.key] === undefined ? null : now + map[e.key];
    if (to === null) return;
    e.preventDefault();
    set(to);
  }

  function at(e) {
    const r = track.getBoundingClientRect();
    if (r.width > 0) set(min + ((e.clientX - r.left) / r.width) * (max - min));
  }
  function down(e) {
    if (disabled) return;
    drag = true;
    thumb.focus();
    track.setPointerCapture?.(e.pointerId);
    at(e);
  }
  const move = (e) => drag && at(e);
  const up = () => (drag = false);
</script>

{#if label}<span id="l" class="label">{label}</span>{/if}
<!-- svelte-ignore a11y_no_static_element_interactions -->
<div bind:this={track} class="track" part="track" onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up}>
  <span class="fill"></span>
  <span
    bind:this={thumb}
    data-focus
    class="thumb"
    part="thumb"
    role="slider"
    tabindex={disabled ? -1 : 0}
    aria-valuemin={min}
    aria-valuemax={max}
    aria-valuenow={now}
    aria-valuetext={valuetext || undefined}
    aria-orientation="horizontal"
    aria-labelledby={label ? 'l' : undefined}
    aria-disabled={disabled ? 'true' : undefined}
    {onkeydown}
  ></span>
</div>

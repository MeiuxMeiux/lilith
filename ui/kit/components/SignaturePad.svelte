<svelte:options
  customElement={{
    tag: 'li-signature-pad',
    shadow: 'open',
    props: { disabled: { type: 'Boolean', reflect: true } },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-signature-pad (DD-05): a canvas pad (pointer + touch) with Undo / Clear, plus a typed
  // name fallback behind an li-switch so the whole thing completes by keyboard. The value is a
  // compact SVG path document (waiver-pad.js, shared with the public waiver island), never a
  // bitmap. `change` detail: { value: svg | '', typed: name | '', done }.
  import { onMount } from 'svelte';
  import { bind } from '../../site-islands/waiver-pad.js';
  import { emit, formValue, kit } from '../src/host.js';
  import css from './signature-pad.css?inline';

  let { label = 'Signature', name = '', disabled = false } = $props();
  const me = $host();
  let canvas = $state();
  let pad = null;
  let typing = $state(false);
  let typed = $state('');
  let value = $state('');

  const done = () => (typing ? typed.trim() !== '' : value !== '');
  function changed() {
    value = typing || !pad ? '' : pad.svg();
    formValue(me, done() ? value || typed.trim() : null);
    emit(me, 'change', { value, typed: typing ? typed.trim() : '', done: done(), name });
  }
  onMount(() => { pad = bind(canvas, changed); });
  /** Test + host hook: the live pad (strokes model, undo, clear, svg). */
  me.pad = () => pad;
</script>

<div class="pad" aria-disabled={disabled ? 'true' : undefined}>
  <span class="label" id="l">{label}</span>
  <div class="box" hidden={typing}>
    <canvas bind:this={canvas} width="600" height="200" role="img" aria-labelledby="l" aria-describedby="h"></canvas>
    <p id="h" class="hint">Draw with a finger, pen or mouse.</p>
    <div class="row">
      <li-button variant="ghost" data-act="undo" disabled={disabled} onclick={() => pad?.undo()}>Undo</li-button>
      <li-button variant="ghost" data-act="clear" disabled={disabled} onclick={() => pad?.clear()}>Clear</li-button>
    </div>
  </div>
  <li-switch label="Type my name instead" checked={typing} disabled={disabled} onchange={(e) => { e.stopPropagation(); typing = !!e.detail.checked; changed(); }}></li-switch>
  {#if typing}
    <li-input label="Typed signature (your full name)" autocomplete="name" value={typed} disabled={disabled} oninput={(e) => { typed = e.target.value ?? ''; changed(); }} onchange={(e) => { e.stopPropagation(); typed = e.detail?.value ?? e.target.value ?? ''; changed(); }}></li-input>
  {/if}
</div>

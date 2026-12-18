<svelte:options
  customElement={{
    tag: 'li-segmented',
    shadow: 'open',
    props: {
      value: { type: 'String', reflect: true },
      options: { type: 'Array' },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-segmented: one choice out of a few (2-5) shown side by side. role=radiogroup with
  // role=radio buttons, one tab stop; arrows (wrap), Home and End move and select. The
  // choice submits through a hidden real form field. `options`: strings or {value,label}.
  // Fires `change` {value, name}.
  import { emit, kit } from '../../src/host.js';
  import { mirror, options as norm, rove, stop } from './field.js';
  import css from './controls.css?inline';

  let { value = '', options = [], disabled = false, label = '', name = '' } = $props();
  const me = $host();
  const opts = $derived(norm(options));
  const tab = $derived(stop(opts, value));
  let group = $state();

  $effect(() => mirror(me, name, [value]));

  function select(v) {
    const o = opts.find((x) => x.value === v);
    if (disabled || !o || o.disabled || v === value) return;
    value = v;
    me.value = v;
    emit(me, 'change', { value: v, name });
  }

  const onkeydown = (e) => !disabled && rove(e, group, '[role=radio]', (b) => select(b.dataset.value));
</script>

<!-- svelte-ignore a11y_interactive_supports_focus (focus lives on the radios inside) -->
<div
  bind:this={group}
  class="seg"
  part="group"
  role="radiogroup"
  aria-label={label || undefined}
  aria-disabled={disabled ? 'true' : undefined}
  {onkeydown}
>
  {#each opts as o, i (o.value)}
    <button
      type="button"
      role="radio"
      class="seg-item"
      data-value={o.value}
      aria-checked={o.value === value ? 'true' : 'false'}
      tabindex={i === tab ? 0 : -1}
      data-focus={i === tab ? '' : undefined}
      disabled={disabled || o.disabled}
      onclick={() => select(o.value)}
    >{o.label}</button>
  {/each}
</div>

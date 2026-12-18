<svelte:options
  customElement={{
    tag: 'li-card-picker',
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
  // li-card-picker: one choice shown as cards (title, description, optional badge), for
  // choices that need a sentence each (plans, skins, channels). role=radiogroup with
  // role=radio cards, one tab stop, arrows/Home/End move and select; the choice submits
  // through a hidden real form field. Fires `change` {value, name}.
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

<!-- svelte-ignore a11y_interactive_supports_focus (focus lives on the cards inside) -->
<div
  bind:this={group}
  class="cards"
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
      class="card"
      part="card"
      data-value={o.value}
      aria-checked={o.value === value ? 'true' : 'false'}
      aria-describedby={o.description ? `d${i}` : undefined}
      tabindex={i === tab ? 0 : -1}
      data-focus={i === tab ? '' : undefined}
      disabled={disabled || o.disabled}
      onclick={() => select(o.value)}
    >
      <span class="card-head"><span class="card-title">{o.label}</span>{#if o.badge}<span class="badge">{o.badge}</span>{/if}</span>
      {#if o.description}<span class="card-desc" id={`d${i}`}>{o.description}</span>{/if}
    </button>
  {/each}
</div>

<svelte:options
  customElement={{
    tag: 'li-chip-picker',
    shadow: 'open',
    props: {
      value: { type: 'Array' },
      options: { type: 'Array' },
      max: { type: 'Number' },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-chip-picker: pick any number of options shown as chips (tags, roles, channels),
  // each with an optional badge (a count or short status). role=group of toggle buttons
  // (aria-pressed); one tab stop, arrows/Home/End move focus, Space/Enter toggle (native
  // buttons). `max` caps the selection (0 = no cap). One hidden real form field per chosen
  // value, all named `name`. Fires `change` {value: [...], name}.
  import { emit, kit } from '../../src/host.js';
  import { mirror, options as norm, rove } from './field.js';
  import css from './controls.css?inline';

  let { value = [], options = [], max = 0, disabled = false, label = '', name = '' } = $props();
  const me = $host();
  const opts = $derived(norm(options));
  const chosen = $derived(new Set((Array.isArray(value) ? value : []).map(String)));
  const full = $derived(max > 0 && chosen.size >= max);
  let focusAt = $state(0);
  let group = $state();

  $effect(() => mirror(me, name, opts.filter((o) => chosen.has(o.value)).map((o) => o.value)));

  function flip(o) {
    const on = chosen.has(o.value);
    if (disabled || o.disabled || (!on && full)) return;
    const next = on ? [...chosen].filter((v) => v !== o.value) : [...chosen, o.value];
    value = opts.map((x) => x.value).filter((v) => next.includes(v));
    me.value = value;
    emit(me, 'change', { value, name });
  }

  function onkeydown(e) {
    if (disabled) return;
    rove(e, group, 'button', (b) => (focusAt = opts.findIndex((o) => o.value === b.dataset.value)));
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (arrow keys are delegated to the chips inside) -->
<div bind:this={group} class="chips" part="group" role="group" aria-label={label || undefined} {onkeydown}>
  {#each opts as o, i (o.value)}
    {@const on = chosen.has(o.value)}
    <button
      type="button"
      class="chip"
      part="chip"
      data-value={o.value}
      aria-pressed={on ? 'true' : 'false'}
      tabindex={i === focusAt ? 0 : -1}
      data-focus={i === focusAt ? '' : undefined}
      disabled={disabled || o.disabled}
      aria-disabled={!on && full ? 'true' : undefined}
      onclick={() => flip(o)}
    >{o.label}{#if o.badge}<span class="badge">{o.badge}</span>{/if}</button>
  {/each}
  {#if max > 0}<span class="count" aria-live="polite">{chosen.size} of {max}</span>{/if}
</div>

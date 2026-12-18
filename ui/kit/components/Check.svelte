<svelte:options
  customElement={{
    tag: 'li-check',
    shadow: 'open',
    props: {
      checked: { type: 'Boolean', reflect: true },
      indeterminate: { type: 'Boolean', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
      required: { type: 'Boolean' },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-check: role=checkbox on a focusable span (no native checkbox). Space toggles
  // (per the ARIA pattern Enter does not); indeterminate shows aria-checked="mixed"
  // and is cleared by the first toggle. Submits `value` when checked.
  import { emit, formValue, kit } from '../src/host.js';
  import css from './check.css?inline';

  let {
    checked = false,
    indeterminate = false,
    disabled = false,
    required = false,
    label = '',
    name = '',
    value = 'on',
  } = $props();
  const me = $host();
  let state = $derived(indeterminate ? 'mixed' : checked ? 'true' : 'false');

  $effect(() => {
    formValue(me, checked ? value : null);
    me.internals?.setValidity?.(required && !checked ? { valueMissing: true } : {}, required && !checked ? 'Required' : '');
  });

  function toggle() {
    if (disabled) return;
    checked = !checked;
    indeterminate = false;
    me.checked = checked;
    me.indeterminate = false;
    emit(me, 'change', { checked, name });
  }
  function onkeydown(e) {
    if (e.key === ' ') {
      e.preventDefault();
      toggle();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<span class="row" onclick={toggle}>
  <span
    data-focus
    part="box"
    class="box"
    role="checkbox"
    tabindex={disabled ? -1 : 0}
    aria-checked={state}
    aria-disabled={disabled ? 'true' : undefined}
    aria-required={required ? 'true' : undefined}
    aria-labelledby={label ? 'l' : undefined}
    {onkeydown}
  ><span class="mark" aria-hidden="true"></span></span>
  {#if label}<span id="l" class="label">{label}</span>{/if}
</span>

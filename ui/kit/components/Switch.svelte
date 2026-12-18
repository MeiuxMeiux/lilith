<svelte:options
  customElement={{
    tag: 'li-switch',
    shadow: 'open',
    props: {
      checked: { type: 'Boolean', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-switch: role=switch on a focusable span (no native checkbox). Space and Enter
  // toggle; a click on the track or the label toggles. Submits `value` when on.
  import { emit, formValue, kit } from '../src/host.js';
  import css from './switch.css?inline';

  let { checked = false, disabled = false, label = '', name = '', value = 'on' } = $props();
  const me = $host();

  $effect(() => formValue(me, checked ? value : null));

  function toggle() {
    if (disabled) return;
    checked = !checked;
    me.checked = checked;
    emit(me, 'change', { checked, name });
  }
  function onkeydown(e) {
    if (e.key === ' ' || e.key === 'Enter') {
      e.preventDefault();
      toggle();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<span class="row" onclick={toggle}>
  <span
    data-focus
    part="track"
    class="track"
    role="switch"
    tabindex={disabled ? -1 : 0}
    aria-checked={checked ? 'true' : 'false'}
    aria-disabled={disabled ? 'true' : undefined}
    aria-labelledby={label ? 'l' : undefined}
    {onkeydown}
  ><span class="thumb"></span></span>
  {#if label}<span id="l" class="label">{label}</span>{/if}
</span>

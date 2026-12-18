<svelte:options
  customElement={{
    tag: 'li-radio',
    shadow: 'open',
    props: {
      checked: { type: 'Boolean', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
      focusable: { type: 'Boolean' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-radio: role=radio on a focusable span (no native radio). Lives inside an
  // li-radio-group, which owns the value, roving tabindex and arrow keys. Space or a
  // click asks the group to pick it (`li-pick`); a lone radio just checks itself.
  import { emit, kit } from '../src/host.js';
  import css from './radio.css?inline';

  let { value = '', label = '', checked = false, disabled = false, focusable = false } = $props();
  const me = $host();

  function pick() {
    if (disabled) return;
    if (me.closest('li-radio-group')) emit(me, 'li-pick', { value });
    else if (!checked) {
      checked = true;
      me.checked = true;
      emit(me, 'change', { value });
    }
  }
  function onkeydown(e) {
    if (e.key === ' ') {
      e.preventDefault();
      pick();
    }
  }
</script>

<!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
<span class="row" onclick={pick}>
  <span
    data-focus
    part="dot"
    class="dot"
    role="radio"
    tabindex={focusable && !disabled ? 0 : -1}
    aria-checked={checked ? 'true' : 'false'}
    aria-disabled={disabled ? 'true' : undefined}
    aria-labelledby={label ? 'l' : undefined}
    {onkeydown}
  ></span>
  {#if label}<span id="l" class="label">{label}</span>{/if}
</span>

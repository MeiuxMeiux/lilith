<svelte:options
  customElement={{
    tag: 'li-toggle',
    shadow: 'open',
    props: {
      pressed: { type: 'Boolean', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-toggle: an on/off toggle button (native <button aria-pressed>, so Space and Enter
  // work everywhere). Use it for a single option ("Bold", "Show archived"); li-switch is
  // for settings that apply at once. When on, a hidden real form field named `name`
  // carries `value` (default "on"). Fires `change` {pressed, name, value}.
  import { emit, kit } from '../../src/host.js';
  import { mirror } from './field.js';
  import css from './controls.css?inline';

  let { pressed = false, disabled = false, label = '', name = '', value = 'on' } = $props();
  const me = $host();

  $effect(() => mirror(me, name, pressed ? [value] : []));

  function toggle() {
    if (disabled) return;
    pressed = !pressed;
    me.pressed = pressed;
    emit(me, 'change', { pressed, name, value });
  }
</script>

<button
  type="button"
  class="toggle"
  part="button"
  data-focus
  aria-pressed={pressed ? 'true' : 'false'}
  {disabled}
  onclick={toggle}
><span class="dot" aria-hidden="true"></span>{#if label}{label}{:else}<svelte:element this={'slot'} />{/if}</button>

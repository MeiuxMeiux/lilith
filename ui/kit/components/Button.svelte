<svelte:options
  customElement={{
    tag: 'li-button',
    shadow: 'open',
    props: { disabled: { type: 'Boolean', reflect: true } },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-button: native <button> inside, so Enter/Space activation and role come free.
  // type=submit|reset acts on the parent form through ElementInternals.
  import { formOf, kit } from '../src/host.js';
  import css from './button.css?inline';

  let { variant = 'primary', type = 'button', disabled = false, pressed = null } = $props();
  const me = $host();

  function click(e) {
    if (disabled) {
      e.preventDefault();
      e.stopImmediatePropagation();
      return;
    }
    const form = formOf(me);
    if (!form) return;
    if (type === 'submit') form.requestSubmit();
    else if (type === 'reset') form.reset();
  }
</script>

<!-- svelte-ignore a11y_consider_explicit_label (label arrives through the slot) -->
<button
  data-focus
  part="button"
  class={variant}
  type="button"
  {disabled}
  aria-pressed={pressed === null ? undefined : String(pressed)}
  onclick={click}
><svelte:element this={'slot'} /></button>

<svelte:options
  customElement={{
    tag: 'li-date',
    shadow: 'open',
    props: {
      value: { type: 'String', reflect: true },
      firstday: { type: 'Number' },
      disabled: { type: 'Boolean', reflect: true },
      required: { type: 'Boolean' },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-date: date picker (APG date picker dialog), no native date input. The button shows the
  // day in words; Enter/Space/ArrowDown or a click opens a non-modal dialog holding li-calendar
  // (its keys apply there). Picking closes and returns focus; Esc or a click outside closes.
  import { tick } from 'svelte';
  import { emit, formValue, kit } from '../src/host.js';
  import { longLabel, parse } from '../src/dates.js';
  import './Calendar.svelte';
  import css from './date.css?inline';

  let {
    value = '', name = '', label = '', placeholder = 'Choose a date', min = '', max = '',
    unavailable = '', busy = '', locale = '', firstday = 0, disabled = false, required = false,
  } = $props();
  const me = $host();
  let open = $state(false);
  let btn;
  let cal;
  const sel = $derived(parse(value) ? value : '');
  const text = $derived(sel ? longLabel(sel, locale) : placeholder);

  $effect(() => {
    formValue(me, sel || null);
    const miss = required && !sel;
    me.internals?.setValidity?.(miss ? { valueMissing: true } : {}, miss ? 'Required' : '');
  });

  async function show() {
    if (disabled) return;
    open = true;
    await tick();
    cal?.focus();
  }
  function hide(refocus = true) {
    if (!open) return;
    open = false;
    if (refocus) btn?.focus();
  }

  function picked(e) {
    e.stopPropagation();
    const v = e.detail?.value;
    if (v && v !== value) {
      value = v;
      me.value = v;
      emit(me, 'change', { value: v, name });
    }
    hide();
  }

  function onkeydown(e) {
    if (open && e.key === 'Escape') return void (e.preventDefault(), hide());
    if (!open && e.target === btn && e.key === 'ArrowDown') return void (e.preventDefault(), show());
  }

  $effect(() => {
    if (!open) return;
    const away = (e) => !e.composedPath().includes(me) && hide(false);
    document.addEventListener('pointerdown', away);
    return () => document.removeEventListener('pointerdown', away);
  });
</script>

<!-- svelte-ignore a11y_no_static_element_interactions -->
<div class="wrap" {onkeydown}>
  {#if label}<span id="l" class="label">{label}</span>{/if}
  <button
    bind:this={btn}
    data-focus
    type="button"
    class="control"
    class:empty={!sel}
    part="control"
    disabled={disabled || undefined}
    aria-haspopup="dialog"
    aria-expanded={open ? 'true' : 'false'}
    aria-controls="dlg"
    aria-labelledby={label ? 'l v' : 'v'}
    aria-required={required ? 'true' : undefined}
    onclick={() => (open ? hide() : show())}
  ><span id="v">{text}</span></button>
  <div id="dlg" class="pop" part="popup" role="dialog" aria-modal="false" aria-label={label || placeholder} hidden={!open}>
    <li-calendar
      bind:this={cal}
      value={sel}
      {min}
      {max}
      {unavailable}
      {busy}
      {locale}
      {firstday}
      onchange={picked}
    ></li-calendar>
  </div>
</div>

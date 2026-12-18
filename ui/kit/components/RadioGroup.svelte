<svelte:options
  customElement={{
    tag: 'li-radio-group',
    shadow: 'open',
    props: {
      value: { type: 'String', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
      required: { type: 'Boolean' },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-radio-group: role=radiogroup around slotted li-radio children. One tab stop
  // (the checked radio, else the first enabled one); arrow keys move focus and
  // selection with wrap-around (ARIA radio group pattern). Submits `value` with a form.
  import { emit, formValue, kit } from '../src/host.js';
  import css from './radio-group.css?inline';

  let { value = '', name = '', label = '', disabled = false, required = false } = $props();
  const me = $host();
  const steps = { ArrowDown: 1, ArrowRight: 1, ArrowUp: -1, ArrowLeft: -1 };

  const radios = () => [...me.querySelectorAll('li-radio')];
  const enabled = () => radios().filter((r) => !r.disabled);
  const radioOf = (e) => e.composedPath().find((n) => n.localName === 'li-radio');

  function sync() {
    const all = radios();
    if (!value) value = all.find((r) => r.hasAttribute('checked'))?.value ?? '';
    const on = all.find((r) => r.value === value && !r.disabled);
    const stop = on ?? enabled()[0];
    for (const r of all) {
      r.checked = r === on;
      r.focusable = !disabled && r === stop;
    }
    formValue(me, value || null);
    const missing = required && !value;
    me.internals?.setValidity?.(missing ? { valueMissing: true } : {}, missing ? 'Required' : '');
  }

  function select(r) {
    if (disabled || r.disabled || r.value === value) return;
    value = r.value;
    me.value = value;
    sync();
    emit(me, 'change', { value, name });
  }

  function onkeydown(e) {
    const step = steps[e.key];
    const r = radioOf(e);
    if (!step || !r || disabled) return;
    const list = enabled();
    if (!list.length) return;
    e.preventDefault();
    const next = list[(list.indexOf(r) + step + list.length) % list.length];
    select(next);
    next.focus();
  }

  function onpick(e) {
    const r = radioOf(e);
    if (r) select(r);
  }

  $effect(() => {
    me.addEventListener('keydown', onkeydown);
    me.addEventListener('li-pick', onpick);
    return () => {
      me.removeEventListener('keydown', onkeydown);
      me.removeEventListener('li-pick', onpick);
    };
  });

  $effect(() => {
    void [value, disabled, required];
    sync();
  });
</script>

<div
  role="radiogroup"
  part="group"
  aria-labelledby={label ? 'l' : undefined}
  aria-disabled={disabled ? 'true' : undefined}
  aria-required={required ? 'true' : undefined}
>
  {#if label}<span id="l" class="label">{label}</span>{/if}
  <svelte:element this={'slot'} onslotchange={sync} />
</div>

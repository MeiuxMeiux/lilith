<svelte:options
  customElement={{
    tag: 'li-input',
    shadow: 'open',
    props: {
      required: { type: 'Boolean' },
      disabled: { type: 'Boolean', reflect: true },
      value: { type: 'String', reflect: false },
    },
    extend: kit(css, { form: true }),
  }}
/>

<script>
  // li-input: labelled native text input (text inputs are allowed; select/checkbox/radio
  // are not). Hint and error are wired through aria-describedby; error sets aria-invalid.
  // The value submits with the parent form; required/type validity mirrors the inner input.
  import { emit, formValue, kit } from '../src/host.js';
  import css from './input.css?inline';

  let {
    label = '',
    value = $bindable(''),
    type = 'text',
    name = '',
    placeholder = '',
    hint = '',
    error = '',
    autocomplete = 'off',
    required = false,
    disabled = false,
  } = $props();
  const me = $host();
  const allowed = ['text', 'email', 'password', 'search', 'url', 'tel', 'number'];
  let kind = $derived(allowed.includes(type) ? type : 'text');
  let field;
  let described = $derived([hint && 'hint', error && 'error'].filter(Boolean).join(' '));

  $effect(() => {
    formValue(me, value ?? '');
    if (!field) return;
    const v = field.validity;
    if (error) me.internals?.setValidity?.({ customError: true }, error, field);
    else if (v && !v.valid) me.internals?.setValidity?.(v, field.validationMessage, field);
    else me.internals?.setValidity?.({});
  });

  function oninput(e) {
    value = e.currentTarget.value;
    me.value = value;
  }
  function onchange() {
    emit(me, 'change', { value });
  }
</script>

<div class="field">
  {#if label}<label for="f">{label}{#if required}<span aria-hidden="true"> *</span>{/if}</label>{/if}
  <input
    bind:this={field}
    data-focus
    part="input"
    id="f"
    type={kind}
    {name}
    {placeholder}
    {required}
    {disabled}
    {autocomplete}
    aria-label={label ? undefined : name || undefined}
    aria-invalid={error ? 'true' : undefined}
    aria-describedby={described || undefined}
    {value}
    {oninput}
    {onchange}
  />
  {#if hint}<p id="hint" class="hint">{hint}</p>{/if}
  {#if error}<p id="error" class="error" role="alert">{error}</p>{/if}
</div>

<svelte:options customElement={{ tag: 'li-plugin-setting', shadow: 'open', extend: kit(css) }} />

<script>
  // li-plugin-setting: one schema field (src/schema.js) as li-* controls. string/number/
  // integer -> li-input, boolean -> li-switch, enum -> li-select, array of enum -> a
  // labelled group of li-check, order (x-lilith-order) -> a sortable list, object -> a fieldset of nested li-plugin-setting. A secret
  // is a link to the Keys panel and never holds a value. Each edit is validated here and
  // emitted as `setting` {path, value, error} (nested ones bubble through); the panel
  // owns values and errors.
  import { emit, kit } from '../../../kit/src/host.js';
  import { coerce, validate } from '../src/validate.js';
  import css from './settings.css?inline';
  import Order from './Order.svelte';

  let { field = null, value = undefined, errors = {}, siblings = undefined } = $props();
  const me = $host();
  let raw = $state(null);
  const f = $derived(field ?? { kind: 'unsupported', path: '', label: '', help: '' });
  const error = $derived(errors?.[f.path] ?? '');
  const inputType = $derived(
    f.kind === 'number' || f.kind === 'integer' ? 'number' : f.format === 'email' ? 'email' : f.format === 'uri' ? 'url' : 'text',
  );
  const shown = $derived(raw ?? (value === undefined || value === null || Number.isNaN(value) ? '' : String(value)));
  const picked = $derived(Array.isArray(value) ? value : []);

  function send(v) {
    emit(me, 'setting', { path: f.path, value: v, error: validate(f, v) });
  }
  function typed(e) {
    const v = coerce(f, e.detail.value);
    raw = Number.isNaN(v) ? e.detail.value : null;
    send(v);
  }
  function chose(e) {
    const hit = f.options.find((o) => String(o) === e.detail.value);
    if (hit !== undefined) send(hit);
  }
  function toggled(opt, on) {
    send(on ? [...picked.filter((x) => x !== opt), opt].sort((a, b) => f.options.indexOf(a) - f.options.indexOf(b)) : picked.filter((x) => x !== opt));
  }
  // An import or reset replaces the value: drop any half-typed number text.
  $effect(() => {
    if (!Number.isNaN(value)) raw = null;
  });
</script>

<div class="field" data-path={f.path} data-kind={f.kind}>
  {#if f.kind === 'string' || f.kind === 'number' || f.kind === 'integer'}
    <li-input label={f.label} type={inputType} value={shown} hint={f.help} {error} required={f.required} onchange={typed}></li-input>
  {:else if f.kind === 'boolean'}
    <li-switch label={f.label} checked={value === true} onchange={(e) => send(e.detail.checked)}></li-switch>
  {:else if f.kind === 'enum'}
    <li-select label={f.label} value={value === undefined ? '' : String(value)} required={f.required} onchange={chose}>
      {#each f.options as o (String(o))}<li-option value={String(o)}>{String(o)}</li-option>{/each}
    </li-select>
  {:else if f.kind === 'multi'}
    <div class="group" role="group" aria-labelledby="g" aria-describedby={error ? 'e' : undefined}>
      <p id="g" class="legend">{f.label}{#if f.required}<span aria-hidden="true"> *</span>{/if}</p>
      {#each f.options as o (String(o))}
        <li-check label={f.labels?.[String(o)] ?? String(o)} value={String(o)} checked={picked.includes(o)} onchange={(e) => toggled(o, e.detail.checked)}></li-check>
      {/each}
    </div>
  {:else if f.kind === 'order'}
    <Order {f} {value} {siblings} onmove={send} />
  {:else if f.kind === 'object'}
    <fieldset class="group">
      <legend class="legend">{f.label}</legend>
      {#each f.children as c (c.path)}
        <li-plugin-setting field={c} value={value?.[c.key]} siblings={value} {errors}></li-plugin-setting>
      {/each}
    </fieldset>
  {:else if f.kind === 'secret'}
    <p class="legend">{f.label}</p>
    <a class="keys" href="#/p/keys" data-secret={f.secret}>Set {f.label} in Keys</a>
    <p class="note">Kept in the vault. It is never shown here and never exported.</p>
  {:else}
    <p class="legend">{f.label}</p>
    <p class="note" role="note">This setting cannot be edited in the admin yet.</p>
  {/if}
  {#if f.help && f.kind !== 'string' && f.kind !== 'number' && f.kind !== 'integer'}<p class="note">{f.help}</p>{/if}
  {#if error && f.kind !== 'string' && f.kind !== 'number' && f.kind !== 'integer'}<p id="e" class="err" role="alert">{error}</p>{/if}
</div>

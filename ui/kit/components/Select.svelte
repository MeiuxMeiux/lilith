<svelte:options
  customElement={{
    tag: 'li-select',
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
  // li-select: select-only combobox (ARIA APG) over light-DOM <li-option value> children;
  // the listbox renders in shadow (no native select). Closed: arrows/Enter/Space/Home/End
  // open, typing selects by prefix. Open: arrows/Home/End move the active option,
  // typing jumps, Enter/Space/Tab pick, Esc closes. Submits `value` with a form.
  import { emit, formValue, kit } from '../src/host.js';
  import css from './select.css?inline';

  let { value = '', name = '', label = '', placeholder = '', disabled = false, required = false } = $props();
  const me = $host();
  let options = $state([]);
  let open = $state(false);
  let active = $state(-1);
  let typed = '', typedAt = 0;
  const index = $derived(options.findIndex((o) => o.value === value));

  function read() {
    options = [...me.querySelectorAll('li-option')].map((o) => ({
      value: o.getAttribute('value') ?? o.textContent.trim(),
      text: o.textContent.trim(),
      disabled: o.hasAttribute('disabled'),
    }));
  }

  $effect(() => {
    read();
    const mo = new MutationObserver(read);
    mo.observe(me, { childList: true, subtree: true, characterData: true, attributeFilter: ['value', 'disabled'] });
    return () => mo.disconnect();
  });

  $effect(() => {
    formValue(me, value || null);
    const miss = required && !value;
    me.internals?.setValidity?.(miss ? { valueMissing: true } : {}, miss ? 'Required' : '');
  });

  // Next enabled option from `from` going `dir`; stays put at the ends.
  function step(from, dir) {
    for (let i = from + dir; i >= 0 && i < options.length; i += dir) if (!options[i].disabled) return i;
    return from;
  }
  const first = () => step(-1, 1);
  const last = () => step(options.length, -1);

  function show(i) {
    if (disabled) return;
    open = true;
    active = i >= 0 ? i : index >= 0 ? index : first();
  }

  function pick(i) {
    open = false;
    const o = options[i];
    if (!o || o.disabled || o.value === value) return;
    value = o.value;
    me.value = value;
    emit(me, 'change', { value, name });
  }

  function seek(ch) {
    const now = Date.now();
    typed = now - typedAt > 600 ? ch : typed + ch;
    typedAt = now;
    const q = typed.toLowerCase();
    const n = options.length;
    const from = (open ? active : index) + (typed.length === 1 ? 1 : 0);
    for (let k = 0; k < n; k++) {
      const i = (((from + k) % n) + n) % n;
      if (!options[i].disabled && options[i].text.toLowerCase().startsWith(q)) return i;
    }
    return -1;
  }

  function onkeydown(e) {
    if (disabled) return;
    const k = e.key;
    if (!open && ['ArrowDown', 'ArrowUp', 'Enter', ' ', 'Home', 'End'].includes(k)) {
      e.preventDefault();
      show(k === 'Home' ? first() : k === 'End' ? last() : -1);
      return;
    }
    if (open) {
      const moves = { ArrowDown: () => step(active, 1), ArrowUp: () => step(active, -1), Home: first, End: last };
      if (moves[k]) return void (e.preventDefault(), (active = moves[k]()));
      if (k === 'Enter' || (k === ' ' && !typed.trim())) {
        e.preventDefault();
        pick(active);
        return;
      }
      if (k === 'Tab') return pick(active);
      if (k === 'Escape') return void (e.preventDefault(), (open = false));
    }
    if (k.length === 1 && !e.ctrlKey && !e.metaKey && !e.altKey) {
      const i = seek(k);
      if (i >= 0) open ? (active = i) : pick(i);
    }
  }
</script>

{#if label}<span id="l" class="label">{label}</span>{/if}
<div
  data-focus
  part="control"
  class="control"
  role="combobox"
  tabindex={disabled ? -1 : 0}
  aria-haspopup="listbox"
  aria-expanded={open ? 'true' : 'false'}
  aria-controls="lb"
  aria-labelledby={label ? 'l' : undefined}
  aria-activedescendant={open && active >= 0 ? `o${active}` : undefined}
  aria-disabled={disabled ? 'true' : undefined}
  aria-required={required ? 'true' : undefined}
  {onkeydown}
  onclick={() => (open ? (open = false) : show(-1))}
  onblur={() => (open = false)}
>
  <span class="value" class:empty={index < 0}>{index >= 0 ? options[index].text : placeholder}</span>
</div>
<ul id="lb" role="listbox" part="listbox" class="list" aria-labelledby={label ? 'l' : undefined} hidden={!open}>
  {#each options as o, i}
    <!-- svelte-ignore a11y_click_events_have_key_events -->
    <li
      id={`o${i}`}
      role="option"
      class:active={i === active}
      aria-selected={i === index ? 'true' : 'false'}
      aria-disabled={o.disabled ? 'true' : undefined}
      onpointerdown={(e) => e.preventDefault()}
      onclick={() => pick(i)}
    >{o.text}</li>
  {/each}
</ul>

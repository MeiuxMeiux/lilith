<svelte:options
  customElement={{
    tag: 'li-modal-drill',
    shadow: 'open',
    props: {
      value: { type: 'String', reflect: true },
      options: { type: 'Array' },
      open: { type: 'Boolean', reflect: true },
      disabled: { type: 'Boolean', reflect: true },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-modal-drill: pick one leaf from a long or nested list (the replacement for a big
  // native list box). A button shows the current choice; it opens a modal dialog listing one
  // level at a time. A branch drills in, a leaf picks and closes. Up/Down/Home/End move,
  // Right drills, Left or Back goes up, Escape goes up then closes; Tab stays inside.
  // Focus returns to the button on close. Hidden real form field; `change` {value, name}.
  import { tick } from 'svelte';
  import { emit, kit } from '../../src/host.js';
  import { mirror, options as norm, pathTo, rove } from './field.js';
  import css from './controls.css?inline';

  let { value = '', options = [], open = false, disabled = false, label = '', placeholder = 'Choose', name = '' } = $props();
  const me = $host();
  const tree = $derived(norm(options));
  const path = $derived(pathTo(tree, value));
  let trail = $state([]);
  const level = $derived(trail.length ? trail.at(-1).children : tree);
  let dialog = $state();
  let opener = $state();

  $effect(() => mirror(me, name, [path.length ? value : '']));

  async function focusFirst() {
    await tick();
    const items = [...(dialog?.querySelectorAll('.drill-item') ?? [])];
    (items.find((b) => b.getAttribute('aria-current') === 'true') ?? items[0] ?? dialog?.querySelector('button'))?.focus();
  }

  function show() {
    if (disabled) return;
    trail = path.slice(0, -1);
    (open = true), (me.open = true);
    focusFirst();
  }
  function close() {
    (open = false), (me.open = false);
    opener?.focus();
  }
  function back() {
    trail = trail.slice(0, -1);
    focusFirst();
  }
  function pick(n) {
    if (n.disabled) return;
    if (n.children.length) return ((trail = [...trail, n]), focusFirst());
    value = n.value;
    me.value = n.value;
    emit(me, 'change', { value: n.value, name });
    close();
  }

  function onkeydown(e) {
    if (e.key === 'Escape') return (e.preventDefault(), e.stopPropagation(), trail.length ? back() : close());
    const item = e.target.closest?.('.drill-item');
    if (e.key === 'ArrowLeft' && trail.length) return (e.preventDefault(), back());
    if (e.key === 'ArrowRight' && item?.dataset.branch === 'true') return (e.preventDefault(), item.click());
    if (/^Arrow(Up|Down)$|^Home$|^End$/.test(e.key) && item) return rove(e, dialog, '.drill-item');
    if (e.key !== 'Tab') return;
    const all = [...dialog.querySelectorAll('button:not([disabled])')];
    const i = all.indexOf(e.target);
    const to = e.shiftKey ? (i <= 0 ? all.length - 1 : -1) : i === all.length - 1 ? 0 : -1;
    if (to >= 0) (e.preventDefault(), all[to].focus());
  }
</script>

<button bind:this={opener} type="button" class="drill-open" part="button" data-focus aria-haspopup="dialog"
  aria-expanded={open ? 'true' : 'false'} {disabled} onclick={show}
>{#if label}<span class="drill-label">{label}</span>{/if}<span class="drill-value">{path.length ? path.map((n) => n.label).join(' / ') : placeholder}</span></button>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" part="backdrop" onclick={close}></div>
  <div bind:this={dialog} class="drill" part="dialog" role="dialog" aria-modal="true" aria-label={label || placeholder} tabindex="-1" {onkeydown}>
    <div class="drill-head">
      {#if trail.length}<button type="button" class="drill-back" onclick={back}>Back</button>{/if}
      <span class="crumbs" aria-live="polite">{[label || placeholder, ...trail.map((n) => n.label)].join(' / ')}</span>
      <button type="button" class="drill-close" aria-label="Close" onclick={close}>&times;</button>
    </div>
    <ul class="drill-list">
      {#each level as n (n.value)}
        <li>
          <button type="button" class="drill-item" data-branch={n.children.length ? 'true' : 'false'}
            aria-current={n.value === value && !n.children.length ? 'true' : undefined}
            aria-haspopup={n.children.length ? 'true' : undefined} disabled={n.disabled} onclick={() => pick(n)}
          ><span>{n.label}</span>{#if n.badge}<span class="badge">{n.badge}</span>{/if}{#if n.children.length}<span class="chev" aria-hidden="true">&rsaquo;</span>{/if}</button>
        </li>
      {/each}
    </ul>
  </div>
{/if}

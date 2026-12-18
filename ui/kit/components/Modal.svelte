<svelte:options
  customElement={{
    tag: 'li-modal',
    shadow: 'open',
    props: {
      open: { type: 'Boolean', reflect: true },
      closeLabel: { type: 'String', attribute: 'close-label' },
    },
    extend: kit(css),
  }}
/>

<script>
  // li-modal: role=dialog aria-modal. Opening marks every other body child inert, focuses
  // the first focusable child (else the close button) and traps Tab/Shift+Tab inside.
  // Esc, the close button or a backdrop click close it (`close` event); focus returns to
  // the element that had it, and only the inert flags this modal set are removed.
  import { emit, kit } from '../src/host.js';
  import css from './modal.css?inline';

  let { open = false, label = '', closeLabel = 'Close' } = $props();
  const me = $host();
  const SEL = [
    'a[href]', '[tabindex]:not([tabindex="-1"])',
    ...['button', 'input', 'textarea', 'li-button', 'li-input', 'li-switch', 'li-check', 'li-select', 'li-slider']
      .map((t) => `${t}:not([disabled])`),
  ].join(',');
  let closer = $state();

  // DOM order: the close button (in the header) comes before the slotted content.
  const focusables = () => [closer, ...[...me.querySelectorAll(SEL)].filter((el) => !el.closest('[hidden]'))];

  function close() {
    if (!open) return;
    open = false;
    me.open = false;
    emit(me, 'close');
  }

  function onkeydown(e) {
    if (!open) return;
    if (e.key === 'Escape') {
      e.preventDefault();
      e.stopPropagation();
      return close();
    }
    if (e.key !== 'Tab') return;
    const f = focusables();
    const cur = me.shadowRoot.activeElement === closer ? closer : document.activeElement;
    const i = f.indexOf(cur);
    if (e.shiftKey && i <= 0) {
      e.preventDefault();
      f.at(-1).focus();
    } else if (!e.shiftKey && (i < 0 || i === f.length - 1)) {
      e.preventDefault();
      f[0].focus();
    }
  }

  $effect(() => {
    me.addEventListener('keydown', onkeydown);
    return () => me.removeEventListener('keydown', onkeydown);
  });

  // Composed contains: `contains` stops at shadow roots, so walk out through each host
  // (a modal inside a custom element's shadow must not inert its own host).
  function holds(c, el) {
    for (let n = el; n; n = n.getRootNode()?.host) if (c.contains(n)) return true;
    return false;
  }
  $effect(() => {
    if (!open || !closer) return;
    const back = document.activeElement;
    const muted = [...document.body.children].filter((c) => !holds(c, me) && !c.hasAttribute('inert'));
    for (const c of muted) c.setAttribute('inert', '');
    const f = focusables();
    (f[1] ?? f[0]).focus();
    return () => {
      for (const c of muted) c.removeAttribute('inert');
      if (back?.isConnected && back !== document.body) back.focus();
    };
  });
</script>

{#if open}
  <!-- svelte-ignore a11y_click_events_have_key_events, a11y_no_static_element_interactions -->
  <div class="backdrop" part="backdrop" onclick={close}></div>
  <div class="dialog" part="dialog" role="dialog" aria-modal="true" aria-labelledby={label ? 't' : undefined}>
    <div class="head">
      {#if label}<h2 id="t" class="title">{label}</h2>{/if}
      <button bind:this={closer} class="close" part="close" type="button" aria-label={closeLabel} onclick={close}>&times;</button>
    </div>
    <svelte:element this={'slot'} />
  </div>
{/if}

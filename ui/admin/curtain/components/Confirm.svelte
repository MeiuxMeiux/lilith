<script>
  // Inline confirm for the curtain panel: the question, the verb, Cancel. Esc cancels; the
  // verb takes focus when it opens.
  let { text = '', verb = '', go, danger = false, busy = false, oncancel } = $props();
  let box = $state();
  $effect(() => box?.querySelector('li-button[data-act="confirm"]')?.focus());
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (Esc cancels the inline confirm) -->
<div class="confirm stack" role="group" aria-label={`${verb} confirmation`} bind:this={box} onkeydown={(e) => e.key === 'Escape' && oncancel?.()}>
  <p>{text}</p>
  <div class="row">
    <li-button data-act="confirm" variant={danger ? 'danger' : 'primary'} disabled={busy} onclick={go}>{verb}</li-button>
    <li-button data-act="cancel" variant="secondary" onclick={() => oncancel?.()}>Cancel</li-button>
  </div>
</div>

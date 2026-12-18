<script>
  // Inline confirm for one action: an optional text field (reason, tracking, quantity),
  // Confirm + Cancel, Esc cancels. `onsubmit(text)` resolves to an inline error ('' = ok);
  // a required field left blank errors here and sends nothing.
  import { tick } from 'svelte';

  let { verb = '', say = '', field = '', hint = '', danger = false, busy = false, onsubmit, oncancel } = $props();
  let text = $state('');
  let error = $state('');
  let box = $state();

  $effect(() => {
    if (!box) return;
    tick().then(() => box?.querySelector(field ? 'li-input' : 'li-button[data-act="confirm"]')?.focus?.());
  });

  async function confirm() {
    const t = text.trim();
    if (field && !t) return void (error = `${field} is required.`);
    error = (await onsubmit?.(t)) || '';
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (Esc cancels the inline confirm) -->
<div class="confirm stack" role="group" aria-label={`${verb} confirmation`} data-confirm={verb.toLowerCase()} bind:this={box}
  onkeydown={(e) => e.key === 'Escape' && oncancel?.()}>
  <p>{say}</p>
  {#if field}
    <li-input label={field} data-field="text" value={text} {error} {hint} required
      oninput={(e) => ((text = e.currentTarget.value ?? ''), (error = ''))}></li-input>
  {:else if error}
    <p class="err">{error}</p>
  {/if}
  <div class="row">
    <li-button data-act="confirm" variant={danger ? 'danger' : 'primary'} disabled={busy} onclick={confirm}>{verb}</li-button>
    <li-button data-act="cancel" variant="secondary" onclick={() => oncancel?.()}>Cancel</li-button>
  </div>
</div>

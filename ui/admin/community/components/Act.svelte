<script>
  // Inline confirm step for one moderation action: a required reason (li-input), an
  // optional expiry in days for timed sanctions, Confirm + Cancel. A blank reason or bad
  // expiry errors inline and sends nothing; `onsubmit` resolves to an inline error ('' = ok).
  import { tick } from 'svelte';

  let { verb = '', what = '', danger = false, timed = false, busy = false, onsubmit, oncancel } = $props();
  let reason = $state('');
  let days = $state('');
  let error = $state('');
  let box = $state();

  $effect(() => {
    if (!box) return;
    tick().then(() => box?.querySelector('li-input[data-field="reason"]')?.focus?.());
  });

  async function confirm() {
    const r = reason.trim();
    const d = days.trim() === '' ? 0 : Number(days);
    if (!r) return void (error = 'Give a reason: it goes in the audit log.');
    if (!Number.isFinite(d) || d < 0 || d > 3650) return void (error = 'Expiry is a number of days (0 to 3650), or blank for no end.');
    error = (await onsubmit?.(r, d)) || '';
  }
</script>

<!-- svelte-ignore a11y_no_noninteractive_element_interactions (Esc cancels the inline confirm) -->
<div class="confirm stack" role="group" aria-label={`${verb} confirmation`} data-confirm={verb.toLowerCase()} bind:this={box}
  onkeydown={(e) => e.key === 'Escape' && oncancel?.()}>
  <p>{verb} {what}?</p>
  <li-input label="Reason" data-field="reason" value={reason} error={error} required
    hint="Recorded in the audit log with your name."
    oninput={(e) => ((reason = e.currentTarget.value ?? ''), (error = ''))}></li-input>
  {#if timed}
    <li-input label="Expires after (days)" data-field="days" type="number" value={days}
      hint="Blank means until lifted."
      oninput={(e) => ((days = e.currentTarget.value ?? ''), (error = ''))}></li-input>
  {/if}
  <div class="row">
    <li-button data-act="confirm" variant={danger ? 'danger' : 'primary'} disabled={busy} onclick={confirm}>{verb}</li-button>
    <li-button data-act="cancel" variant="secondary" onclick={() => oncancel?.()}>Cancel</li-button>
  </div>
</div>

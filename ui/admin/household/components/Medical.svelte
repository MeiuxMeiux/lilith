<script>
  // Sealed notes behind a reason: a li-modal asks why (logged with the reader's name and the
  // time), Read posts it, the notes show only inside the dialog and are dropped on close.
  import { medical, REASON_MIN, why } from '../src/api.js';

  let { api, kid, onclose } = $props();
  let reason = $state('');
  let busy = $state(false);
  let notes = $state(null);
  let error = $state('');

  async function read() {
    busy = true;
    try {
      notes = await medical(api, kid.id, reason);
      error = '';
    } catch (e) {
      error = why(e, 'medical');
    }
    busy = false;
  }
  const close = () => { notes = null; onclose?.(); };
</script>

<li-modal open label={`Medical notes: ${kid.name}`} onclose={close}>
  <div class="stack" data-medical={kid.id}>
    {#if notes}
      <p class="muted" data-logged>Read logged{notes.at ? ` at ${notes.at}` : ''}.</p>
      <p class="notes scroll" data-notes>{notes.notes || 'No notes on file.'}</p>
      <div class="row"><li-button data-act="done" variant="secondary" onclick={close}>Done</li-button></div>
    {:else}
      <p class="muted">These notes are sealed. Say why you need them; your name, the time and the reason are logged.</p>
      <li-input label="Reason" data-field="reason" placeholder={`At least ${REASON_MIN} characters`} value={reason} onchange={(e) => (reason = e.detail?.value ?? '')}></li-input>
      {#if error}<p class="err" role="alert" data-medical-err>{error}</p>{/if}
      <div class="row">
        <li-button data-act="read" disabled={busy || reason.trim().length < REASON_MIN} onclick={read}>Read notes</li-button>
        <li-button data-act="cancel" variant="secondary" onclick={close}>Cancel</li-button>
      </div>
    {/if}
  </div>
</li-modal>

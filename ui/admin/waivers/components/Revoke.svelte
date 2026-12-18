<script>
  // Revoke one signature with a required reason (kept with the waiver, chained and audited
  // server-side). The row stays listed, marked revoked; the family must sign again.
  import { REASON_MAX, revoke, whyManage } from '../src/manage.js';

  let { api, row, ondone, onclose } = $props();
  let reason = $state('');
  let busy = $state(false);
  let error = $state('');

  async function go() {
    busy = true;
    try {
      await revoke(api, row.id, reason);
      ondone?.(row.id);
    } catch (e) { error = whyManage(e); }
    busy = false;
  }
</script>

<li-modal open label={`Revoke waiver: ${row.who}`} onclose={() => onclose?.()}>
  <div class="editor" data-revoke={row.id}>
    <p class="muted">Signed by {row.signer} on {row.signed}. Revoking keeps the record but the waiver no longer counts; the family has to sign again.</p>
    <li-input label="Reason" data-field="reason" placeholder={`Required, up to ${REASON_MAX} characters`} value={reason} onchange={(e) => (reason = e.detail?.value ?? '')}></li-input>
    {#if error}<p class="err" role="alert" data-revoke-err>{error}</p>{/if}
    <div class="row">
      <li-button data-act="revoke-go" disabled={busy || !reason.trim()} onclick={go}>Revoke</li-button>
      <li-button data-act="revoke-cancel" variant="secondary" onclick={() => onclose?.()}>Cancel</li-button>
    </div>
  </div>
</li-modal>

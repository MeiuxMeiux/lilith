<script>
  // The owner's forget action: a li-modal asks for the day (li-date, never in the future;
  // a year back by default) and says plainly what goes; Forget asks for a fresh passkey
  // (li-step-up via `stepUp`) and retries once. Admins get "only the owner" from the server.
  import { addDays, longLabel, today } from '../../../kit/src/dates.js';
  import { forget, why } from '../src/api.js';

  let { api = null, stepUp, ondone, now = today() } = $props();
  let open = $state(false);
  let before = $state('');
  let busy = $state(false);
  let status = $state({ text: '', bad: false });

  const start = () => ((before = addDays(now, -365)), (status = { text: '', bad: false }), (open = true));

  async function go() {
    busy = true;
    try {
      const n = await forget(api, before, stepUp);
      open = false;
      status = { text: `Forgot ${n} daily ${n === 1 ? 'row' : 'rows'} from before ${longLabel(before)}.`, bad: false };
      ondone?.();
    } catch (e) {
      status = { text: why(e), bad: true };
    }
    busy = false;
  }
</script>

<section class="card stack" data-forget aria-labelledby="forget-h">
  <h3 id="forget-h">Forget old visits</h3>
  <p class="note">Deletes the daily counts before a day you choose. This cannot be undone. Owner only.</p>
  <div class="row"><li-button data-act="forget" variant="secondary" onclick={start}>Forget old visits</li-button></div>
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite" data-forget-status>{status.text}</p>
  <li-modal {open} label="Forget old visits" onclose={() => (open = false)}>
    <div class="stack">
      <li-date label="Forget everything before" data-field="before" value={before} max={now} onchange={(e) => (before = e.detail?.value ?? '')}></li-date>
      <p class="note">Every daily count before {before ? longLabel(before) : 'that day'} is deleted for good. Counts from that day on stay.</p>
      {#if status.bad}<p class="err" data-modal-err>{status.text}</p>{/if}
      <div class="row">
        <li-button data-act="confirm" variant="danger" disabled={busy || !before} onclick={go}>Forget</li-button>
        <li-button data-act="cancel" variant="secondary" onclick={() => (open = false)}>Cancel</li-button>
      </div>
    </div>
  </li-modal>
</section>

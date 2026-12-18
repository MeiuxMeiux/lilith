<script>
  // Bulk decline: the picked requests, behind a confirm that says no mail is sent. Moves run
  // one at a time; each failure is listed with its reason and stays picked.
  import { declineAll } from '../src/find.js';

  let { api = null, picked = [], ondone, onclear } = $props();
  let asking = $state(false);
  let busy = $state(false);
  let said = $state('');
  let failed = $state([]);

  async function go() {
    busy = true;
    const res = await declineAll(api, picked);
    busy = false;
    asking = false;
    failed = res.failed;
    said = `Declined ${res.done.length}.${res.failed.length ? ` ${res.failed.length} did not move.` : ''}`;
    ondone?.(res.done, res.failed.map((f) => f.r.id));
  }
</script>

<div class="stack tight" data-bulk-area>
  {#if picked.length}
    <div class="card row" data-bulk>
      <span class="name grow" data-picked>{picked.length} selected</span>
      <li-button variant="secondary" data-act="decline-all" onclick={() => ((said = ''), (failed = []), (asking = true))}>Decline selected</li-button>
      <li-button variant="secondary" data-act="clear-picks" onclick={() => onclear?.()}>Clear selection</li-button>
    </div>
  {/if}
  <p class="note" role="status" data-bulk-done>{said}</p>
  {#if failed.length}
    <ul class="rows err" data-failed>
      {#each failed as f (f.r.id)}<li>{f.r.name || f.r.email}: {f.why}</li>{/each}
    </ul>
  {/if}
  {#if asking}
    <li-modal open label="Decline selected" onclose={() => (asking = false)}>
      <div class="stack sheet" data-confirm>
        <h3>Decline {picked.length} request{picked.length === 1 ? '' : 's'}?</h3>
        <p class="note">No mail is sent. Reply to anyone you want to tell yourself.</p>
        <div class="row">
          <li-button data-act="confirm-decline" disabled={busy} onclick={go}>Decline {picked.length}</li-button>
          <li-button variant="secondary" data-act="close" onclick={() => (asking = false)}>Back</li-button>
        </div>
      </div>
    </li-modal>
  {/if}
</div>

<script>
  // The review lock on a pending story: free -> "Take the review lock"; yours -> renew or
  // release; someone else's -> "Locked by X until T" (no take button). A 409 from a race
  // shows the holder inline and adopts their lock.
  import { takeLock, unlock, when } from '../src/api.js';

  let { api, run, who, id, lock = null, onlock } = $props();
  let error = $state('');
  let busy = $state(false);
  const mine = $derived(Boolean(lock && lock.holder === who.me));

  async function take() {
    busy = true;
    let l = null;
    error = await run(async () => (l = await takeLock(api, id)));
    busy = false;
    if (!error) onlock?.(l);
  }

  async function release() {
    busy = true;
    error = await run(() => unlock(api, id));
    busy = false;
    if (!error) onlock?.(null);
  }
</script>

<div class="card stack" data-part="lock">
  <h3>Review lock</h3>
  {#if !lock}
    <p class="note" data-lock-state="free">Nobody is reviewing this story. Take the lock so edits and moves stay yours for 15 minutes.</p>
    <div class="row"><li-button data-act="lock" variant="primary" disabled={busy} onclick={take}>Take the review lock</li-button></div>
  {:else if mine}
    <p class="note" data-lock-state="mine">You hold the review lock until {when(lock.expires_at)}.</p>
    <div class="row">
      <li-button data-act="renew" variant="secondary" disabled={busy} onclick={take}>Renew</li-button>
      <li-button data-act="unlock" variant="secondary" disabled={busy} onclick={release}>Release</li-button>
    </div>
  {:else}
    <p data-lock-state="theirs"><strong>Locked by <span class="mono">{lock.holder}</span></strong> until {when(lock.expires_at)}. Edits and moves wait for them.</p>
  {/if}
  <p class="err" role="alert" data-lock-error>{error}</p>
</div>

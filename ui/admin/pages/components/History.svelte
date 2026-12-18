<script>
  // Revision history, newest first. Restore asks inline first (Restore -> Confirm/Cancel,
  // no modal) and then makes a NEW revision from the old one; old revisions never change.
  let { entries, current, busy = false, onrestore } = $props();
  import { when } from '../src/words.js';
  let asking = $state(0);
</script>

<section class="stack" aria-labelledby="hi-h" data-history>
  <h3 id="hi-h">History</h3>
  {#if entries.length}
    <ul class="rows">
      {#each entries as h (h.rev)}
        <li class="item" data-rev={h.rev}>
          <span class="code">Revision {h.rev}</span>
          {#if h.at_ms}<span class="note">{when(h.at_ms)}</span>{/if}
          {#if h.by}<span class="note">by {h.by}</span>{/if}
          {#if h.from}<span class="note" data-from>restored from {h.from}</span>{/if}
          {#if h.rev === current}<span class="chip on" data-current>current</span>
          {:else}
            <span class="row end">
              {#if asking === h.rev}
                <span class="note">Restore revision {h.rev} as a new revision?</span>
                <li-button variant="primary" data-act="confirm" disabled={busy} onclick={() => ((asking = 0), onrestore(h.rev))}>Confirm restore</li-button>
                <li-button variant="secondary" data-act="cancel" onclick={() => (asking = 0)}>Cancel</li-button>
              {:else}
                <li-button variant="secondary" data-act="restore" disabled={busy} onclick={() => (asking = h.rev)}>Restore</li-button>
              {/if}
            </span>
          {/if}
        </li>
      {/each}
    </ul>
  {:else}
    <p class="note" data-empty>No revisions yet.</p>
  {/if}
</section>

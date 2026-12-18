<script>
  // Bulk triage (tickets.triage only): Select all shown, then Move to with only the moves
  // legal for every picked ticket. Moves run one at a time; each failure is listed with its
  // reason and stays picked (ondone gets the moved and failed ids; the panel reloads).
  import { common, moveAll } from '../src/triage.js';
  import { STATUS } from '../src/words.js';

  let { api = null, picked = [], shown = [], onpick, ondone } = $props();
  let to = $state('');
  let busy = $state(false);
  let said = $state('');
  let failed = $state([]);
  const moves = $derived(common(picked));
  const target = $derived(moves.includes(to) ? to : '');

  async function go() {
    busy = true;
    said = '';
    const n = picked.length;
    const res = await moveAll(api, picked, target);
    busy = false;
    failed = res.failed;
    said = `Moved ${res.done.length} of ${n} to ${STATUS[target]}.${res.failed.length ? ` ${res.failed.length} did not move and stay selected.` : ''}`;
    to = '';
    ondone?.(res.done, res.failed.map((f) => f.r.id));
  }
</script>

<div class="stack" data-bulk-area>
  <div class="row" data-bulk>
    {#if shown.length}
      <li-button variant="secondary" data-act="pick-all" disabled={busy} onclick={() => onpick?.(shown.map((r) => r.id))}>Select all shown</li-button>
    {/if}
    {#if picked.length}
      <span class="name" data-picked>{picked.length} selected</span>
      {#if moves.length}
        <li-select label="Move to" data-field="to" value={target} onchange={(e) => (to = e.detail.value)}>
          <li-option value="">Pick a status</li-option>
          {#each moves as m (m)}<li-option value={m}>{STATUS[m]}</li-option>{/each}
        </li-select>
        <li-button data-act="move-all" disabled={busy || !target} onclick={go}>Move {picked.length}</li-button>
      {:else}
        <span class="note" data-no-moves>No move fits every selected ticket.</span>
      {/if}
      <li-button variant="secondary" data-act="clear-picks" disabled={busy} onclick={() => onpick?.([])}>Clear selection</li-button>
    {/if}
  </div>
  <p class="note" role="status" data-bulk-done>{said}</p>
  {#if failed.length}
    <ul class="rows err" data-failed>
      {#each failed as f (f.r.id)}<li data-failed-row={f.r.id}>#{f.r.number} {f.r.title}: {f.why}</li>{/each}
    </ul>
  {/if}
</div>

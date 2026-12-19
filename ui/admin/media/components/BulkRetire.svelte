<script>
  // Retire the ticked items, after a confirm that lists each name. Items a published page
  // still shows are refused and named with their pages; the rest leave the library at once
  // (they can be restored from Show > Retired; nothing is deleted).
  import { retireMany } from '../src/api.js';
  import { name } from '../src/filters.js';
  import { inUse, why } from '../src/library.js';

  let { api = null, picked = [], onend } = $props();
  let ask = $state(false);
  let busy = $state(false);
  let ok = $state('');
  let bad = $state([]);
  const plural = (k) => `${k} item${k === 1 ? '' : 's'}`;

  async function go() {
    busy = true;
    ok = '';
    bad = [];
    const by = new Map(picked.map((i) => [i.id, i]));
    try {
      const r = await retireMany(api, [...by.keys()]);
      ok = r.retired.length ? `Retired ${plural(r.retired.length)}. Restore them from Show > Retired.` : 'Nothing retired.';
      bad = [...r.in_use.map((u) => `${name(by.get(u.id))}: ${inUse(u.pages)}`), ...r.missing.map((id) => `${name(by.get(id))}: already gone.`)];
      ask = false;
      await onend?.(r);
    } catch (e) {
      bad = [why(e)];
    } finally {
      busy = false;
    }
  }
</script>

{#if picked.length}
  <div class="row">
    <li-button variant="secondary" data-act="bulk-retire" disabled={busy} onclick={() => (ask = true)}>Retire {plural(picked.length)}</li-button>
  </div>
  {#if ask}
    <div class="card stack" role="group" aria-label="Retire selected items" data-retire-confirm>
      <p>Retire {plural(picked.length)}? Items a published page shows are skipped. You can restore them later.</p>
      <ul class="rows">{#each picked as i (i.id)}<li>{name(i)}</li>{/each}</ul>
      <div class="row">
        <li-button data-act="retire-go" disabled={busy} onclick={go}>Retire {plural(picked.length)}</li-button>
        <li-button variant="secondary" data-act="retire-back" disabled={busy} onclick={() => (ask = false)}>Back</li-button>
      </div>
    </div>
  {/if}
{/if}
<p class="note" role="status" data-retire-done>{ok}</p>
{#if bad.length}<ul class="err rows" role="alert" data-retire-failed>{#each bad as b, i (i)}<li>{b}</li>{/each}</ul>{/if}

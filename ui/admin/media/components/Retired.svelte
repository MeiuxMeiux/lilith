<script>
  // Retired files (media.manage): what left the library, newest retirement first, each with
  // Restore. Files are never deleted, so a restored item comes back exactly as it was
  // (details, focal point, every cut). Retired items have no preview: the swatch shows.
  import { restore, retired } from '../src/api.js';
  import { name } from '../src/filters.js';
  import { size, why } from '../src/library.js';
  import Thumb from './Thumb.svelte';

  let { api = null, onrestored } = $props();
  let list = $state([]);
  let loaded = $state(false);
  let busy = $state(false);
  let err = $state('');
  let ok = $state('');

  async function run(fn) {
    busy = true;
    err = '';
    try {
      await fn();
    } catch (e) {
      err = why(e);
    } finally {
      busy = false;
    }
  }
  $effect(() => {
    if (api && !loaded) run(async () => ((list = await retired(api)), (loaded = true)));
  });
  const back = (i) =>
    run(async () => {
      ok = '';
      await restore(api, i.id);
      list = await retired(api);
      ok = `Restored ${name(i)}.`;
      await onrestored?.(i.id);
    });
</script>

<div class="stack" data-retired>
  <p class="note">Retired files are hidden from the library and the picker, and from the site. Nothing is deleted.</p>
  <p class="err" role="alert">{err}</p>
  <p class="note" role="status" data-restored>{ok}</p>
  {#if loaded && !list.length}<p class="note" data-retired-empty>No retired files.</p>{/if}
  <ul class="grid" aria-busy={busy}>
    {#each list as i (i.id)}
      <li class="card tile" data-retired-item={i.id}>
        <Thumb {i} />
        <span class="note">{name(i)} · {size(i.bytes)}</span>
        <li-button variant="secondary" data-act="restore" disabled={busy} onclick={() => back(i)}>
          Restore<span class="sr"> {name(i)}</span>
        </li-button>
      </li>
    {/each}
  </ul>
</div>

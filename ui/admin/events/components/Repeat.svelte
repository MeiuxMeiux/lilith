<script>
  // Repeat a saved event: weekly or every two weeks, 2 to 12 times. The preview lists every
  // date first and marks the ones that already have an event; Make saves the copies as
  // private drafts one at a time. A failure halfway says which dates exist and which do not.
  import { COUNTS, EVERY, clashes, plan, repeat } from '../src/repeat.js';
  import { why } from '../src/words.js';
  import { when } from '../src/zone.js';

  let { api = null, e, all = [], onmade, ondone } = $props();
  let open = $state(false);
  let every = $state('7');
  let count = $state('4');
  let busy = $state(false);
  let err = $state('');
  let ok = $state('');
  const copies = $derived(open ? plan(e, every, count) : []);
  const list = (xs) => xs.map((c) => when(c.starts_at, c.tz)).join(', ');

  async function go() {
    busy = true;
    err = '';
    ok = '';
    try {
      const r = await repeat(api, copies, onmade);
      const made = `Made ${r.made.length} private draft${r.made.length === 1 ? '' : 's'}${r.made.length ? `: ${list(r.made)}` : ''}.`;
      if (r.failed) err = `${made} Stopped at ${when(r.failed.e.starts_at, r.failed.e.tz)}: ${why(r.failed.err)} Not made: ${list([r.failed.e, ...r.left])}.`;
      else (ok = made), (open = false), ondone?.(made);
    } catch (x) {
      err = why(x);
    } finally {
      busy = false;
    }
  }
</script>

<div class="stack" data-repeat>
  {#if !open}
    <li-button variant="secondary" data-act="repeat" onclick={() => ((open = true), (ok = ''))}>Repeat</li-button>
  {:else}
    <h3>Repeat {e.title}</h3>
    <div class="row">
      <li-segmented label="How often" data-field="every" value={every} options={EVERY} onchange={(x) => (every = x.detail.value)}></li-segmented>
      <li-select label="Times" data-field="count" value={count} onchange={(x) => (count = x.detail?.value ?? count)}>
        {#each COUNTS as n (n)}<li-option value={n}>{n}</li-option>{/each}
      </li-select>
    </div>
    <ul class="titles" data-repeat-dates>
      {#each copies as c, k (k)}
        {@const taken = clashes(c, all)}
        <li data-taken={taken.length ? '' : undefined}>{when(c.starts_at, c.tz)}{taken.length ? ` (already has ${taken.join(', ')})` : ''}</li>
      {/each}
    </ul>
    <p class="note">Copies are saved as private drafts. Nothing is announced and no mail is sent.</p>
    <div class="row">
      <li-button data-act="repeat-go" disabled={busy || !copies.length} onclick={go}>Make {copies.length} drafts</li-button>
      <li-button variant="secondary" data-act="repeat-back" disabled={busy} onclick={() => (open = false)}>Back</li-button>
    </div>
  {/if}
  <p class="err" role="alert" data-repeat-err>{err}</p>
  <p class="note" role="status" data-repeat-done>{ok}</p>
</div>

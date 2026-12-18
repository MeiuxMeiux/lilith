<script>
  // Setup: how bookings are taken, in one sentence, with 2-4 other ways as one-tap cards and
  // an Undo for the latest move. The venue zone is shown next to the viewer's only when they
  // differ. Writes need intake.manage; a 403 on read says so instead of the cards.
  import { setup, switchSetup, undoSetup, viewerZone, zoneLine } from '../src/setup.js';
  import { why } from '../src/words.js';

  let { api = null, viewer = viewerZone(), now = Date.now() } = $props();
  let v = $state(null);
  let busy = $state(false);
  let err = $state('');
  let done = $state('');
  const zones = $derived(v ? zoneLine(v.zone, viewer, now) : '');
  const DENIED = 'Your role cannot change how bookings are taken (needs intake.manage).';

  async function load() {
    try {
      v = await setup(api);
    } catch (e) {
      err = e?.status === 403 ? DENIED : why(e);
    }
  }
  async function move(run, words) {
    busy = true;
    [err, done] = ['', ''];
    try {
      const cur = await run();
      done = words(cur);
      await load();
    } catch (e) {
      err = e?.status === 403 ? DENIED : why(e, true);
    } finally {
      busy = false;
    }
  }
  const tap = (c) => move(() => switchSetup(api, c.id), (cur) => `Switched to ${cur.title || c.title}. Undo puts it back.`);
  const undo = () => move(() => undoSetup(api), (cur) => `Back to ${cur.title}.`);
  $effect(() => {
    if (api) load();
  });
</script>

<div class="stack" data-setup>
  {#if v}
    <div class="card stack tight" data-current={v.current.id}>
      <span class="name" data-title>{v.current.title}</span>
      <p data-sentence>{v.current.sentence}</p>
    </div>
    <p class="note" data-zones>{zones}</p>
    <h3>Other ways to set this up</h3>
    <ul class="rows" data-alternatives>
      {#each v.alternatives as c (c.id)}
        <li class="card stack tight" data-alt={c.id}>
          <span class="name">{c.title}</span>
          <p>{c.sentence}</p>
          <p class="note">{c.why}</p>
          <div class="row"><li-button variant="secondary" data-act="switch" disabled={busy} onclick={() => tap(c)}>Use this</li-button></div>
        </li>
      {/each}
    </ul>
  {/if}
  <p class="err" role="alert" data-err>{err}</p>
  <p class="note" role="status" data-done>{done}</p>
  {#if v?.can_undo}
    <div class="row">
      <li-button variant="secondary" data-act="undo-setup" disabled={busy} onclick={undo}>Undo last change</li-button>
      <span class="note" data-last>Last: {v.history[0]?.title} by {v.history[0]?.actor}</span>
    </div>
  {/if}
</div>

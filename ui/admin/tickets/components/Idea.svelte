<script>
  // An idea ticket's roadmap link (DS-61). Linked: the roadmap item's status, whether it is
  // public and its live votes. Not yet linked, with tickets.triage: Put on roadmap files it
  // once as a private request (the server returns the same item on a second call), then the
  // ticket refetches so the link shows. Bugs and questions show nothing.
  import { open, toRoadmap } from '../src/api.js';
  import { why } from '../src/words.js';

  let { api, t, triage = false, fresh } = $props();
  let busy = $state(false);
  let msg = $state({ text: '', bad: false });
  const STATUS = { now: 'Now', next: 'Next', later: 'Later', done: 'Done', archived: 'Archived' };
  const votes = (n) => (n === 1 ? '1 vote' : `${n} votes`);

  async function put() {
    busy = true;
    msg = { text: '', bad: false };
    try {
      await toRoadmap(api, t.id);
      fresh(await open(api, t.id));
      msg = { text: 'On the roadmap as a private idea. Publish it from Ideas to open it for votes.', bad: false };
    } catch (e) {
      msg = { text: why(e), bad: true };
    } finally {
      busy = false;
    }
  }
</script>

{#if t.kind === 'idea' && (t.roadmap || triage)}
  <section class="stack" aria-label="Roadmap" data-roadmap>
    {#if t.roadmap}
      <p class="row" data-linked={t.roadmap.item}>
        <span class="note">On the roadmap:</span>
        <span class="chip" data-rm-status>{STATUS[t.roadmap.status] ?? t.roadmap.status}</span>
        <span class="chip" data-rm-public>{t.roadmap.public ? 'Public' : 'Private'}</span>
        <span class="note" data-rm-votes>{votes(t.roadmap.votes)}</span>
      </p>
    {:else}
      <div class="row">
        <li-button variant="secondary" data-act="roadmap" disabled={busy} onclick={put}>Put on roadmap</li-button>
      </div>
    {/if}
    {#if msg.text}<p class={msg.bad ? 'err' : 'note'} role="status" data-rm-result>{msg.text}</p>{/if}
  </section>
{/if}

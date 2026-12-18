<svelte:options customElement={{ tag: 'li-roadmap', shadow: 'open', extend: kit(css) }} />

<script>
  // li-roadmap: the ideas board for signed-in staff and members. Each idea shows its live
  // vote count; while voting is on, one press of Vote casts the account's one vote (a
  // pressed li-button after that; votes are not taken back). Managers (roadmap.manage, the
  // owner by default) see private ideas too, turn voting on or off and publish an idea so
  // members can see it and vote. li-* controls only.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { board, publish, setVoting, vote, why } from '../src/api.js';
  import css from './roadmap.css?inline';

  let { api = null } = $props();
  let st = $state(null);
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);

  const STATUS = { now: 'Now', next: 'Next', later: 'Later', done: 'Done', archived: 'Archived' };
  const load = async () => (st = await board(api));

  async function say(text, bad = false) {
    result = { text, bad };
    await tick();
    msg?.focus();
  }

  async function act(go) {
    busy = true;
    try {
      const text = await go();
      await load();
      await say(text);
    } catch (e) {
      await say(why(e), true);
      await load().catch(() => {});
    }
    busy = false;
  }

  const onVote = (i) => act(async () => (await vote(api, i.id), `Vote counted for "${i.title}".`));
  const onVoting = (on) => act(async () => (await setVoting(api, on), on ? 'Voting is on.' : 'Voting is off. Votes are kept.'));
  const onPublic = (i, on) => act(async () => (await publish(api, i.id, on), on ? `"${i.title}" is public.` : `"${i.title}" is private.`));
  const count = (n) => (n === 1 ? '1 vote' : `${n} votes`);

  $effect(() => {
    if (api) load().catch((e) => say(why(e), true));
  });
</script>

<section class="stack" aria-labelledby="rm-h" data-roadmap>
  <h2 id="rm-h">Ideas</h2>
  <p class="note">Ideas we are thinking about. {st?.voting ? 'Vote for the ones you want most: one vote per idea.' : 'Voting is not open yet.'}</p>
  {#if st?.manage}
    <div class="row">
      <li-switch label="Members can vote" data-voting checked={st.voting} disabled={busy} onchange={(e) => onVoting(e.detail.checked)}></li-switch>
    </div>
  {/if}
  {#if st && !st.items.length}
    <p class="note" data-empty>No ideas on the board yet.</p>
  {/if}
  {#if st?.items.length}
    <ol class="rows" data-items>
      {#each st.items as i (i.id)}
        <li class="card item" data-item={i.id}>
          <span class="name grow">{i.title}</span>
          <span class="chip">{STATUS[i.status] ?? i.status}</span>
          {#if st.manage && !i.public}<span class="chip" data-private>Private</span>{/if}
          <span class="note" data-votes>{count(i.votes)}</span>
          {#if st.voting && i.public}
            <li-button variant={i.mine ? 'primary' : 'secondary'} pressed={i.mine} data-act="vote" disabled={busy || i.mine} onclick={() => onVote(i)}>{i.mine ? 'Voted' : 'Vote'}</li-button>
          {/if}
          {#if st.manage}
            <li-switch label="Public" data-public checked={i.public} disabled={busy} onchange={(e) => onPublic(i, e.detail.checked)}></li-switch>
          {/if}
        </li>
      {/each}
    </ol>
  {/if}
  <p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-result>{result.text}</p>
</section>

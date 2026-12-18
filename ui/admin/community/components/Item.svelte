<script>
  // One queue entry: the excerpt as text (never HTML), held/flag state, reasons, author.
  // Approve / Hide open the inline confirm (Act); success drops the entry from the list.
  import { decide } from '../src/api.js';
  import Act from './Act.svelte';

  let { it, api, run, readonly = false, ondone, onmember } = $props();
  let asking = $state('');
  let busy = $state(false);
  const LABEL = { spam: 'Spam', abuse: 'Abuse', off_topic: 'Off topic', other: 'Other' };

  async function submit(reason) {
    busy = true;
    const act = asking;
    const err = await run(() => decide(api, it.id, act, reason));
    busy = false;
    if (err === '') ondone?.(it.id, act);
    return err ?? '';
  }
</script>

<li class="card stack" data-item={it.id}>
  {#if it.excerpt}
    <p class="excerpt" data-excerpt>{it.excerpt}</p>
  {:else}
    <p class="note" data-excerpt>(no text)</p>
  {/if}
  <p class="meta">
    {#if it.held}<span class="tag" data-held>Held</span>{/if}
    {#if it.flags > 0}<span class="tag" data-flags>{it.flags} {it.flags === 1 ? 'flag' : 'flags'}</span>{/if}
    {#each it.reasons as r (r)}<span class="tag" data-reason={r}>{LABEL[r] ?? r}</span>{/each}
  </p>
  <p class="note">By <span class="mono" data-author>{it.author}</span> on <span class="mono">{it.node}</span></p>
  {#if asking}
    <Act verb={asking === 'approve' ? 'Approve' : 'Hide'} what="this comment" danger={asking === 'hide'} {busy}
      onsubmit={submit} oncancel={() => (asking = '')} />
  {:else if !readonly}
    <div class="row">
      <li-button data-act="approve" variant="primary" onclick={() => (asking = 'approve')}>Approve</li-button>
      <li-button data-act="hide" variant="danger" onclick={() => (asking = 'hide')}>Hide</li-button>
      <li-button data-act="author" variant="secondary" onclick={() => onmember?.(it.author)}>Act on author</li-button>
    </div>
  {/if}
</li>

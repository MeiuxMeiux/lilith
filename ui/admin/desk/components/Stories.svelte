<script>
  // The story list: status chips (one per state) filter the list; each row shows the
  // headline as text, its status, kind, assignee (author) and the review-lock holder.
  // The pitch form sits below (only for desk.pitch holders when perms are known).
  import { allowed } from '../../shell/src/registry.js';
  import { STATES } from '../src/api.js';
  import Pitch from './Pitch.svelte';

  let { api, run, who, filter, items, onpick, onopen, onrefresh, onpitched } = $props();
  const NAME = { pitch: 'Pitches', accepted: 'Accepted', draft: 'Drafts', pending: 'In review', published: 'Published', rejected: 'Rejected' };
  const holder = (l) => (l.holder === who.me ? 'you' : l.holder);
</script>

<div class="stack" data-part="stories">
  <div class="row" role="group" aria-label="Filter by status">
    {#each STATES as s (s)}
      <li-button data-state-chip={s} variant={s === filter ? 'primary' : 'secondary'} pressed={s === filter} onclick={() => onpick?.(s)}>{NAME[s]}</li-button>
    {/each}
  </div>
  <div class="row spread">
    <h3>{NAME[filter]}</h3>
    <li-button data-act="refresh" variant="secondary" onclick={() => onrefresh?.()}>Refresh</li-button>
  </div>
  {#if items.length === 0}
    <p class="note" data-state="empty">No stories with this status.</p>
  {:else}
    <ul class="list stack">
      {#each items as s (s.id)}
        <li class="card stack" data-story={s.id}>
          <p class="headline" data-headline>{s.headline || '(no headline)'}</p>
          <p class="meta">
            <span class="tag" data-status={s.state}>{s.state}</span>
            <span class="tag">{s.kind}</span>
            {#if s.lock}<span class="tag" data-lock>Locked by {holder(s.lock)}</span>{/if}
          </p>
          <p class="note">Assignee <span class="mono" data-assignee>{s.author}</span></p>
          <div class="row"><li-button data-act="open" variant="secondary" onclick={() => onopen?.(s.id)}>Open</li-button></div>
        </li>
      {/each}
    </ul>
  {/if}
  {#if who.perms === null || allowed('desk.pitch', who.perms)}
    <Pitch {api} {run} {onpitched} />
  {/if}
</div>

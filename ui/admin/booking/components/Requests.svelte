<script module>
  // Details and bulk decline are their own chunks (keeps booking-* under the 16 kB lazy gate).
  const detailPanel = import('./Detail.svelte');
  const bulkPanel = import('./Bulk.svelte');
  const fixPanel = import('./Fix.svelte');
</script>

<script>
  // Requests: cards by status (Open first = new + held), the date, place and message up
  // front, then the moves this status allows plus Reply, Add note and Details. Every action
  // opens Action (the mail it will send, editable) before anything is written. Details opens
  // the whole request (Detail); closing it puts focus back on that card's Details button.
  // Find searches and sorts what the status filter shows; new and held cards can be picked
  // for Decline selected (Bulk). Change details (Fix) makes a new request; Undo follows.
  import { MOVES } from '../src/api.js';
  import { declinable, find } from '../src/find.js';
  import { FIXABLE, UNDO_MS } from '../src/fix.js';
  import { day, when } from '../src/mail.js';
  import { ACTION, FILTERS, STATUS, empty, shown } from '../src/words.js';
  import Action from './Action.svelte';
  import Find from './Find.svelte';
  import Undo from './Undo.svelte';

  let { api = null, all = [], hold = 5, words = {}, onmoved, onreload } = $props();
  let filter = $state('open');
  let q = $state('');
  let sort = $state('date');
  let picks = $state([]); // ids picked for bulk decline
  let open = $state(null); // {r, action}
  let done = $state('');
  let seen = $state(null); // the request whose Details are open
  let list;
  let Detail = $state(null);
  let Bulk = $state(null);
  let Fix = $state(null);
  let fixing = $state(null); // the request in Change details
  let undo = $state(null); // {id, name, until} after a change
  fixPanel.then((m) => (Fix = m.default));
  const fixed = (r, id) => ((undo = { id, name: r.name || r.email, until: Date.now() + UNDO_MS }), (fixing = null), onreload?.());
  const reply = () => (open = { r: all.find((x) => x.id === undo.id) ?? fixing, action: 'reply' });
  detailPanel.then((m) => (Detail = m.default));
  bulkPanel.then((m) => (Bulk = m.default));
  function shut(id) {
    seen = null;
    queueMicrotask(() => list?.querySelector(`[data-request="${CSS.escape(id)}"] li-button[data-act="details"]`)?.focus());
  }
  const pick = (id, on) => (picks = on ? [...new Set([...picks, id])] : picks.filter((x) => x !== id));
  const clear = () => ((q = ''), (sort = 'date'), (filter = 'open'));
  const base = $derived(shown(all, filter));
  const rows = $derived(find(base, q, sort));
  const picked = $derived(all.filter((r) => picks.includes(r.id) && declinable(r)));
  const place = (r) => [r.details.venue, r.details.city].filter(Boolean).join(', ');
  const until = (r) => (r.status === 'held' && r.hold_until_ms ? `held until ${day(r.hold_until_ms, r.tz)}` : '');
  const acts = (r) => [...(MOVES[r.status] ?? []), 'reply', 'note', ...(FIXABLE.includes(r.status) ? ['fix'] : []), 'details'];
  const pressed = (r, a) => (a === 'details' ? (seen = r) : a === 'fix' ? (fixing = r) : (open = { r, action: a }));
</script>

<div class="stack" data-requests>
  <li-segmented label="Show" data-filter value={filter} options={FILTERS} onchange={(e) => (filter = e.detail.value)}></li-segmented>
  <Find {q} {sort} {rows} of={base.length} onq={(v) => (q = v)} onsort={(v) => (sort = v)} />
  {#if Bulk}
    <Bulk {api} {picked} onclear={() => (picks = [])}
      ondone={(moved, failed) => ((picks = failed), moved.forEach((r) => onmoved?.(r)))} />
  {/if}
  {#if undo}<Undo {api} u={undo} onundone={() => ((undo = null), onreload?.())} onreply={reply} />{/if}
  <p class="note" role="status" data-done>{done}</p>
  <ul class="rows" data-list bind:this={list}>
    {#each rows as r (r.id)}
      <li class="card stack tight" data-request={r.id}>
        <div class="row">
          <span class="name grow">{day(r.start_ms, r.tz)}</span>
          <span class="chip" data-chip={r.status}>{STATUS[r.status]}</span>
          {#if declinable(r)}
            <li-switch label="Select" data-pick checked={picks.includes(r.id)} onchange={(e) => pick(r.id, e.detail.checked)}></li-switch>
          {/if}
        </div>
        <span class="note">{[when(r.start_ms, r.tz), r.name, place(r), r.details.kind, until(r)].filter(Boolean).join(' · ')}</span>
        {#if r.details.message}<p class="msg" data-message>{r.details.message}</p>{/if}
        <div class="row acts">
          {#each acts(r) as a (a)}
            <li-button variant={a === 'accept' ? 'primary' : 'secondary'} data-act={a} onclick={() => ((done = ''), pressed(r, a))}>{ACTION[a]}</li-button>
          {/each}
        </div>
      </li>
    {/each}
  </ul>
  {#if !rows.length}
    <div class="row" data-empty-state>
      <p class="note grow" data-empty>{empty(filter)}{q.trim() ? ' Nothing matches the search.' : ''}</p>
      {#if q || sort !== 'date' || filter !== 'open'}<li-button variant="secondary" data-act="clear-filters" onclick={clear}>Clear filters</li-button>{/if}
    </div>
  {/if}
  {#if open}
    {#key open}
      <Action {api} r={open.r} action={open.action} {hold} {words}
        onclose={() => (open = null)}
        ondone={(r, words) => ((done = words), (open = null), onmoved?.(r))}
        onstale={() => ((open = null), onreload?.())} />
    {/key}
  {/if}
  {#if fixing && Fix}
    {#key fixing}<Fix {api} r={fixing} onclose={() => (fixing = null)} onsaved={(id) => fixed(fixing, id)} />{/key}
  {/if}
  {#if seen && Detail}
    {#key seen}<Detail {api} r={seen} onclose={() => shut(seen.id)} />{/key}
  {/if}
</div>

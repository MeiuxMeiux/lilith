<script>
  // Read-only history. mode "timeline": every booking, payment, check, message, note,
  // check-in/out and incident, filterable by type. mode "audit": who viewed or changed what.
  import { EVENTS } from '../src/profile_api.js';

  let { mode = 'timeline', rows = [] } = $props();
  const LABEL = { booking: 'Booking', payment: 'Payment', check: 'Check', message: 'Message', note: 'Note', checkin: 'Check-in', checkout: 'Check-out', incident: 'Incident' };
  const types = EVENTS.map((v) => ({ value: v, label: LABEL[v] }));
  let pick = $state([]);
  const shown = $derived(mode === 'timeline' && pick.length ? rows.filter((r) => pick.includes(r.type)) : rows);
  const when = (t) => t.slice(0, 16).replace('T', ' ');
</script>

<div class="stack" data-log={mode}>
  {#if mode === 'timeline'}
    <li-chip-picker label="Only show" data-field="types" options={types} value={pick} onchange={(e) => (pick = e.detail?.value ?? [])}></li-chip-picker>
  {:else}
    <p class="muted">Every view and change of this profile, newest first.</p>
  {/if}
  {#if !shown.length}
    <p class="muted" data-empty>{mode === 'audit' ? 'No views logged yet.' : 'Nothing on the timeline yet.'}</p>
  {:else}
    <ol class="rows scroll" aria-label={mode === 'audit' ? 'Who viewed or changed' : 'Timeline'}>
      {#if mode === 'audit'}
        {#each shown as r, i}
          <li class="item row" data-viewer={i}>
            <span class="k">{r.who}</span>
            <span>{r.action}{r.what ? `: ${r.what}` : ''}</span>
            {#if r.change}<span class="chip warn" data-change>Change</span>{/if}
            <span class="muted when">{when(r.at)}</span>
          </li>
        {/each}
      {:else}
        {#each shown as e, i (i)}
          <li class="item row" data-event={e.type}>
            <span class="chip" class:alert={e.type === 'incident'}>{LABEL[e.type]}</span>
            <span>{e.text}</span>
            <span class="muted when">{e.by ? `${e.by}, ` : ''}{when(e.at)}</span>
          </li>
        {/each}
      {/if}
    </ol>
  {/if}
</div>

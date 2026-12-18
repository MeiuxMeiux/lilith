<script>
  // Trips toolbar (A1-07): the month (sets From/To to it), any From/To range, search, status and
  // sort; select all shown, then Open or Close the picked trips in one action; CSV of what is shown.
  import { month, SORTS, STATUSES } from '../src/trips_find.js';

  let { day = $bindable(), from = $bindable(), to = $bindable(), q = $bindable(''), st = $bindable('all'), by = $bindable('soonest'), shown = [], picked = $bindable([]), busy = false, onbulk, onexport } = $props();
  const live = $derived(shown.filter((r) => !r.cancelled));
  const allOn = $derived(live.length > 0 && live.every((r) => picked.includes(r.id)));
  const pickMonth = (d) => { if (!d) return; day = d; [from, to] = month(d); };
</script>

<div class="bar">
  <li-date label="Month of" data-field="month" value={day} onchange={(e) => pickMonth(e.detail?.value)}></li-date>
  <li-date label="From" data-field="from" value={from} onchange={(e) => (from = e.detail?.value || from)}></li-date>
  <li-date label="To" data-field="to" value={to} onchange={(e) => (to = e.detail?.value || to)}></li-date>
</div>
<div class="bar">
  <li-input type="search" label="Find a trip" data-field="find" value={q} oninput={(e) => (q = e.target?.value ?? '')} onchange={(e) => (q = e.detail?.value ?? '')}></li-input>
  <li-segmented label="Status" data-field="status" value={st} options={STATUSES} onchange={(e) => (st = e.detail?.value ?? 'all')}></li-segmented>
  <li-segmented label="Sort by" data-field="sort" value={by} options={SORTS} onchange={(e) => (by = e.detail?.value ?? 'soonest')}></li-segmented>
</div>
<div class="bar">
  <li-check label="Select all shown" data-field="all" checked={allOn} disabled={!live.length} onchange={(e) => (picked = e.detail?.checked ? live.map((r) => r.id) : [])}></li-check>
  {#if picked.length}
    <li-button variant="secondary" data-act="bulk-open" disabled={busy} onclick={() => onbulk(true)}>Open {picked.length}</li-button>
    <li-button variant="ghost" data-act="bulk-close" disabled={busy} onclick={() => onbulk(false)}>Close {picked.length}</li-button>
  {/if}
  <span class="acts"><li-button variant="ghost" data-act="export" disabled={!shown.length} onclick={onexport}>Export CSV</li-button></span>
</div>

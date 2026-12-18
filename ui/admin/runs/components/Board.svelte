<svelte:options customElement={{ tag: 'li-runs-board', shadow: 'open', extend: kit(css) }} />

<script>
  // li-runs-board (DD-35): one trip's booking board. Rows = kids, columns = paid + each enabled
  // check; one tap flips a check (who/when logged server side), filters, select + bulk set a
  // check, CSV export (formula-escaped), name search + sort (name, status, balance), check editor, "Rain-check this trip" with a confirm.
  import { kit } from '../../../kit/src/host.js';
  import { bulkCheck, csv, FILTERS, filter, loadBoard, loadNames, missing, named, SORTS, view } from '../src/board_api.js';
  import { why } from '../src/api.js';
  import BoardRow from './BoardRow.svelte';
  import BoardRain from './BoardRain.svelte';
  import BoardChecks from './BoardChecks.svelte';
  import css from './board.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, run = '', stepUp = askStepUp, save = download } = $props();
  let b = $state(null);
  let mode = $state('loading');
  let error = $state('');
  let note = $state('');
  let show = $state('all');
  let find = $state('');
  let by = $state('booked');
  let picked = $state([]);
  let bulkOn = $state('');
  let sheet = $state('');
  let again = $state(0);
  let names = {};

  $effect(() => {
    void again;
    if (!api || !run) return;
    Promise.all([loadBoard(api, run), loadNames(api)]).then(([v, n]) => { names = n; v.rows = v.rows.map((r) => named(r, n)); b = v; mode = 'ready'; picked = picked.filter((s) => v.rows.some((r) => r.seat === s)); }, (e) => { error = why(e); mode = 'failed'; });
  });
  const rows = $derived(b ? view(filter(b.rows, b.checks, show), find, by) : []);
  const live = $derived(b && !b.run.cancelled);
  const pick = (seat, on) => (picked = on ? [...new Set([...picked, seat])] : picked.filter((s) => s !== seat));
  const allOn = $derived(rows.length > 0 && rows.every((r) => picked.includes(r.seat)));
  const put = (r) => { b.rows = b.rows.map((x) => (x.seat === r.seat ? named(r, names) : x)); };

  function download(name, text) {
    const a = document.createElement('a');
    a.href = URL.createObjectURL(new Blob([text], { type: 'text/csv' }));
    a.download = name; a.click();
    setTimeout(() => URL.revokeObjectURL(a.href), 1000);
  }
  async function bulk(ok) {
    if (!bulkOn) return (error = 'Pick which check to set.');
    try {
      await bulkCheck(api, run, picked, bulkOn, ok);
      note = `${ok ? 'Set' : 'Cleared'} ${b.checks.find((c) => c.id === bulkOn)?.label} for ${picked.length} ${picked.length === 1 ? 'child' : 'children'}.`;
      error = ''; picked = []; again++;
    } catch (e) { error = why(e); }
  }
  const exportCsv = () => save(`board-${b.run.id || run}.csv`, csv(b, picked.length ? b.rows.filter((r) => picked.includes(r.seat)) : rows));
</script>

<section class="board scroll" aria-labelledby="bd-h" data-board={run}>
  <h2 id="bd-h">{b ? b.run.title : 'Booking board'}</h2>
  {#if mode === 'loading'}<p class="muted">Loading the board…</p>{:else if mode === 'failed'}<p class="err" role="alert">{error}</p>{/if}
  {#if b}
    {#if b.run.cancelled}<p class="muted" data-cancelled>This trip is cancelled.</p>{/if}
    <div class="bar">
      <li-segmented label="Show" data-field="filter" value={show} options={FILTERS} onchange={(e) => (show = e.detail?.value ?? 'all')}></li-segmented>
      <span class="acts">
        <li-button variant="ghost" data-act="export" onclick={exportCsv}>Export CSV</li-button>
        <li-button variant="ghost" data-act="checks" onclick={() => (sheet = 'checks')}>Edit checks</li-button>
        {#if live}<li-button variant="danger" data-act="rain" onclick={() => (sheet = 'rain')}>Rain-check this trip</li-button>{/if}
      </span>
    </div>
    <div class="bar">
      <li-input type="search" label="Find a child or guardian" data-field="find" value={find} oninput={(e) => (find = e.target?.value ?? '')} onchange={(e) => (find = e.detail?.value ?? '')}></li-input>
      <li-segmented label="Sort by" data-field="sort" value={by} options={SORTS} onchange={(e) => (by = e.detail?.value ?? 'booked')}></li-segmented>
    </div>
    <div class="bar">
      <li-check label="Select all shown" data-field="all" checked={allOn} onchange={(e) => (picked = e.detail?.checked ? rows.map((r) => r.seat) : [])}></li-check>
      {#if picked.length && b.checks.length}
        <li-segmented label="Check" data-field="bulk-check" value={bulkOn} options={b.checks.map((c) => ({ value: c.id, label: c.label }))} onchange={(e) => (bulkOn = e.detail?.value ?? '')}></li-segmented>
        <li-button variant="secondary" data-act="bulk-on" onclick={() => bulk(true)}>Set for {picked.length}</li-button>
        <li-button variant="ghost" data-act="bulk-off" onclick={() => bulk(false)}>Clear for {picked.length}</li-button>
      {/if}
    </div>
    {#if !rows.length}<p class="muted" data-empty>{b.rows.length ? 'Nobody matches this filter.' : 'No kids booked on this trip yet.'}</p>{/if}
    <ul class="grid scroll" aria-label="Kids on this trip">
      {#each rows as r (r.seat)}
        <BoardRow {api} {r} checks={b.checks} need={missing(r, b.checks)} picked={picked.includes(r.seat)} onpick={(on) => pick(r.seat, on)} onrow={put} onerror={(m) => (error = m)} onchange={() => again++} />
      {/each}
    </ul>
    {#if error && mode === 'ready'}<p class="err" role="alert">{error}</p>{/if}
    {#if note}<p class="ok" role="status">{note}</p>{/if}
    {#if sheet === 'rain'}<BoardRain {api} {stepUp} run={b.run} onclose={() => (sheet = '')} ondone={(m) => ((note = m), (sheet = ''), again++)} />{/if}
    {#if sheet === 'checks'}<BoardChecks {api} onclose={() => (sheet = '')} ondone={(m) => ((note = m), (sheet = ''), again++)} />{/if}
  {/if}
</section>

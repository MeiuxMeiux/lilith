<svelte:options customElement={{ tag: 'li-tickets', shadow: 'open', extend: kit(css) }} />

<script>
  // li-tickets: bug reports, questions and ideas. Top: filter bar (status, opening on Open =
  // new + triaged + in progress, and kind li-selects apply at once, search on Enter or Search,
  // sort newest / oldest / most comments, Export CSV of the rows shown). Left: the rows
  // (number, title, kind, status chip, comment and screenshot counts). Right: the picked
  // ticket (Detail). Writes (status, comment, hide, bulk Move to) show only when the live nav
  // perms carry tickets.triage. 403 = No access.
  import { kit } from '../../../kit/src/host.js';
  import { canTriage, open, tickets, KINDS, STATUSES } from '../src/api.js';
  import { SORTS, asked, save, shown, sorted } from '../src/triage.js';
  import { KIND, NO_ACCESS, STATUS, why } from '../src/words.js';
  import Bulk from './Bulk.svelte';
  import Detail from './Detail.svelte';
  import css from './tickets.css?inline';

  let { api = null } = $props();
  let triage = $state(false);
  let rows = $state([]);
  let f = $state({ status: 'open', kind: '', q: '' });
  let sort = $state('newest');
  let picks = $state([]); // ids picked for Move to
  let mode = $state('loading'); // loading | ready | denied
  let busy = $state(false);
  let err = $state('');
  let t = $state(null);
  const view = $derived(sorted(shown(rows, f.status), sort));
  const picked = $derived(view.filter((r) => picks.includes(r.id)));

  async function run(fn) {
    busy = true;
    err = '';
    try {
      await fn();
    } catch (e) {
      if (e?.status === 403 && mode !== 'ready') mode = 'denied';
      err = why(e);
    } finally {
      busy = false;
    }
  }
  const load = () => run(async () => ((rows = await tickets(api, { ...f, status: asked(f.status) })), (mode = 'ready')));
  const pick = (id) => run(async () => (t = await open(api, id)));
  const check = (id, on) => (picks = on ? [...new Set([...picks, id])] : picks.filter((x) => x !== id));
  /** After a write: the detail is the truth; its row follows without a list refetch. */
  function fresh(d) {
    t = d;
    rows = rows.map((r) => (r.id === d.id ? { ...r, status: d.status, comments: d.comments.length } : r));
  }
  /** After a bulk move: failed rows stay picked; the list (and an open moved ticket) reload. */
  async function moved(done, failed) {
    picks = failed;
    await load();
    if (t && done.includes(t.id)) await pick(t.id);
  }
  function filter(k, v) {
    f[k] = v;
    load();
  }
  $effect(() => {
    if (!api) return;
    canTriage(api).then((v) => ((triage = v), load()));
  });
</script>

<section class="stack" aria-labelledby="tk-h" data-tickets>
  <h2 id="tk-h">Tickets</h2>
  {#if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> {NO_ACCESS}</p>
  {:else}
    <div class="row" role="search" aria-label="Filter tickets" data-filters>
      <li-select label="Status" data-field="status" value={f.status} onchange={(e) => filter('status', e.detail.value)}>
        <li-option value="open">Open</li-option>
        <li-option value="">Any status</li-option>
        {#each STATUSES as s (s)}<li-option value={s}>{STATUS[s]}</li-option>{/each}
      </li-select>
      <li-select label="Kind" data-field="kind" value={f.kind} onchange={(e) => filter('kind', e.detail.value)}>
        <li-option value="">Any kind</li-option>
        {#each KINDS as k (k)}<li-option value={k}>{KIND[k]}</li-option>{/each}
      </li-select>
      <li-input class="grow" type="search" label="Search" data-field="q" value={f.q}
        oninput={(e) => (f.q = e.currentTarget.value ?? '')} onkeydown={(e) => e.key === 'Enter' && load()}></li-input>
      <li-button variant="secondary" data-act="search" disabled={busy} onclick={load}>Search</li-button>
      <li-select label="Sort" data-field="sort" value={sort} onchange={(e) => (sort = e.detail.value)}>
        {#each SORTS as o (o.value)}<li-option value={o.value}>{o.label}</li-option>{/each}
      </li-select>
      {#if view.length}<li-button variant="secondary" data-act="csv" onclick={() => save(view)}>Export CSV</li-button>{/if}
    </div>
    {#if triage && mode === 'ready'}<Bulk {api} {picked} shown={view} onpick={(ids) => (picks = ids)} ondone={moved} />{/if}
    <div class="split">
      <div class="stack">
        {#if mode === 'loading'}
          <p class="note">Loading tickets.</p>
        {:else if view.length}
          <ul class="rows" aria-label="Tickets" data-list>
            {#each view as r (r.id)}
              <li class="card item" data-row={r.id}>
                {#if triage}
                  <li-check label="Select #{r.number}" data-select checked={picks.includes(r.id)} onchange={(e) => check(r.id, e.detail.checked)}></li-check>
                {/if}
                <li-button variant="secondary" data-act="open" pressed={t?.id === r.id} disabled={busy} onclick={() => pick(r.id)}>
                  #{r.number} {r.title}
                </li-button>
                <span class="chip" data-kind={r.kind}>{KIND[r.kind]}</span>
                <span class="chip" data-chip={r.status}>{STATUS[r.status]}</span>
                <span class="note" data-counts>{r.comments} comments, {r.shots} screenshots</span>
              </li>
            {/each}
          </ul>
        {:else}
          <p class="note" data-empty>No tickets match.</p>
        {/if}
      </div>
      {#if t}
        {#key t.id}
          <Detail {api} {t} {triage} {fresh} onstale={async () => (await pick(t.id), await load())} />
        {/key}
      {:else if mode === 'ready'}
        <p class="note" data-pick>Pick a ticket to read it.</p>
      {/if}
    </div>
  {/if}
  {#if err}<p class="err" role="alert" data-err>{err}</p>{/if}
</section>

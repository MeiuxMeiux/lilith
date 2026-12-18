<script>
  // Activity (BURN A2-06): who did what, newest first, read only. Filters by person, kind
  // of action and days; "Show older" follows the server's seq cursor, so a page never
  // shifts while new rows land. Only the server's allowlisted details are shown. The
  // chain line says whether the hash chain still verifies. CSV covers the rows shown.
  import { KINDS, csvHref, details, page, when, who } from '../src/audit.js';
  import { why } from '../src/api.js';

  let { api = null } = $props();
  let f = $state({ person: '', action: '', from: '', to: '' });
  let rows = $state([]);
  let people = $state([]);
  let next = $state(null);
  let chain = $state(null);
  let mode = $state('loading'); // loading | ready | denied | failed
  let error = $state('');

  let ask = 0; // only the latest request may land (filters can change mid-flight)
  async function load(more = false) {
    const mine = ++ask;
    try {
      const v = await page(api, f, more ? next : null);
      if (mine !== ask) return;
      rows = more ? [...rows, ...v.rows] : v.rows;
      (next = v.next), (people = v.people), (chain = v.chain), (mode = 'ready'), (error = '');
    } catch (e) {
      if (mine !== ask) return;
      mode = e?.status === 403 ? 'denied' : mode === 'ready' ? 'ready' : 'failed';
      error = why(e);
    }
  }
  const set = (k) => (e) => ((f[k] = e.detail?.value ?? ''), load());

  $effect(() => {
    if (api) load();
  });
</script>

<div class="stack" data-activity>
  {#if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot see the activity log.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading activity.</p>
  {:else}
    <div class="filters">
      <li-select label="Person" value={f.person} data-field="person" onchange={set('person')}>
        <li-option value="">Anyone</li-option>
        {#each people as p (p.id)}<li-option value={p.id}>{p.name}</li-option>{/each}
      </li-select>
      <li-select label="What" value={f.action} data-field="kind" onchange={set('action')}>
        {#each KINDS as k (k.value)}<li-option value={k.value}>{k.label}</li-option>{/each}
      </li-select>
      <li-date label="From" data-field="from" value={f.from} onchange={set('from')}></li-date>
      <li-date label="To" data-field="to" value={f.to} onchange={set('to')}></li-date>
    </div>
    <div class="head">
      {#if chain}
        <p class="chain" data-chain data-intact={chain.intact === true}>
          {chain.intact === true ? `Log intact: all ${chain.rows} entries check out.` : `Log broken at entry ${chain.at}: tell the owner.`}
        </p>
      {/if}
      {#if rows.length}<a class="link" data-act="csv" href={csvHref(rows)} download="activity.csv">CSV of {rows.length} shown</a>{/if}
    </div>
    {#if rows.length}
      <ul class="log">
        {#each rows as r (r.seq)}
          <li data-seq={r.seq} data-action={r.action}>
            <span class="what">{who(r)} {r.words}</span>
            {#if r.target || details(r.detail)}<span class="meta"> · {[r.target, details(r.detail)].filter(Boolean).join(' · ')}</span>{/if}
            <div class="meta">{when(r.ts)}</div>
          </li>
        {/each}
      </ul>
      {#if next}<li-button data-act="older" variant="secondary" onclick={() => load(true)}>Show older</li-button>{/if}
    {:else}
      <p class="note" data-empty>Nothing matches these filters.</p>
    {/if}
  {/if}
  <p class="err" role="status" aria-live="polite">{error}</p>
</div>

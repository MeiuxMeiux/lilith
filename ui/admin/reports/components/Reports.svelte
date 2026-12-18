<svelte:options customElement={{ tag: 'li-admin-reports', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-reports: staff reports over a date range (presets or custom from/to days). Overview
  // (first) sums the same tables into five numbers, each opening its report, plus the next trips. Runs tables (bookings, money, checks,
  // waitlist, credits) come from the server and export as server CSV; cert expiries and the
  // profile audit log are built here and export through the same formula-safe CSV rules.
  // No sealed household field is ever requested or shown.
  import { untrack } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { today } from '../../../kit/src/dates.js';
  import '../../../kit/components/Date.svelte';
  import { RANGES, TITLES, VIEWS, audit, certs, csvUrl, report, why, win } from '../src/api.js';
  import Overview from './Overview.svelte';
  import { href } from '../src/csv.js';
  import css from './reports.css?inline';

  let { api = null, now = today() } = $props();
  let view = $state('overview');
  let range = $state('week');
  // Custom dates start on today; untrack: later `now` changes must not reset a picked range.
  let from = $state(untrack(() => now));
  let to = $state(untrack(() => now));
  let subject = $state('');
  let tables = $state(null);
  let error = $state('');
  let seq = 0;

  async function load() {
    const n = ++seq;
    tables = null;
    try {
      const v = VIEWS.find((x) => x.value === view) ?? VIEWS[0];
      let out;
      const c = { from, to };
      if (v.value === 'overview') out = [];
      else if (v.value === 'certs' || v.value === 'audit') {
        const t = v.value === 'certs' ? await certs(api, now) : await audit(api, subject);
        out = [{ kind: v.value, ...t, href: href(t) }];
      } else {
        const ts = await Promise.all(v.kinds.map((k) => report(api, k, range, now, c)));
        out = v.kinds.map((k, i) => ({ kind: k, ...ts[i], href: csvUrl(k, range, now, c) }));
      }
      if (n === seq) (tables = out), (error = '');
    } catch (e) {
      if (n === seq) error = why(e);
    }
  }
  const cols = (t) => t.cols.map((c) => ({ key: c, label: c.replace(/_cents$/, '').replaceAll('_', ' '), sortable: true }));
  const rows = (t) => t.rows.map((r, i) => Object.fromEntries([['id', `r${i}`], ...t.cols.map((c, j) => [c, r[j]])]));
  // view, range and subject are read before load's first await, so the effect reruns on them.
  const pick = (f) => (e) => f(e.detail?.value ?? '');

  $effect(() => {
    if (api) load();
  });
</script>

<section class="stack" aria-labelledby="rp-h">
  <div class="head">
    <h2 id="rp-h" class="grow">Reports</h2>
    <li-segmented label="Report" data-field="view" options={VIEWS} value={view} onchange={pick((v) => (view = v || 'overview'))}></li-segmented>
  </div>
  <div class="row">
    {#if view === 'audit'}
      <li-input label="Person (id, blank = everyone)" data-field="subject" value={subject} onchange={pick((v) => (subject = v))}></li-input>
    {:else if view !== 'certs'}
      <li-segmented label="Run dates" data-field="range" options={RANGES} value={range} onchange={pick((v) => (range = v || 'week'))}></li-segmented>
      {#if range === 'custom'}
        <li-date label="From" data-field="from" value={from} onchange={pick((v) => (from = v || from))}></li-date>
        <li-date label="To" data-field="to" value={to} min={from} onchange={pick((v) => (to = v || to))}></li-date>
      {/if}
    {/if}
  </div>
  {#if error}
    <p class="err" data-error>{error}</p>
  {:else if view === 'overview' && tables}
    <Overview {api} w={win(range, now, { from, to })} nowMs={Date.parse(`${now}T00:00:00Z`)} go={(v) => (view = v)} />
  {:else if !tables}
    <p class="note">Loading the report.</p>
  {:else}
    {#each tables as t (t.kind)}
      <div class="card stack" data-report={t.kind}>
        <div class="head">
          <h3 class="grow">{TITLES[t.kind] ?? t.kind}</h3>
          <a class="dl" data-csv={t.kind} href={t.href} download={`report-${t.kind}.csv`}>Export CSV</a>
        </div>
        {#if t.rows.length}
          <div class="scroll"><li-table label={TITLES[t.kind] ?? t.kind} columns={cols(t)} rows={rows(t)}></li-table></div>
        {:else}
          <p class="note" data-empty>Nothing in this range.</p>
        {/if}
      </div>
    {/each}
  {/if}
</section>

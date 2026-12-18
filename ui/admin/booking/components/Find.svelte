<script>
  // The requests toolbar: search (every word, any of name, email, venue, city, message),
  // sort (event date or newest), the result count and Export CSV of the rows on screen.
  import { SORTS, count, csvHref } from '../src/find.js';

  let { q = '', sort = 'date', rows = [], of = 0, onq, onsort } = $props();
  const href = $derived(csvHref(rows));
</script>

<div class="stack tight" data-find>
  <div class="row">
    <li-input class="grow" type="search" label="Search requests" data-field="search" value={q} oninput={(e) => onq?.(e.currentTarget.value ?? '')}></li-input>
    <li-segmented label="Sort" data-sort value={sort} options={SORTS} onchange={(e) => onsort?.(e.detail.value)}></li-segmented>
  </div>
  <div class="row">
    <span class="note grow" role="status" data-count>{count(rows.length, of)}</span>
    {#if rows.length}<a class="dl" data-csv {href} download="booking-requests.csv">Export CSV</a>{/if}
  </div>
</div>

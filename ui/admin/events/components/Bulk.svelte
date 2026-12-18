<script>
  // Bulk: what to do with the ticked rows, and CSV of the rows shown. An action first opens
  // a confirm that lists every title; Announce says up front which private events it will
  // skip. Rows save one at a time; the result names each skip and each failure.
  import { ACTIONS, apply, bulk, csvHref } from '../src/bulk.js';
  import { why } from '../src/words.js';

  let { api = null, picked = [], shown = [], place = () => '', onrow, onend, ondenied } = $props();
  let ask = $state(null); // the ACTIONS entry awaiting confirm
  let busy = $state(false);
  let notes = $state(false);
  let report = $state({ ok: '', bad: [] });
  const skip = $derived(ask ? picked.filter((e) => !apply(e, ask.value)) : []);
  const link = $derived(csvHref(shown, place, notes));
  const plural = (n, w) => `${n} ${w}${n === 1 ? '' : 's'}`;

  async function go() {
    const a = ask;
    busy = true;
    try {
      const r = await bulk(api, picked, a.value, onrow);
      const ok = r.saved.length ? `${plural(r.saved.length, 'event')} ${a.done}.` : 'Nothing saved.';
      const skips = r.skipped.length ? ` Skipped ${r.skipped.map((e) => e.title).join(', ')}: private events are never announced in bulk.` : '';
      report = { ok: ok + skips, bad: r.failed.map((f) => `${f.e.title}: ${why(f.err)}`) };
      onend?.(r);
    } catch (e) {
      report = { ok: '', bad: [why(e)] };
      if (e?.status === 403) ondenied?.(e);
    } finally {
      busy = false;
      ask = null;
    }
  }
</script>

<div class="card stack" data-bulk>
  <div class="row">
    <span class="note grow" data-picked>{picked.length ? `${plural(picked.length, 'event')} selected` : 'Tick events to change several at once.'}</span>
    {#each ACTIONS as a (a.value)}
      <li-button variant="secondary" data-act={`bulk-${a.value}`} disabled={busy || !picked.length} onclick={() => ((ask = a), (report = { ok: '', bad: [] }))}>{a.label}</li-button>
    {/each}
  </div>
  {#if ask}
    <div class="stack" role="group" aria-label={`${ask.label} selected events`} data-bulk-confirm>
      <p>{ask.label}: {plural(picked.length - skip.length, 'event')}. No mail is sent.</p>
      <ul class="titles" data-bulk-titles>
        {#each picked as e (e.id)}<li data-skip={skip.includes(e) ? '' : undefined}>{e.title}{skip.includes(e) ? ' (private, skipped)' : ''}</li>{/each}
      </ul>
      <div class="row">
        <li-button data-act="bulk-go" disabled={busy || skip.length === picked.length} onclick={go}>{ask.label} {plural(picked.length - skip.length, 'event')}</li-button>
        <li-button variant="secondary" data-act="bulk-cancel" disabled={busy} onclick={() => (ask = null)}>Back</li-button>
      </div>
    </div>
  {/if}
  <p class="note" role="status" data-bulk-done>{report.ok}</p>
  {#if report.bad.length}
    <ul class="err titles" role="alert" data-bulk-failed>{#each report.bad as b, i (i)}<li>{b}</li>{/each}</ul>
  {/if}
  <div class="row">
    <a class="dl" data-csv href={link} download="events.csv">Export CSV ({plural(shown.length, 'row')})</a>
    <li-switch label="Include private notes" data-notes checked={notes} onchange={(e) => (notes = e.detail.checked)}></li-switch>
  </div>
</div>

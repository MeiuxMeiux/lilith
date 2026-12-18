<svelte:options customElement={{ tag: 'li-admin-visits', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-visits: first-party visits, counted on the server. A range (li-segmented
  // presets, Custom = two li-date), totals + uniques with a hand-drawn SVG sparkline, top
  // pages, referrers, devices, a plain privacy note and the owner's forget action.
  import { kit } from '../../../kit/src/host.js';
  import { longLabel, today } from '../../../kit/src/dates.js';
  import { load } from '../src/api.js';
  import { KEEP, PRESETS, pick } from '../src/range.js';
  import { H, W, spark } from '../src/spark.js';
  import Rows from './Rows.svelte';
  import Forget from './Forget.svelte';
  import css from './visits.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp, now = today() } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let preset = $state('30');
  let from = $state('');
  let to = $state('');
  let data = $state(null);
  let error = $state('');
  let again = $state(0);
  const range = $derived(pick(preset, from, to, now));
  const line = $derived(data ? spark(data.summary, range) : null);
  const nf = new Intl.NumberFormat();
  const DEV = { phone: 'Phone', tablet: 'Tablet', desktop: 'Desktop', other: 'Other' };
  const ref = (h) => h || 'Direct or unknown';

  $effect(() => {
    if (!api) return;
    const r = range;
    void again;
    let live = true;
    load(api, r).then(
      (v) => live && ((data = v), (mode = 'ready')),
      (e) => live && (e?.status === 403 || e?.status === 401 ? (mode = 'denied') : ((mode = 'failed'), (error = e?.message || 'The request failed.'))),
    );
    return () => (live = false);
  });

  function choose(v) {
    if (v === 'custom' && !from) ({ from, to } = range);
    preset = v;
  }
</script>

<section class="stack" aria-labelledby="visits-h">
  <h2 id="visits-h">Visits</h2>
  {#if mode === 'denied'}
    <p class="note" data-mode="denied"><strong>No access.</strong> Visits are for the owner and admins.</p>
  {:else if mode === 'failed'}
    <p class="err" data-mode="failed">{error}</p>
  {:else}
    <div class="card stack" data-range>
      <li-segmented label="Range" data-field="preset" value={preset} options={PRESETS} onchange={(e) => choose(e.detail?.value ?? '30')}></li-segmented>
      {#if preset === 'custom'}
        <div class="row">
          <li-date label="From" data-field="from" value={range.from} max={now} onchange={(e) => (from = e.detail?.value ?? '')}></li-date>
          <li-date label="To" data-field="to" value={range.to} max={now} onchange={(e) => (to = e.detail?.value ?? '')}></li-date>
        </div>
        <p class="note">Up to {KEEP} days; older counts are not kept.</p>
      {/if}
      <p class="note" data-span>{longLabel(range.from)} to {longLabel(range.to)}</p>
    </div>
    {#if mode === 'loading' || !data}
      <p class="note">Loading visits.</p>
    {:else}
      <div class="card stack" data-totals>
        <div class="row stats">
          <p><span class="big" data-total>{nf.format(data.summary.total)}</span> <span class="note">visits</span></p>
          <p><span class="big" data-uniques>{nf.format(data.summary.uniques)}</span> <span class="note">unique visitors (counted per day)</span></p>
        </div>
        {#if data.summary.total === 0}
          <p class="note" data-empty>No visits in this range yet.</p>
        {:else}
          <svg class="spark" viewBox={`0 0 ${W} ${H}`} preserveAspectRatio="none" role="img" aria-label={`Visits per ${line.per === 1 ? 'day' : `${line.per} days`}, peak ${nf.format(line.top)}`}>
            <path class="t" d={line.total} vector-effect="non-scaling-stroke" />
            <path class="u" d={line.uniques} vector-effect="non-scaling-stroke" />
          </svg>
          <p class="note legend"><span class="key t">Visits</span> <span class="key u">Unique visitors</span>{line.per > 1 ? ` (each point is ${line.per} days)` : ''}</p>
        {/if}
        {#if data.summary.anonymous}<p class="note" data-anon>{nf.format(data.summary.anonymous)} of these asked not to be tracked: they count in the total only, not in pages, referrers or devices.</p>{/if}
      </div>
      <div class="grid">
        <Rows id="pages" title="Top pages" name="Page" rows={data.pages} total={data.summary.total} empty="No page visits in this range." />
        <Rows id="refs" title="Referrers" name="Came from" rows={data.referrers} total={data.summary.total} show={ref} empty="No referrers in this range." />
        <Rows id="devices" title="Devices" name="Device" rows={data.devices} total={data.summary.total} show={(d) => DEV[d] ?? d} empty="No devices in this range." />
      </div>
    {/if}
    <p class="note privacy" data-privacy>
      Visits are counted on this server. No cookies, no trackers and no third parties; no IP address, browser string or visitor id is stored. Visitors who send Do Not Track or Global Privacy Control are counted only in an anonymous total. Signed-in staff, previews and bots are not counted. Daily counts are kept for {KEEP} days.
    </p>
    <Forget {api} {stepUp} {now} ondone={() => again++} />
  {/if}
</section>

<script>
  // Tour stops: dates on the road and the venue zone for each. A stop makes its zone the
  // default for requests on those dates; Save availability writes them with the rest.
  import { stopText, stops, zoneWord } from '../src/tour.js';

  let { tour = $bindable([]), zones = [] } = $props();
  let from = $state('');
  let to = $state('');
  let zone = $state('');
  let err = $state('');
  const pick = $derived(zone || zones[0] || '');
  const opts = $derived(zones.map((z) => ({ value: z, label: zoneWord(z) })));
  const span = (s) => (s.from === s.to ? s.from : `${s.from} to ${s.to}`);
  function add() {
    err = '';
    if (!from) return (err = 'Pick the first day of the stop.');
    tour = stops(stopText([...tour, { from, to: to && to >= from ? to : from, zone: pick }]));
    [from, to] = ['', ''];
  }
</script>

<ul class="rows" data-tour>
  {#each tour as s (s.from)}
    <li class="card item" data-stop={s.from}>
      <span class="grow">{span(s)} · {zoneWord(s.zone)}</span>
      <li-button variant="secondary" data-act="unstop" onclick={() => (tour = tour.filter((x) => x !== s))}>Remove</li-button>
    </li>
  {:else}
    <li class="note">No tour stops. Requests use your own time zone.</li>
  {/each}
</ul>
{#if opts.length > 1}
  <li-segmented label="Venue time zone" data-field="stop-zone" value={pick} options={opts} onchange={(e) => (zone = e.detail.value)}></li-segmented>
{/if}
<div class="row">
  <li-date label="From" data-field="stop-from" value={from} onchange={(e) => (from = e.detail?.value ?? '')}></li-date>
  <li-date label="Until (optional)" data-field="stop-to" value={to} min={from} onchange={(e) => (to = e.detail?.value ?? '')}></li-date>
  <li-button variant="secondary" data-act="add-stop" onclick={add}>Add stop</li-button>
</div>
<p class="err" role="alert" data-stop-err>{err}</p>

<svelte:options customElement={{ tag: 'li-admin-runs', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-runs (DD-07): scheduled seated runs. Trips = a month of runs (li-date picks the
  // month), each row opens/closes, overrides seats and list price, moves (preview of affected
  // bookings, then notify-all) and lists its bookings (mark paid, refund). Pickup stops = the default stop
  // and its history (each trip can have its own, under its Stop tab). Settings = trip defaults. Cancel policy (li-runs-policy) and Prices (promos, coupons, add-ons) are A1-08. Templates = the
  // schedule editor (days, start, any block length, range, skips) with bulk edit of future runs.
  import { kit } from '../../../kit/src/host.js';
  import { today } from '../../../kit/src/dates.js';
  import Trips from './Trips.svelte';
  import Templates from './Templates.svelte';
  import css from './runs.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp, now = today() } = $props();
  let view = $state('trips');
  const VIEWS = [{ value: 'trips', label: 'Trips' }, { value: 'templates', label: 'Templates' }, { value: 'stops', label: 'Pickup stops' }, { value: 'settings', label: 'Settings' }, { value: 'policy', label: 'Cancel policy' }, { value: 'prices', label: 'Prices' }];
  // Stops, Settings, Prices and the policy are lazy chunks (the runs entry stays under its 16 kB budget).
  // Policy is li-runs-policy (its own element, passkey step-up to publish), so its loader marks it ready.
  const LAZY = { stops: () => import('./Stops.svelte'), settings: () => import('./Settings.svelte'),
    prices: () => import('./Prices.svelte'), policy: () => import('./Policy.svelte').then(() => ({ default: true })) };
  let lazy = $state({});
  const show = (v) => { view = v; if (LAZY[v] && !lazy[v]) LAZY[v]().then((m) => (lazy[v] = m.default)); };
  const View = $derived(lazy[view]);
</script>

<section class="panel scroll" aria-labelledby="rn-h">
  <h2 id="rn-h">Runs</h2>
  <li-segmented label="View" data-field="view" value={view} options={VIEWS} onchange={(e) => show(e.detail?.value ?? 'trips')}></li-segmented>
  {#if api}
    {#if view === 'templates'}
      <Templates {api} {now} />
    {:else if view === 'policy'}
      {#if View}<li-runs-policy class="sub" {api} {stepUp}></li-runs-policy>{/if}
    {:else if LAZY[view]}
      {#if View}<View {api} />{/if}
    {:else}
      <Trips {api} {stepUp} {now} onmake={() => show('templates')} />
    {/if}
  {/if}
</section>

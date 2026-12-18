<svelte:options customElement={{ tag: 'li-admin-crew', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-crew: the roster (tiers, certs as expiry chips: red expired, amber inside 30
  // days) and crew per run (assign with a role, unassign). The server decides who may work
  // a run; the panel greys out members whose cert ends by the run day and says why. Rules
  // (ratio, tiers, certificate kinds, roles) are the third view.
  import { kit } from '../../../kit/src/host.js';
  import { today } from '../../../kit/src/dates.js';
  import { load, why } from '../src/api.js';
  import Roster from './Roster.svelte';
  import Rules from './Rules.svelte';
  import Runs from './Runs.svelte';
  import css from './crew.css?inline';

  let { api = null, now = today() } = $props();
  let st = $state(null);
  let error = $state('');
  let view = $state('roster');
  const views = [
    { value: 'roster', label: 'Roster' },
    { value: 'runs', label: 'Runs' },
    { value: 'rules', label: 'Rules' },
  ];
  const reload = () => load(api).then((v) => ((st = v), (error = '')), (e) => (error = why(e)));

  $effect(() => {
    if (api) reload();
  });
</script>

<section class="stack" aria-labelledby="cr-h">
  <div class="head">
    <h2 id="cr-h" class="grow">Crew</h2>
    <li-segmented label="Show" data-field="view" options={views} value={view} onchange={(e) => (view = e.detail?.value ?? 'roster')}></li-segmented>
  </div>
  {#if error}
    <p class="err" data-error>{error}</p>
  {:else if !st}
    <p class="note">Loading the crew.</p>
  {:else if view === 'roster'}
    <Roster {api} {st} {now} onchanged={reload} />
  {:else if view === 'runs'}
    <Runs {api} {st} onchanged={reload} />
  {:else}
    <Rules {api} onchanged={reload} />
  {/if}
</section>

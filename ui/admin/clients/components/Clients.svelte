<svelte:options customElement={{ tag: 'li-admin-clients', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-clients: the private clients registry. Each client shows its plan, skin and
  // brand pack, keys slot, update channel and licence state; "Activity" opens its timeline
  // (every edit is kept). Names render as text and appear in this admin panel only.
  import { kit } from '../../../kit/src/host.js';
  import { activity, day, list, why } from '../src/api.js';
  import './Form.svelte';
  import css from './clients.css?inline';

  let { api = null } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let clients = $state([]);
  let channels = $state(['stable', 'beta']);
  let open = $state({}); // client_id -> its timeline
  let editing = $state(null); // null | 'new' | a client
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const say = (text, bad = false) => (status = { text, bad });
  const LICENCE = { none: 'No licence linked', active: 'Licence active', expired: 'Licence ended', revoked: 'Licence revoked' };
  const WORDS = { name: 'name', plan: 'plan', skin: 'skin', brand: 'brand pack', keys_slot: 'keys slot', channel: 'channel', licence: 'licence' };

  const load = async () => {
    try {
      ({ clients, channels } = await list(api));
      mode = 'ready';
    } catch (e) {
      mode = e?.status === 403 || e?.status === 401 ? 'denied' : 'failed';
      if (mode === 'failed') say(why(e), true);
    }
  };
  $effect(() => {
    if (api) load();
  });

  async function timeline(c) {
    busy = true;
    try {
      if (open[c.client_id]) delete open[c.client_id];
      else open[c.client_id] = await activity(api, c.client_id);
      say('');
    } catch (e) {
      say(why(e), true);
    }
    busy = false;
  }
  async function saved(e) {
    const was = editing;
    editing = null;
    delete open[e.detail?.id];
    await load();
    say(was === 'new' ? 'Client added.' : 'Changes saved. The earlier version stays in the activity list.');
  }
  const line = (a) => (a.action === 'created' ? 'Added' : `Changed ${a.changed.map((k) => WORDS[k] ?? k).join(', ') || 'nothing'}`);
</script>

<section class="stack" aria-labelledby="cl-h">
  <h2 id="cl-h">Clients</h2>
  {#if mode === 'denied'}
    <p class="note" data-mode="denied"><strong>No access.</strong> Your role cannot see clients.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading the clients.</p>
  {:else if mode === 'failed'}
    <div class="row"><li-button data-act="retry" variant="secondary" onclick={load}>Try again</li-button></div>
  {:else}
    {#if editing}
      <li-client-form {api} {channels} client={editing === 'new' ? null : editing} onsaved={saved} onclose={() => (editing = null)}></li-client-form>
    {:else}
      <div class="row"><li-button data-act="new" variant="primary" onclick={() => (editing = 'new')}>Add a client</li-button></div>
    {/if}
    {#each clients as c (c.client_id)}
      <div class="card stack" data-client={c.client_id} data-licence={c.licence_state}>
        <h3 class="label">{c.name}</h3>
        <p>{c.plan} plan{c.skin ? `, skin ${c.skin}` : ''}{c.brand ? `, brand pack ${c.brand}` : ''}. {c.channel === 'beta' ? 'Beta' : 'Stable'} updates.</p>
        <p class="note">
          {LICENCE[c.licence_state] ?? LICENCE.none}{c.licence ? ` (${c.licence})` : ''}.{c.keys_slot ? ` Keys slot ${c.keys_slot}.` : ''} Added {day(c.created_at)}{c.updated_at !== c.created_at ? `, changed ${day(c.updated_at)}` : ''}.
        </p>
        {#if open[c.client_id]}
          <ul class="stack" data-activity>
            {#each open[c.client_id] as a, i (i)}
              <li class="note">{day(a.at)}: {line(a)} by <code>{a.actor}</code></li>
            {/each}
          </ul>
        {/if}
        <div class="row">
          <li-button data-act="activity" variant="secondary" disabled={busy} onclick={() => timeline(c)}>{open[c.client_id] ? 'Hide activity' : 'Activity'}</li-button>
          <li-button data-act="edit" variant="secondary" disabled={busy || !!editing} onclick={() => (editing = c)}>Edit</li-button>
        </div>
      </div>
    {:else}
      <p class="note" data-empty>No clients yet. Add one to keep its plan, skin, channel and licence together.</p>
    {/each}
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>

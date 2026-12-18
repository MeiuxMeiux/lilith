<svelte:options customElement={{ tag: 'li-admin-licences', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-licences: every license key (plan, devices in use, end day, state), its
  // devices on demand, issue (the key is shown once), revoke after a second click, and
  // the public key an app embeds. Writes ask for a fresh passkey. Labels render as text.
  import { kit } from '../../../kit/src/host.js';
  import { day, leases, list, publicKey, revoke, state as stateOf, why } from '../src/api.js';
  import './Issue.svelte';
  import css from './licences.css?inline';

  const askStepUp = async () => (await document.querySelector('li-step-up')?.ask?.()) === true;
  let { api = null, stepUp = askStepUp, copy = undefined } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let keys = $state([]);
  let pub = $state('');
  let open = $state({}); // key_id -> its leases
  let asking = $state(''); // the key_id whose revoke waits for a second click
  let reason = $state('');
  let adding = $state(false);
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const say = (text, bad = false) => (status = { text, bad });
  const WORD = { active: 'Active', expired: 'Ended', revoked: 'Revoked' };

  const load = async () => {
    try {
      keys = await list(api);
      mode = 'ready';
      pub = await publicKey(api).catch(() => '');
    } catch (e) {
      mode = e?.status === 403 || e?.status === 401 ? 'denied' : 'failed';
      if (mode === 'failed') say(why(e), true);
    }
  };
  $effect(() => {
    if (api) load();
  });

  async function run(fn) {
    busy = true;
    try {
      say((await fn()) ?? '');
    } catch (e) {
      say(why(e), true);
    }
    busy = false;
  }
  const name = (k) => k.label || `${k.product} ${k.plan}`;
  const devices = (k) =>
    run(async () => {
      if (open[k.key_id]) delete open[k.key_id];
      else open[k.key_id] = await leases(api, k.key_id);
    });
  const stop = (k) =>
    run(async () => {
      await revoke(api, k.key_id, reason.trim(), stepUp);
      asking = '';
      await load();
      return `${name(k)} is revoked. Its devices stop when their current lease ends.`;
    });
</script>

<section class="stack" aria-labelledby="lic-h">
  <h2 id="lic-h">Licences</h2>
  {#if mode === 'denied'}
    <p class="note" data-mode="denied"><strong>No access.</strong> Your role cannot see licences.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading the licences.</p>
  {:else if mode === 'failed'}
    <div class="row"><li-button data-act="retry" variant="secondary" onclick={load}>Try again</li-button></div>
  {:else}
    {#if adding}
      <li-licence-issue {api} {stepUp} {copy} product={keys[0]?.product ?? ''} onissued={load} onclose={() => (adding = false)}></li-licence-issue>
    {:else}
      <div class="row"><li-button data-act="new" variant="primary" onclick={() => (adding = true)}>Issue a licence</li-button></div>
    {/if}
    {#each keys as k (k.key_id)}
      {@const st = stateOf(k)}
      <div class="card stack" data-licence={k.key_id} data-state={st}>
        <h3 class="label">{name(k)}</h3>
        <p>{k.product}, {k.plan} plan. {k.seats_used} of {k.seats} {k.seats === 1 ? 'device' : 'devices'} in use.</p>
        <p class="note">
          {WORD[st]}{st === 'revoked' ? ` on ${day(k.revoked_at)}${k.revoked_reason ? `: ${k.revoked_reason}` : ''}` : st === 'active' ? ` until ${day(k.expires)}` : ` on ${day(k.expires)}`}. Issued {day(k.created_at)}. Id <code>{k.key_id}</code>
        </p>
        {#if open[k.key_id]}
          <ul class="stack" data-devices>
            {#each open[k.key_id] as l, i (i)}
              <li class="note"><code>{l.device}</code> {l.live ? 'in use' : 'lapsed'}, lease ends {day(l.expires)}</li>
            {:else}
              <li class="note">No device has used this licence yet.</li>
            {/each}
          </ul>
        {/if}
        {#if asking === k.key_id}
          <li-input label="Reason (optional, private)" data-field="reason" value={reason} oninput={(e) => (reason = e.currentTarget.value ?? '')}></li-input>
          <p class="note">Revoking cannot be undone. Devices keep working until their current lease ends.</p>
        {/if}
        <div class="row">
          <li-button data-act="devices" variant="secondary" disabled={busy} onclick={() => devices(k)}>{open[k.key_id] ? 'Hide devices' : 'Show devices'}</li-button>
          {#if asking === k.key_id}
            <li-button data-act="confirm" variant="danger" disabled={busy} onclick={() => stop(k)}>Revoke for good</li-button>
            <li-button data-act="keep" variant="secondary" disabled={busy} onclick={() => (asking = '')}>Keep it</li-button>
          {:else if st !== 'revoked'}
            <li-button data-act="revoke" variant="secondary" disabled={busy} onclick={() => ((asking = k.key_id), (reason = ''))}>Revoke</li-button>
          {/if}
        </div>
      </div>
    {:else}
      <p class="note" data-empty>No licences yet. Issue one to give a customer a key.</p>
    {/each}
    {#if pub}
      <div class="card stack" data-public>
        <h3>Public key</h3>
        <p class="note">Build this into your app. It checks a licence offline and is safe to share.</p>
        <p><code>{pub}</code></p>
      </div>
    {/if}
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>

<svelte:options customElement={{ tag: 'li-admin-notify', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-notify: /admin/me/notifications. One li-switch per kind the server offers me
  // (it owns the role defaults); a locked kind shows a disabled switch and says why. The
  // daily digest time is an li-time (24 h, the site's zone shown as text). Server wins:
  // a refused change snaps the switch back. li-* controls only.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { load, setDigest, setKind, why } from '../src/api.js';
  import css from './notify.css?inline';

  let { api = null } = $props();
  let st = $state(null);
  let mode = $state('loading'); // loading | ready | failed
  let busy = $state('');
  let time = $state('');
  let result = $state({ text: '', bad: false });
  let msg = $state(null);
  const digestOn = $derived(st?.kinds.some((k) => k.kind === 'digest.daily' && k.on) ?? false);

  $effect(() => {
    if (!api) return;
    load(api).then(
      (v) => ((st = v), (time = v.digest?.time ?? ''), (mode = 'ready')),
      (e) => ((mode = 'failed'), (result = { text: why(e), bad: true })),
    );
  });

  async function say(text, bad = false) {
    result = { text, bad };
    await tick();
    msg?.focus();
  }

  async function flip(k, on) {
    busy = k.kind;
    try {
      const now = await setKind(api, k.kind, on);
      st.kinds = st.kinds.map((r) => (r.kind === k.kind ? { ...r, on: now } : r));
      await say(`${k.label}: ${now ? 'on' : 'off'}.`);
    } catch (e) {
      st.kinds = st.kinds.map((r) => (r.kind === k.kind ? { ...r } : r)); // re-render: snap back
      await say(why(e), true);
    }
    busy = '';
  }

  async function saveTime() {
    busy = 'digest';
    try {
      st.digest = await setDigest(api, time);
      await say(`Daily digest at ${st.digest.time}.`);
    } catch (e) {
      await say(why(e), true);
    }
    busy = '';
  }
</script>

<section class="stack" aria-labelledby="nt-h">
  <h2 id="nt-h">My notifications</h2>
  {#if mode === 'loading'}
    <p class="note">Loading your notifications.</p>
  {:else if mode === 'ready'}
    <p class="note">Email only for now. Turning one off affects only you.</p>
    <ul class="rows card" data-kinds>
      {#each st.kinds as k (k.kind)}
        <li class="kind" data-kind={k.kind} data-locked={k.locked}>
          <span class="text">
            <span class="name">{k.label}</span>
            {#if k.hint}<span class="note">{k.hint}</span>{/if}
            {#if k.locked}<span class="note lock" data-why>Locked: {k.why || 'this one stays on for now.'}</span>{/if}
          </span>
          <li-switch label={`${k.label}${k.locked ? ' (locked)' : ''}`} checked={k.on} disabled={k.locked || busy === k.kind} onchange={(e) => flip(k, e.detail?.checked === true)}></li-switch>
        </li>
      {/each}
    </ul>
    {#if st.digest}
      <div class="card stack" data-digest>
        <h3>Daily digest time</h3>
        <div class="row">
          <li-time label="Send at" data-field="digest" value={time} step={15} tz={st.digest.tz} disabled={!digestOn} onchange={(e) => (time = e.detail?.value ?? '')}></li-time>
          <li-button variant="secondary" data-act="digest" disabled={!digestOn || busy === 'digest' || time === st.digest.time} onclick={saveTime}>Save time</li-button>
        </div>
        {#if !digestOn}<p class="note" data-digest-off>Turn the daily digest on to pick its time.</p>{/if}
      </div>
    {/if}
  {/if}
  <p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-result>{result.text}</p>
</section>

<svelte:options customElement={{ tag: 'li-admin-hearth', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-hearth: the Hearth first-run wizard (HEARTH-03), the shell's /admin/hearth mode.
  // The tray opens /admin/hearth#<wizard token>; the token is read once, wiped from the
  // address bar and sent only as a header to the HEARTH-02 gate (steps 0 and 3). From step
  // 4 on the owner is signed in and the existing plugins, keys and backups panels run with
  // the shell client `api`. Kit controls only; nothing goes outbound from this page.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { load as loadPanel } from '../../shell/src/panels.js';
  import { PICKS, PLACES, STEPS, hearth, start, tokenFromHash } from '../src/api.js';
  import css from './hearth.css?inline';

  let { api = null, gate = null, load = loadPanel, creds = undefined } = $props();
  const me = $host();
  const token = tokenFromHash(location.hash);
  if (location.hash) history.replaceState(null, '', location.pathname);
  const g = $derived(gate ?? hearth(token));
  const PANELS = { 4: 'li-admin-plugins', 5: 'li-admin-keys', 6: 'li-backups' };
  let at = $state(0);
  let rows = $state([]);
  let ready = $state(false);
  let busy = $state(false);
  let err = $state('');
  const said = $derived(err || (token || gate ? '' : 'Open Setup from the Lilith tray icon to start.'));
  let pick = $state('website');
  let place = $state('local');
  let slot = $state();
  let started = $state('');
  const picked = $derived(PICKS.find((p) => p.id === pick) ?? PICKS[0]);

  async function check() {
    if (busy || !(token || gate)) return;
    busy = true;
    err = '';
    try {
      ({ rows, ok: ready } = await g.doctor());
    } catch (e) {
      err = e?.message || 'Something went wrong. Try again.';
    } finally {
      busy = false;
    }
  }
  check();

  // After the owner key: apply the picked starter once (HEARTH-04), then step 4.
  async function owned() {
    if (!started && api) started = await start(api, pick);
    go(4);
  }

  async function go(n) {
    at = n;
    err = '';
    await tick();
    me.shadowRoot.querySelector('h1')?.focus();
  }

  // Steps 4-6: mount the existing panel, handed the shell client.
  $effect(() => {
    const tag = PANELS[at];
    if (!slot || !tag) return;
    let live = true;
    load(tag).then(
      () => {
        if (!live || !customElements.get(tag)) return;
        const el = document.createElement(tag);
        el.api = api;
        slot.replaceChildren(el);
      },
      (e) => live && (err = e?.message || 'This part failed to load. Use Next and set it up later in the admin.'),
    );
    return () => (live = false);
  });
</script>

<main class="wiz" aria-labelledby="t">
  <ol class="steps" aria-label="Setup steps">
    {#each STEPS as s, i (i)}<li aria-current={i === at ? 'step' : undefined}>{i + 1}. {s}</li>{/each}
  </ol>
  {#if at === 0}
    <h1 id="t" tabindex="-1">Checking this computer</h1>
    <ul class="rows" aria-label="Checks">
      {#each rows as r (r.id)}
        <li class="card" class:fail={r.status === 'fail'} data-check={r.id}>
          <span class="word">{r.word}</span><span>{r.detail}</span>{#if r.fix}<span class="note">{r.fix}</span>{/if}
        </li>
      {/each}
    </ul>
    <div class="nav">
      <li-button variant="secondary" disabled={busy} onclick={check}>{busy ? 'Checking' : 'Try again'}</li-button>
      <li-button disabled={!ready || busy} onclick={() => go(1)}>Next</li-button>
    </div>
  {:else if at === 1}
    <h1 id="t" tabindex="-1">What are you launching?</h1>
    <li-radio-group label="What are you launching?" value={pick} onchange={(e) => (pick = e.detail?.value || pick)}>
      {#each PICKS as p (p.id)}<li-radio value={p.id} label={`${p.label}: ${p.note}`}></li-radio>{/each}
    </li-radio-group>
    <p class="note">{`Right after your owner key this switches on ${picked.plugins.join(', ')} and adds a few sample pages. Nothing is ever switched off.`}</p>
    <div class="nav"><li-button variant="secondary" onclick={() => go(0)}>Back</li-button><li-button onclick={() => go(2)}>Next</li-button></div>
  {:else if at === 2}
    <h1 id="t" tabindex="-1">Where will people reach it?</h1>
    <li-radio-group label="Where will people reach it?" value={place} onchange={(e) => (place = e.detail?.value || place)}>
      {#each PLACES as p (p.id)}<li-radio value={p.id} disabled={!p.ready} label={`${p.label}: ${p.note}`}></li-radio>{/each}
    </li-radio-group>
    <p>Your address: <span class="addr">{location.origin}</span></p>
    <div class="nav"><li-button variant="secondary" onclick={() => go(1)}>Back</li-button><li-button onclick={() => go(3)}>Next</li-button></div>
  {:else if at === 3}
    <li-hearth-owner {api} gate={g} {creds} ondone={owned}></li-hearth-owner>
  {:else if at < 7}
    <h1 id="t" tabindex="-1">{['Turn things on', 'Your keys (optional)', 'Backups'][at - 4]}</h1>
    <p class="note">{[
      `${started} Paid things stay at a $0 cap.`,
      'Add a mail or storage key now, or skip: you can add keys later in the admin. Only the last four characters are ever shown.',
      'Run one backup now to prove it works, or set it up later in the admin.',
    ][at - 4]}</p>
    <div class="embed" bind:this={slot}></div>
    <div class="nav"><span></span><li-button onclick={() => go(at + 1)}>{at === 5 ? 'Next (skip is fine)' : 'Next'}</li-button></div>
  {:else}
    <h1 id="t" tabindex="-1">Your site is live</h1>
    <p>Address: <span class="addr">{location.origin}</span></p>
    <p class="note">The site runs while this computer is on and Lilith runs in the tray. Pause or quit from the tray icon.</p>
    <div class="row"><li-button onclick={() => location.assign('/admin/')}>Open my admin</li-button><li-button variant="secondary" onclick={() => location.assign('/')}>Open my site</li-button></div>
  {/if}
  <p class="err" role="alert">{said}</p>
</main>

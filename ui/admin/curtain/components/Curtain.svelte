<svelte:options customElement={{ tag: 'li-admin-curtain', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-curtain: coming-soon mode. The switch (inline confirm both ways) and the
  // preview links (Links: create, show once, grouped by state, revoke, make a new one).
  // Labels render as text. The shell's client `.api` adds the CSRF header.
  import { kit } from '../../../kit/src/host.js';
  import { flip, overview, why } from '../src/api.js';
  import Confirm from './Confirm.svelte';
  import Links from './Links.svelte';
  import css from './curtain.css?inline';

  let { api = null, now = () => Date.now(), origin = globalThis.location?.origin ?? '' } = $props();
  let mode = $state('loading'); // loading | ready | denied | failed
  let on = $state(false);
  let teaser = $state('');
  let links = $state([]);
  let ask = $state(false);
  let busy = $state(false);
  let status = $state({ text: '', bad: false });

  const say = (text, bad = false) => (status = { text, bad });
  const fail = (e) => (e?.status === 403 ? (mode = 'denied') : say(why(e), true));

  $effect(() => {
    if (!api) return;
    overview(api).then(
      (v) => ((on = v.on), (teaser = v.teaser), (links = v.links), (mode = 'ready')),
      (e) => (e?.status === 403 ? (mode = 'denied') : ((mode = 'failed'), say(why(e), true))),
    );
  });

  async function doFlip() {
    busy = true;
    try {
      on = await flip(api, !on);
      say(on ? 'Coming-soon mode is on.' : 'The site is public again.');
    } catch (e) {
      fail(e);
    }
    busy = false;
    ask = false;
  }
</script>

<section class="stack" aria-labelledby="curtain-h">
  <h2 id="curtain-h">Curtain</h2>
  {#if mode === 'denied'}
    <p class="note" data-mode="denied"><strong>No access.</strong> Only the owner can change the curtain.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading the curtain.</p>
  {:else if mode === 'ready'}
    <div class="card stack">
      <p data-state={on ? 'on' : 'off'}>{#if on}<strong>Coming-soon mode is on.</strong> Visitors see only the teaser page ({teaser}); signed-in staff and preview links see the real site.{:else}<strong>The site is public.</strong> Everyone sees the real site.{/if}</p>
      {#if ask}
        <Confirm text={on ? 'Open the site to everyone? The teaser page stops showing.' : 'Hide the site behind the teaser page? Visitors without a preview link see only the teaser.'}
          verb={on ? 'Go public' : 'Turn on'} go={doFlip} danger={!on} {busy} oncancel={() => (ask = false)} />
      {:else}
        <div class="row"><li-button data-act="flip" variant={on ? 'primary' : 'secondary'} onclick={() => (ask = true)}>{on ? 'Go public' : 'Turn on coming-soon'}</li-button></div>
      {/if}
    </div>
    <Links {api} {now} {origin} bind:links {say} {fail} />
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>

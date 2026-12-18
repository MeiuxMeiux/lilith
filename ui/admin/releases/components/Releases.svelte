<svelte:options customElement={{ tag: 'li-releases', shadow: 'open', extend: kit(css) }} />

<script>
  // li-releases: the releases admin panel (BETA-REL-01c). Lists every channel's manifests
  // (version, per-target size + sha256), the current pointer and the rollback log; publishes
  // from the server inbox, points a channel back, rolls back, mints and revokes beta codes.
  // Writes go through the shell's `.api` (CSRF header; a 401 StepUp opens the passkey prompt
  // and retries once). A minted code is shown once in memory and never stored. The nav shows
  // this panel only while the plugin is on and the role holds releases.manage; the server
  // is still the gate on every call.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { load, why } from '../src/api.js';
  import Channel from './Channel.svelte';
  import Codes from './Codes.svelte';
  import Publish from './Publish.svelte';
  import css from './releases.css?inline';

  let { api = null } = $props();
  let st = $state(null);
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);

  const refresh = async () => (st = await load(api));

  async function say(text, bad = false) {
    result = { text, bad };
    await tick();
    msg?.focus();
  }

  /** Run one write: `go` returns the success line; any refusal is said in plain words. */
  async function run(go) {
    busy = true;
    let ok = false;
    try {
      const text = await go();
      ok = true;
      await refresh();
      await say(text);
    } catch (e) {
      await say(why(e), true);
    }
    busy = false;
    return ok;
  }

  $effect(() => {
    if (api) refresh().catch((e) => say(why(e), true));
  });
</script>

<section class="stack" aria-labelledby="rl-h" data-releases>
  <h2 id="rl-h">Releases</h2>
  <p class="note">The database manifest is the truth. Rolling back moves the pointer; nothing is deleted.</p>
  {#if st}
    {#each st.channels as ch (ch.name)}
      <Channel {api} {ch} {busy} {run} />
    {/each}
    <Publish {api} {busy} {run} channels={st.channels.map((c) => c.name)} />
    <Codes {api} {busy} {run} codes={st.codes} />
  {/if}
  <p class={result.bad ? 'err' : 'note'} tabindex="-1" role="status" aria-live="polite" bind:this={msg} data-result>{result.text}</p>
</section>

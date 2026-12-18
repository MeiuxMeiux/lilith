<svelte:options customElement={{ tag: 'li-admin-onboarding', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-onboarding: the first-run checklist on Home. The steps come from the product's
  // data; the server ticks each from live state (nothing is ticked by hand here). Open
  // jumps to the step's panel; Hide dismisses the list for good (the server keeps it).
  // Hidden once dismissed; one line once every step is done. li-* controls only.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { dismiss, hashFor, steps, why } from '../src/api.js';
  import css from './onboarding.css?inline';

  let { api = null } = $props();
  let st = $state(null);
  let busy = $state(false);
  let result = $state({ text: '', bad: false });
  let msg = $state(null);

  const done = $derived(st ? st.steps.filter((s) => s.done).length : 0);
  const total = $derived(st?.steps.length ?? 0);
  const load = async () => (st = await steps(api));

  async function say(text, bad = false) {
    result = { text, bad };
    await tick();
    msg?.focus();
  }

  async function onHide() {
    busy = true;
    try {
      if (await dismiss(api)) st = { ...st, dismissed: true };
    } catch (e) {
      await say(why(e), true);
    }
    busy = false;
  }

  const open = (s) => (location.hash = hashFor(s.panel));

  $effect(() => {
    if (api) load().catch((e) => say(why(e), true));
  });
</script>

{#if st && !st.dismissed && total}
  <section class="stack" aria-labelledby="ob-h" data-onboarding>
    <div class="head">
      <h2 id="ob-h" class="grow">Getting started</h2>
      <span class="note" data-count>{done} of {total} done</span>
      <li-button variant="ghost" data-act="hide" disabled={busy} onclick={onHide}>Hide</li-button>
    </div>
    <div class="bar" aria-hidden="true"><span style:inline-size="{(done / total) * 100}%"></span></div>
    {#if done === total}
      <p class="note" data-all>All set. Every step is done.</p>
    {/if}
    <ol class="rows" data-steps>
      {#each st.steps as s (s.id)}
        <li class="step" class:done={s.done} data-step={s.id} data-done={s.done}>
          <span class="mark" aria-hidden="true">{s.done ? '✓' : ''}</span>
          <span class="text">
            <span class="name">{s.label}<span class="sr">{s.done ? ' (done)' : ''}</span></span>
            {#if s.hint}<span class="note">{s.hint}</span>{/if}
          </span>
          {#if s.panel && !s.done}
            <li-button variant="secondary" data-act="open" onclick={() => open(s)}>Open</li-button>
          {/if}
        </li>
      {/each}
    </ol>
  </section>
{/if}
<p class={result.bad ? 'err' : 'note'} role="status" tabindex="-1" bind:this={msg} data-result>{result.text}</p>

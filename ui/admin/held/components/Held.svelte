<svelte:options customElement={{ tag: 'li-admin-held', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-held: Anansi's held inbox. Open rows oldest first: reason, how long held and
  // the submitted fields as plain text (never HTML). Release replays the form once,
  // Discard only marks it; each asks an inline li-button confirm first. The shell's
  // client `.api` adds the CSRF header. A decided row leaves the list; nothing is deleted.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { age, decide, list, why } from '../src/api.js';
  import css from './held.css?inline';

  let { api = null, now = () => Date.now() } = $props();
  let rows = $state([]);
  let mode = $state('loading'); // loading | ready | denied | failed
  let ask = $state(null); // { id, act }
  let busy = $state('');
  let status = $state({ text: '', bad: false });
  let root = $state();

  const VERB = { release: 'Release', discard: 'Discard' };
  const SAY = {
    release: 'Release this submission? Its form runs once, as if it had passed the check.',
    discard: 'Discard this submission? It stays on record, marked discarded, and never runs.',
  };
  const DONE = { release: 'Released.', discard: 'Discarded.' };
  const GONE = new Set([404, 409, 502]);

  $effect(() => {
    if (!api) return;
    list(api).then(
      (r) => ((rows = r), (mode = 'ready')),
      (e) => (e?.status === 403 ? (mode = 'denied') : ((mode = 'failed'), (status = { text: why(e), bad: true }))),
    );
  });

  async function open(id, act) {
    ask = { id, act };
    await tick();
    root?.querySelector(`[data-row="${CSS.escape(id)}"] li-button[data-act="confirm"]`)?.focus();
  }

  async function cancel(id) {
    ask = null;
    await tick();
    root?.querySelector(`[data-row="${CSS.escape(id)}"] li-button[data-act="release"]`)?.focus();
  }

  async function go(id, act) {
    busy = id;
    try {
      await decide(api, id, act);
      rows = rows.filter((r) => r.id !== id);
      status = { text: DONE[act], bad: false };
    } catch (e) {
      if (e?.status === 403) mode = 'denied';
      if (GONE.has(e?.status)) rows = rows.filter((r) => r.id !== id);
      status = { text: why(e), bad: true };
    }
    busy = '';
    ask = null;
  }
</script>

<section class="stack" aria-labelledby="held-h" bind:this={root}>
  <h2 id="held-h">Held inbox</h2>
  {#if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot review held submissions.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading held submissions.</p>
  {:else if mode === 'ready' && !rows.length}
    <p class="note" data-state="empty">Nothing is held. Submissions the bot check doubts wait here for a person.</p>
  {:else if rows.length}
    <ul class="rows" aria-label="Held submissions, oldest first">
      {#each rows as r (r.id)}
        <li class="card stack" data-row={r.id}>
          <p class="head"><strong class="reason">{r.reason || r.verdict || 'held'}</strong><span class="note">{' '}held {age(r.held_ms, now())}, {r.route}</span></p>
          {#if r.fields.length}
            <dl class="fields">
              {#each r.fields as [k, v], i (i)}
                <dt>{k}</dt>
                <dd>{v}</dd>
              {/each}
            </dl>
          {:else}
            <p class="note">No form fields.</p>
          {/if}
          {#if ask?.id === r.id}
            <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Esc cancels the inline confirm) -->
            <div class="confirm stack" role="group" aria-label={`${VERB[ask.act]} confirmation`} onkeydown={(e) => e.key === 'Escape' && cancel(r.id)}>
              <p>{SAY[ask.act]}</p>
              <div class="row">
                <li-button data-act="confirm" variant={ask.act === 'discard' ? 'danger' : 'primary'} disabled={busy === r.id} onclick={() => go(r.id, ask.act)}>{VERB[ask.act]}</li-button>
                <li-button data-act="cancel" variant="secondary" onclick={() => cancel(r.id)}>Cancel</li-button>
              </div>
            </div>
          {:else}
            <div class="row">
              <li-button data-act="release" onclick={() => open(r.id, 'release')}>Release</li-button>
              <li-button data-act="discard" variant="secondary" onclick={() => open(r.id, 'discard')}>Discard</li-button>
            </div>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>

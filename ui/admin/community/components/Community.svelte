<svelte:options customElement={{ tag: 'li-admin-community', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-community: the community moderation panel over W4-04d's API. Queue entries
  // (excerpt as text, held/flags/reasons, author) with Approve / Hide, member sanctions,
  // and the hold rules (shown only to community.rules holders). Every action asks for a
  // reason in an inline confirm. 401 -> sign-in prompt, 403 -> read-only, 422 -> inline.
  import { kit } from '../../../kit/src/host.js';
  import { loadRules, queue, why } from '../src/api.js';
  import Item from './Item.svelte';
  import Members from './Members.svelte';
  import Rules from './Rules.svelte';
  import css from './community.css?inline';

  let { api = null } = $props();
  let mode = $state('loading'); // loading | ready | signin | denied | off | failed
  let items = $state([]);
  let rules = $state(null);
  let readonly = $state(false);
  let member = $state('');
  let status = $state({ text: '', bad: false });

  /** Map a failure onto the panel; the return is the inline message for the caller. */
  function trouble(e) {
    if (e?.kind === 'sign_in') mode = 'signin';
    else if (e?.status === 403 && e?.kind === 'http') readonly = true;
    if (e?.status !== 422) status = { text: why(e), bad: true };
    return why(e);
  }

  async function run(call) {
    try {
      await call();
      status = { text: '', bad: false };
      return '';
    } catch (e) {
      return trouble(e);
    }
  }

  async function refresh() {
    try {
      items = await queue(api);
      mode = 'ready';
    } catch (e) {
      if (e?.kind === 'sign_in') mode = 'signin';
      else if (e?.status === 403) mode = 'denied';
      else if (e?.status === 404) mode = 'off';
      else ((mode = 'failed'), (status = { text: why(e), bad: true }));
      return;
    }
    rules = await loadRules(api).catch(() => null);
  }

  $effect(() => {
    if (api) refresh();
  });

  function done(id, act) {
    items = items.filter((i) => i.id !== id);
    status = { text: act === 'approve' ? 'Approved: the comment is public.' : 'Hidden: the comment stays, its text is withheld.', bad: false };
  }
</script>

<section class="stack" aria-labelledby="community-h">
  <h2 id="community-h">Community</h2>
  {#if mode === 'signin'}
    <div class="card stack" data-state="signin">
      <p><strong>Signed out.</strong> Your session has ended. Sign in again to keep moderating.</p>
      <div class="row"><li-button data-act="signin" variant="primary" onclick={() => location.reload()}>Sign in</li-button></div>
    </div>
  {:else if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot moderate the community.</p>
  {:else if mode === 'off'}
    <p class="note" data-state="off">Community is off. Enable it under Plugins to moderate comments.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading the moderation queue.</p>
  {:else if mode === 'ready'}
    {#if readonly}
      <p class="card note" data-state="readonly" role="note"><strong>Read-only.</strong> Your role can no longer moderate; actions are off. Reload after your access changes.</p>
    {/if}
    <div class="stack" data-part="queue">
      <div class="row spread">
        <h3>Queue</h3>
        <li-button data-act="refresh" variant="secondary" onclick={refresh}>Refresh</li-button>
      </div>
      {#if items.length === 0}
        <p class="note" data-state="empty">Nothing waiting. Held and flagged comments show up here.</p>
      {:else}
        <ul class="list stack">
          {#each items as it (it.id)}
            <Item {it} {api} {run} {readonly} ondone={done} onmember={(a) => (member = a)} />
          {/each}
        </ul>
      {/if}
    </div>
    <Members {api} {run} {member} {readonly} />
    {#if rules && !readonly}
      <Rules {api} {run} value={rules} />
    {/if}
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>

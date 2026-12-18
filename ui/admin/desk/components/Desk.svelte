<svelte:options customElement={{ tag: 'li-admin-desk', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-desk: the editorial desk over the /p/desk/* API. Story list by status (chips,
  // assignee, lock holder) with a pitch form; a story view with edit, the flow moves the
  // caller may make, the publish checklist, the review lock and draft links. Every write
  // carries CSRF (shell client). 401 -> sign-in prompt, 403 -> notice, 409 -> inline.
  import { kit } from '../../../kit/src/host.js';
  import { list, whoami, why } from '../src/api.js';
  import Stories from './Stories.svelte';
  import Story from './Story.svelte';
  import css from './desk.css?inline';

  let { api = null } = $props();
  let mode = $state('loading'); // loading | ready | signin | denied | off | failed
  let who = $state({ me: '', perms: null });
  let filter = $state('pending');
  let items = $state([]);
  let open = $state('');
  let status = $state({ text: '', bad: false });

  /** Run a call; '' on success, else the inline message (sign-in flips the whole panel). */
  async function run(call) {
    try {
      await call();
      return '';
    } catch (e) {
      if (e?.kind === 'sign_in') mode = 'signin';
      return why(e);
    }
  }

  async function refresh() {
    try {
      items = await list(api, filter);
      mode = 'ready';
    } catch (e) {
      if (e?.kind === 'sign_in') mode = 'signin';
      else if (e?.status === 403) mode = 'denied';
      else if (e?.status === 404) mode = 'off';
      else ((mode = 'failed'), (status = { text: why(e), bad: true }));
    }
  }

  $effect(() => {
    if (!api) return;
    whoami(api).then((w) => (who = w));
    refresh();
  });

  function pick(s) {
    filter = s;
    refresh();
  }

  function pitched(s) {
    status = { text: `Pitched: "${s.headline}" waits for an editor to accept it.`, bad: false };
    if (filter === 'pitch') refresh();
  }

  function back(note = '') {
    open = '';
    status = { text: note, bad: false };
    refresh();
  }
</script>

<section class="stack" aria-labelledby="desk-h">
  <h2 id="desk-h">Desk</h2>
  {#if mode === 'signin'}
    <div class="card stack" data-state="signin">
      <p><strong>Signed out.</strong> Your session has ended. Sign in again to keep working on stories.</p>
      <div class="row"><li-button data-act="signin" variant="primary" onclick={() => location.reload()}>Sign in</li-button></div>
    </div>
  {:else if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot view the desk.</p>
  {:else if mode === 'off'}
    <p class="note" data-state="off">The desk is off. Enable it under Plugins to file and review stories.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading stories.</p>
  {:else if mode === 'ready' && open}
    <Story {api} {run} {who} id={open} onback={back} />
  {:else if mode === 'ready'}
    <Stories {api} {run} {who} {filter} {items} onpick={pick} onopen={(id) => ((open = id), (status = { text: '', bad: false }))}
      onrefresh={refresh} onpitched={pitched} />
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>

<svelte:options customElement={{ tag: 'li-account-sessions', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-sessions: live sessions, newest first. Revoke is immediate server-side
  // (the next request with that token 401s). No token material is ever shown.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { reason, when } from '../src/account.js';

  let { acct = null } = $props();
  let rows = $state([]);
  let err = $state('');
  let ok = $state('');

  async function load() {
    try {
      rows = await acct.sessions();
    } catch (e) {
      err = reason(e, 'list');
    }
  }
  $effect(() => void (acct && load()));

  async function revoke(s) {
    err = ok = '';
    try {
      await acct.revoke(s.id);
      ok = `Signed out "${s.label}".`;
      await load();
    } catch (e) {
      err = reason(e, 'revoke');
    }
  }
</script>

<section aria-labelledby="h">
  <h2 id="h">Sessions</h2>
  <ul aria-label="Signed-in sessions">
    {#each rows as s (s.id)}
      <li class="row">
        <span class="grow">{s.label}{#if s.current}{' (this browser)'}{/if}<span class="meta">Signed in {when(s.created_ms)}, last seen {when(s.last_seen_ms)}</span></span>
        <li-button variant="danger" onclick={() => revoke(s)}>Sign out<span class="vh">{` ${s.label}`}</span></li-button>
      </li>
    {:else}
      <li class="note">No other sessions.</li>
    {/each}
  </ul>
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  {#if ok}<p class="ok" role="status">{ok}</p>{/if}
</section>

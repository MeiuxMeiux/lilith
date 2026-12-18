<svelte:options customElement={{ tag: 'li-account-owners', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-owners: co-owners and the 24 h owner-removal notice (owners only). A
  // pending removal shows as an alert the target and its starter can cancel; starting one
  // asks once, and the shell asks for a passkey. Once due, the starter finishes it.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { when } from '../src/account.js';
  import { OWNER, ownerReason, owners } from '../src/owner.js';

  let { acct = null, api = null } = $props();
  const own = $derived(api ? owners(api) : null);
  let me = $state({});
  let list = $state([]);
  let pending = $state({});
  let asking = $state('');
  let err = $state('');
  let ok = $state('');
  const name = (id) => list.find((u) => u.id === id)?.name ?? 'Another owner';

  async function load() {
    try {
      const v = await acct.people();
      me = v.me;
      list = me.role === OWNER ? v.users.filter((u) => u.role === OWNER) : [];
      const got = await Promise.all(list.map((u) => own.removal(u.id).catch(() => null)));
      pending = Object.fromEntries(list.map((u, i) => [u.id, got[i]]));
    } catch (e) {
      err = ownerReason(e, 'list');
    }
  }
  $effect(() => void (acct && own && load()));

  async function act(kind, u) {
    err = ok = '';
    try {
      if (kind === 'cancel') await own.cancel(u.id);
      else await own.start(u.id, pending[u.id]?.to_role ?? 'admin');
      ok = kind === 'cancel' ? 'Removal cancelled.' : pending[u.id] ? `${u.name} is no longer an owner.` : 'Notice started.';
      asking = '';
    } catch (e) {
      err = ownerReason(e, kind);
    }
    await load();
  }
</script>

{#if list.length}
  <section aria-labelledby="h">
    <h2 id="h">Owners</h2>
    <p class="note">Removing an owner takes a 24 hour notice that they can see and cancel.</p>
    <ul aria-label="Owners">
      {#each list as u (u.id)}
        {@const p = pending[u.id]}
        <li class="row">
          {#if p}
            <span class="grow warn" role="alert" data-removal={u.id}>
              {#if u.id === me.id}{name(p.by)} started removing you as owner. You become {p.to_role} on {when(p.due_ms)}.
              {:else}{u.name} stops being an owner on {when(p.due_ms)}, then is {p.to_role}.{/if}
            </span>
            <span class="actions">
              {#if u.id === me.id || p.by === me.id}<li-button variant="secondary" onclick={() => act('cancel', u)}>Cancel removal</li-button>{/if}
              {#if u.id !== me.id && p.by === me.id && p.due_ms <= Date.now()}<li-button onclick={() => act('start', u)}>Finish removal</li-button>{/if}
            </span>
          {:else}
            <span class="grow">{u.name}{#if u.id === me.id}<span class="meta">you</span>{/if}</span>
            {#if u.id !== me.id && asking === u.id}
              <span class="note">{u.name} becomes admin after 24 hours unless they cancel.</span>
              <span class="actions">
                <li-button onclick={() => act('start', u)}>Start the 24 hour notice</li-button>
                <li-button variant="ghost" onclick={() => (asking = '')}>Keep</li-button>
              </span>
            {:else if u.id !== me.id}
              <li-button variant="ghost" onclick={() => (asking = u.id)}>Remove {u.name} as owner</li-button>
            {/if}
          {/if}
        </li>
      {/each}
    </ul>
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#if ok}<p class="ok" role="status">{ok}</p>{/if}
  </section>
{/if}

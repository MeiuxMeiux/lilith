<svelte:options customElement={{ tag: 'li-account-roles', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-roles: people and their roles. The picker offers only roles within the
  // actor's own permissions (never owner); owners are listed first. The server re-checks
  // every change live; removing an owner is the notice in li-account-owners. Removing a
  // helper (users.manage, after a confirm and a passkey step-up) signs them out at once.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { assignable, reason } from '../src/account.js';
  import { ownersFirst } from '../src/owner.js';

  let { acct = null } = $props();
  let me = $state({});
  let roles = $state([]);
  let users = $state([]);
  let err = $state('');
  let ok = $state('');
  let asking = $state('');
  const offer = $derived(assignable(roles, me));
  const canAssign = (u) => u.id !== me.id && u.role !== 'owner' && offer.some((r) => r.name === u.role);
  const manages = $derived(me.role === 'owner' || (me.perms ?? []).includes('users.manage'));
  const canRemove = (u) => manages && u.id !== me.id && u.role !== 'owner';

  async function load() {
    try {
      ({ me, roles, users } = await acct.people());
    } catch (e) {
      err = reason(e, 'list');
    }
  }
  $effect(() => void (acct && load()));

  async function assign(u, role) {
    if (!role || role === u.role) return;
    err = ok = '';
    try {
      await acct.setRole(u.id, role);
      ok = `${u.name} is now ${role}.`;
    } catch (e) {
      err = reason(e, 'role');
    }
    await load();
  }

  async function remove(u) {
    err = ok = '';
    try {
      await acct.removeUser(u.id);
      ok = `${u.name} was removed and signed out.`;
    } catch (e) {
      err = reason(e, 'removeUser');
    }
    asking = '';
    await load();
  }
</script>

<section aria-labelledby="h">
  <h2 id="h">Roles</h2>
  <p class="note">You are {me.role ?? 'signed in'}. You can assign roles whose permissions you hold.</p>
  <ul aria-label="People">
    {#each ownersFirst(users) as u (u.id)}
      <li class="row">
        <span class="grow">{u.name}<span class="meta">{u.role}</span></span>
        {#if canAssign(u)}
          <li-select label="Role for {u.name}" value={u.role} data-user={u.id} onchange={(e) => assign(u, e.detail?.value)}>
            {#each offer as r (r.name)}<li-option value={r.name}>{r.name}</li-option>{/each}
          </li-select>
        {/if}
        {#if canRemove(u) && asking === u.id}
          <span class="note">{u.name} loses access at once and is signed out everywhere.</span>
          <span class="actions">
            <li-button onclick={() => remove(u)}>Remove {u.name} now</li-button>
            <li-button variant="ghost" onclick={() => (asking = '')}>Keep</li-button>
          </span>
        {:else if canRemove(u)}
          <li-button variant="ghost" onclick={() => (asking = u.id)}>Remove {u.name}</li-button>
        {/if}
      </li>
    {:else}
      <li class="note">No people to show.</li>
    {/each}
  </ul>
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  {#if ok}<p class="ok" role="status">{ok}</p>{/if}
</section>

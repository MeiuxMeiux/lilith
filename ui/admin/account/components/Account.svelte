<svelte:options customElement={{ tag: 'li-admin-account', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-account: the Account admin panel. The shell hands it `.api` (its CSRF +
  // step-up client); each screen gets the same account() wrapper. Screens: ways in
  // (health + passphrase), passkeys and devices, sessions, owner removals, roles, invites, recovery codes, the owner's passphrase switch, the owner's site addresses (HEARTH-01b). Secrets (add links, invite links,
  // recovery codes) live only in component state and are dropped on Done.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { account } from '../src/account.js';
  import './Devices.svelte';
  import './Sessions.svelte';
  import './Roles.svelte';
  import './Invites.svelte';
  import './OwnerRemovals.svelte';
  import './Recovery.svelte';
  import './Ways.svelte';
  import './PassSwitch.svelte';
  import './Origins.svelte';

  let { api = null } = $props();
  const acct = $derived(api ? account(api) : null);
</script>

<div class="stack">
  {#if acct}
    <li-account-ways {acct}></li-account-ways>
    <li-account-devices {acct}></li-account-devices>
    <li-account-sessions {acct}></li-account-sessions>
    <li-account-recovery {acct}></li-account-recovery>
    <li-account-owners {acct} {api}></li-account-owners>
    <li-account-roles {acct}></li-account-roles>
    <li-account-invites {acct}></li-account-invites>
    <li-account-pass-switch {acct}></li-account-pass-switch>
    <li-account-origins {acct}></li-account-origins>
  {:else}
    <p class="note" role="status">Account screens load inside the admin shell.</p>
  {/if}
</div>

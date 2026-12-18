<svelte:options customElement={{ tag: 'li-account-invites', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-invites: mint a single-use invite (role + expiry). The link is shown once
  // with a copy button and dropped on Done; the server keeps only its hash. An owner may
  // also invite a co-owner (plain warning, fixed 24 h, the shell asks for a passkey first).
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { EXPIRY, assignable, linkFor, when } from '../src/account.js';
  import { OWNER, OWNER_TTL, inviteOffer, ownerReason as reason } from '../src/owner.js';

  let { acct = null } = $props();
  let offer = $state([]);
  let role = $state('');
  let ttl = $state(EXPIRY[1].value);
  let minted = $state(null);
  let err = $state('');
  let ok = $state('');

  async function load() {
    try {
      const v = await acct.people();
      offer = inviteOffer(v.roles, v.me, assignable);
      role = offer.some((r) => r.name === role) ? role : (offer.at(-1)?.name ?? '');
    } catch (e) {
      err = reason(e, 'list');
    }
  }
  $effect(() => void (acct && load()));

  async function mint() {
    err = ok = '';
    if (!role) return void (err = 'Pick a role first.');
    try {
      const v = await acct.invite(role, role === OWNER ? OWNER_TTL : Number(ttl));
      minted = { role, url: linkFor('invite', v.token), expires: when(v.expires_ms) };
    } catch (e) {
      err = reason(e, 'invite');
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(minted.url);
      ok = 'Invite link copied.';
    } catch {
      err = 'Copy failed. Select the link and copy it by hand.';
    }
  }
  const done = () => ((minted = null), (ok = 'Invite link hidden. It works once until it expires.'));
</script>

<section aria-labelledby="h">
  <h2 id="h">Invites</h2>
  {#if offer.length}
    <form onsubmit={(e) => (e.preventDefault(), mint())}>
      <li-select label="Invite as" value={role} data-field="role" onchange={(e) => (role = e.detail?.value ?? role)}>
        {#each offer as r (r.name)}<li-option value={r.name}>{r.name}</li-option>{/each}
      </li-select>
      {#if role !== OWNER}
        <li-select label="Expires after" value={ttl} data-field="ttl" onchange={(e) => (ttl = e.detail?.value ?? ttl)}>
          {#each EXPIRY as x (x.value)}<li-option value={x.value}>{x.label}</li-option>{/each}
        </li-select>
      {/if}
      <li-button type="submit">Create invite link</li-button>
    </form>
    {#if role === OWNER}
      <p class="warn" data-warn>A co-owner can do everything you can, including removing you after a 24 hour notice you can cancel. The link works once, for 24 hours, and only with a passkey. You will be asked for your passkey first.</p>
    {/if}
  {:else}
    <p class="note">Your role cannot invite anyone.</p>
  {/if}
  {#if minted}
    <div class="secret" role="group" aria-label="Invite link, shown once">
      <p class="note">Invite as {minted.role}. Works once, expires {minted.expires}. It will not be shown again.</p>
      <code data-secret>{minted.url}</code>
      <span class="actions">
        <li-button variant="secondary" onclick={copy}>Copy link</li-button>
        <li-button onclick={done}>Done</li-button>
      </span>
    </div>
  {/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  {#if ok}<p class="ok" role="status">{ok}</p>{/if}
</section>

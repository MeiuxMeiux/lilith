<svelte:options customElement={{ tag: 'li-account-origins', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-origins (HEARTH-01b): the owner's site addresses. A passkey works only on
  // the address it was made on, so moving from localhost to a domain means adding that
  // address here first (step-up via the shell prompt); the server answers with a one-time
  // add-device link ON the new address (li-account-add-device: QR, copy, countdown). The
  // first address is the primary. Nothing is removed here. Anyone but the owner gets a
  // 403 on load and sees nothing.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { ephemeral, reason, REASONS } from '../src/account.js';
  import './AddDevice.svelte';

  let { acct = null } = $props();
  let list = $state(null);
  let draft = $state('');
  let link = $state(null);
  let err = $state('');
  let ok = $state('');
  let busy = $state(false);

  async function load() {
    try {
      const v = await acct.origins();
      list = Array.isArray(v?.origins) ? v.origins.map(String) : [];
    } catch {
      list = null;
    }
  }
  $effect(() => void (acct && load()));

  async function add() {
    const origin = draft.trim().replace(/\/+$/, '');
    if (busy || !origin) return;
    err = ok = '';
    if (ephemeral(origin)) return void (err = REASONS.ephemeral_origin);
    busy = true;
    try {
      const v = await acct.addOrigin(origin);
      if (typeof v?.link !== 'string') throw new Error('The server sent no add link. Try again.');
      link = { link: v.link, svg: String(v.svg ?? ''), expires_ms: Number(v.expires_ms) };
      ok = `Added ${v.origin ?? origin}. Open the link on that address to make a passkey there.`;
      draft = '';
      await load();
    } catch (e) {
      err = reason(e, 'origin');
    } finally {
      busy = false;
    }
  }
  const done = (e) => ((link = null), (ok = e.detail?.expired ? 'The add link expired. Add the address again for a new one.' : 'Link hidden. It still works once until it expires.'));
</script>

{#if list}
  <section aria-labelledby="h">
    <h2 id="h">Site addresses</h2>
    <p class="note">A passkey works only on the address it was made on. Add a new address here before you move, then make a passkey there with the link. Recovery codes work on every address.</p>
    <ul aria-label="Addresses passkeys work on">
      {#each list as o, i (o)}
        <li class="row"><span class="grow"><code>{o}</code>{#if i === 0}<span class="meta">Primary</span>{/if}</span></li>
      {/each}
    </ul>
    <form onsubmit={(e) => (e.preventDefault(), add())}>
      <li-input label="New address, as the browser shows it on that site" value={draft} oninput={(e) => (draft = e.currentTarget.value ?? '')}></li-input>
      <li-button type="submit" disabled={busy}>Add this address</li-button>
    </form>
    {#if link}<li-account-add-device {link} ondone={done}></li-account-add-device>{/if}
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#if ok}<p class="ok" role="status">{ok}</p>{/if}
  </section>
{/if}

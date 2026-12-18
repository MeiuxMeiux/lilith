<svelte:options customElement={{ tag: 'li-account-pass-switch', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-pass-switch: the owner's site-wide switch for passphrase sign-in (a
  // settings revision on the server, read live). Off refuses set and sign-in and deletes
  // nothing. Anyone but the owner gets a 403 on load and sees nothing here.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { reason } from '../src/account.js';

  let { acct = null } = $props();
  let on = $state(null);
  let err = $state('');
  let ok = $state('');
  let busy = $state(false);

  async function load() {
    try {
      const v = await acct.passSwitch();
      on = v?.passphrase === true;
    } catch {
      on = null;
    }
  }
  $effect(() => void (acct && load()));

  async function flip(e) {
    const want = e.detail?.checked === true;
    if (busy) return;
    busy = true;
    err = ok = '';
    try {
      const v = await acct.setPassSwitch(want);
      on = v?.passphrase === true;
      ok = on ? 'Passphrase sign-in is on.' : 'Passphrase sign-in is off. Saved passphrases are kept.';
    } catch (x) {
      err = reason(x, 'passSwitch');
      await load();
    } finally {
      busy = false;
    }
  }
</script>

{#if on !== null}
  <section aria-labelledby="h">
    <h2 id="h">Site sign-in options</h2>
    <p class="note">Owner only. Passkeys are always on; the passphrase is an optional fallback.</p>
    <li-switch label="Allow passphrase sign-in" checked={on} disabled={busy} onchange={flip}></li-switch>
    {#if err}<p class="err" role="alert">{err}</p>{/if}
    {#if ok}<p class="ok" role="status">{ok}</p>{/if}
  </section>
{/if}

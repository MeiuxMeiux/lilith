<svelte:options customElement={{ tag: 'li-account-recovery', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-recovery: regenerate the recovery set (step-up via the shell prompt). The
  // codes are shown once, held only in this component's state, and dropped on Done;
  // the old set stops working (the server marks it replaced, never deleted). The codes
  // show as a recovery kit: how to use one (/admin/recover), the codes, Copy kit.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { reason } from '../src/account.js';
  import { kitText } from '../src/link.js';

  let { acct = null } = $props();
  let codes = $state([]);
  let err = $state('');
  let ok = $state('');
  let busy = $state(false);

  async function regenerate() {
    if (busy) return;
    busy = true;
    err = ok = '';
    try {
      const v = await acct.recovery();
      codes = Array.isArray(v?.codes) ? v.codes.map(String) : [];
    } catch (e) {
      err = reason(e, 'recovery');
    } finally {
      busy = false;
    }
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(kitText(codes));
      ok = 'Kit copied.';
    } catch {
      err = 'Copy failed. Write the codes down by hand.';
    }
  }
  const done = () => ((codes = []), (ok = 'Codes hidden. They will not be shown again.'));
</script>

<section aria-labelledby="h">
  <h2 id="h">Recovery codes</h2>
  <p class="note">Each code signs you in once if every passkey is lost. Making new codes cancels the old ones.</p>
  {#if codes.length}
    <div class="secret kit" role="group" aria-label="Recovery kit, shown once">
      <h3>Your recovery kit</h3>
      <p class="note">Save it now somewhere safe and offline (printed, or a password manager). It will not be shown again.</p>
      <ol class="steps" aria-label="How to use a code">
        <li>Lost every passkey? Open <code>/admin/recover</code> on any device.</li>
        <li>Enter one code and create a passkey there. That code is then spent.</li>
        <li>Sign in with the new passkey and make a fresh set here.</li>
      </ol>
      <ul class="codes" aria-label="Codes">
        {#each codes as c, i (i)}<li><code data-secret>{c}</code></li>{/each}
      </ul>
      <span class="actions">
        <li-button variant="secondary" onclick={copy}>Copy kit</li-button>
        <li-button onclick={done}>I saved them</li-button>
      </span>
    </div>
  {:else}
    <li-button variant="secondary" disabled={busy} onclick={regenerate}>Make new recovery codes</li-button>
  {/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  {#if ok}<p class="ok" role="status">{ok}</p>{/if}
</section>

<svelte:options customElement={{ tag: 'li-account-ways', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-ways: the ways-in health meter (0-100 from the server) and the passphrase
  // card. Set, replace and remove go through the shell client (CSRF + step-up retry).
  // The typed passphrase lives only in this field's state and is wiped after each try.
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { healthWord, reason } from '../src/account.js';

  let { acct = null } = $props();
  let ways = $state(null);
  let phrase = $state('');
  let err = $state('');
  let ok = $state('');
  let busy = $state(false);

  // Meter fill through CSSOM: strict CSP forbids inline styles.
  const fill = (node, n) => {
    const set = (v) => node.style.setProperty('--fill', `${Math.max(0, Math.min(100, Number(v) || 0))}%`);
    set(n);
    return { update: set };
  };

  async function load() {
    try {
      ways = await acct.waysIn();
    } catch (e) {
      err = reason(e, 'list');
    }
  }
  $effect(() => void (acct && load()));

  async function run(action, done) {
    if (busy) return;
    busy = true;
    err = ok = '';
    try {
      await action();
      ok = done;
      await load();
    } catch (e) {
      err = reason(e, 'passphrase');
    } finally {
      phrase = '';
      busy = false;
    }
  }
  const save = () => {
    const min = ways?.policy?.min_len ?? 12;
    if ([...phrase.normalize('NFKC')].length < min) return void (err = `A passphrase is at least ${min} characters.`);
    run(() => acct.setPassphrase(phrase), 'Passphrase saved.');
  };
  const remove = () => run(() => acct.removePassphrase(), 'Passphrase removed.');
  const health = $derived(Number(ways?.health ?? 0));
  const policy = $derived(ways?.policy ?? {});
</script>

<section aria-labelledby="h">
  <h2 id="h">Ways in</h2>
  {#if ways}
    <div class="health" data-level={healthWord(health).toLowerCase()}>
      <span class="meta" id="hl">Account health: {healthWord(health)}, {health} of 100</span>
      <div class="meter" role="meter" aria-labelledby="hl" aria-valuemin="0" aria-valuemax="100" aria-valuenow={health}>
        <span use:fill={health}></span>
      </div>
      <p class="note">
        {ways.count} way{ways.count === 1 ? '' : 's'} in: {ways.passkeys} passkey{ways.passkeys === 1 ? '' : 's'}{ways.passphrase ? ' and a passphrase' : ''}.
        {ways.recovery_left} recovery code{ways.recovery_left === 1 ? '' : 's'} left (they only add a passkey).
      </p>
    </div>
    {#if policy.available}
      <div class="card" role="group" aria-label="Passphrase">
        <h3>Passphrase</h3>
        {#if !policy.on}
          <p class="note">The site owner has switched passphrase sign-in off. {ways.passphrase ? 'Yours is kept, unused.' : ''}</p>
        {:else}
          <p class="note">A fallback for when no passkey is at hand. Passkeys stay the stronger way in.</p>
          <form onsubmit={(e) => (e.preventDefault(), save())}>
            <li-input label={ways.passphrase ? 'New passphrase' : 'Passphrase'} type="password" autocomplete="new-password"
              hint="At least {policy.min_len ?? 12} characters" value={phrase} oninput={(e) => (phrase = e.currentTarget.value ?? '')}></li-input>
            <li-button type="submit" disabled={busy}>{ways.passphrase ? 'Replace passphrase' : 'Set passphrase'}</li-button>
          </form>
        {/if}
        {#if ways.passphrase}
          <span class="actions"><li-button variant="secondary" disabled={busy} onclick={remove}>Remove passphrase</li-button></span>
        {/if}
      </div>
    {/if}
  {/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  {#if ok}<p class="ok" role="status">{ok}</p>{/if}
</section>

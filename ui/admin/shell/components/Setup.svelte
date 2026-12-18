<svelte:options customElement={{ tag: 'li-admin-setup', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-setup: first-run owner setup from the boot link `/admin/setup#<token>`.
  // The token is read from location.hash once, then wiped from the address bar; it only
  // ever travels in the begin POST body. Steps: name -> passkey -> recovery codes (shown
  // once, Continue stays disabled until "I saved them" is ticked; Esc/Enter cannot skip)
  // -> nudge to add a second device. A failed codes request is never skipped silently: the
  // 'retry' step shows the error and offers Try again (or an explicit skip). Fires `done`
  // {csrf, next} ('account' or '').
  import { tick } from 'svelte';
  import { kit, emit } from '../../../kit/src/host.js';
  import { client } from '../src/api.js';
  import { ERRORS, plainError, recoveryCodes, runSetup, supported, tokenFromHash } from '../src/auth.js';
  import css from './auth.css?inline';

  const me = $host();
  const token = tokenFromHash(location.hash);
  if (location.hash) history.replaceState(null, '', location.pathname);
  const ok = supported();
  let step = $state('name');
  let name = $state('');
  let busy = $state(false);
  let err = $state(!ok ? ERRORS.unsupported : token ? '' : ERRORS.no_token);
  let codes = $state([]);
  let saved = $state(false);
  let copied = $state('');
  let csrf = '';
  let finished = null;

  async function focusHeading() {
    await tick();
    me.shadowRoot.querySelector('h1')?.focus();
  }

  async function create() {
    if (busy || !ok || !token) return;
    if (!name.trim()) return void (err = 'Enter your name first.');
    busy = true;
    err = '';
    try {
      finished = await runSetup(client().post, token, name.trim());
      csrf = typeof finished?.csrf === 'string' ? finished.csrf : '';
    } catch (e) {
      err = plainError(e, 'setup');
      return void (busy = false);
    }
    await makeCodes();
  }

  // The passkey exists from here on; only the codes request is retried.
  async function makeCodes() {
    busy = true;
    err = '';
    try {
      codes = await recoveryCodes(finished, client({ csrf: () => csrf }).post);
      step = 'codes';
    } catch (e) {
      step = 'retry';
      err = e?.kind === 'network' ? ERRORS.network : ERRORS.codes_failed;
    } finally {
      busy = false;
    }
    focusHeading();
  }

  function skipCodes() {
    err = '';
    step = 'nudge';
    focusHeading();
  }

  async function copy() {
    try {
      await navigator.clipboard.writeText(codes.join('\n'));
      copied = 'Codes copied.';
    } catch {
      copied = 'Copy failed. Write the codes down by hand.';
    }
  }

  function savedThem() {
    if (!saved) return;
    codes = [];
    step = 'nudge';
    focusHeading();
  }

  const finish = (next) => emit(me, 'done', { csrf, next });
</script>

<main class="auth" aria-labelledby="t">
  <div class="card">
    {#if step === 'name'}
      <h1 id="t" tabindex="-1">Set up the owner account</h1>
      <p class="note">You are the first person here, so you become the owner. Your passkey replaces a password.</p>
      <div class="row">
        <li-input label="Your name" autocomplete="name" value={name} oninput={(e) => (name = e.target.value ?? '')}></li-input>
        <li-button disabled={busy || !ok || !token} onclick={create}>{busy ? 'Waiting for passkey' : 'Create passkey'}</li-button>
      </div>
    {:else if step === 'retry'}
      <h1 id="t" tabindex="-1">Recovery codes not made yet</h1>
      <p class="note">You are signed in with your new passkey. Recovery codes let you back in if every passkey is lost.</p>
      <div class="row">
        <li-button disabled={busy} onclick={makeCodes}>{busy ? 'Making codes' : 'Try again'}</li-button>
        <li-button variant="secondary" disabled={busy} onclick={skipCodes}>Skip, make them later in Account</li-button>
      </div>
    {:else if step === 'codes'}
      <h1 id="t" tabindex="-1">Save your recovery codes</h1>
      <div class="secret" role="group" aria-label="Recovery codes, shown once">
        <p class="note">Each code signs you in once if every passkey is lost. They are shown only now.</p>
        <ul class="codes" aria-label="Codes">
          {#each codes as c, i (i)}<li><code data-secret>{c}</code></li>{/each}
        </ul>
        <li-button variant="secondary" onclick={copy}>Copy codes</li-button>
        <p class="note" role="status">{copied}</p>
        <li-check label="I saved these codes somewhere safe" checked={saved} onchange={(e) => (saved = Boolean(e.detail?.checked))}></li-check>
        <li-button disabled={!saved} onclick={savedThem}>I saved them</li-button>
      </div>
    {:else}
      <h1 id="t" tabindex="-1">Add a second device</h1>
      <p class="note">You are signed in. Add a passkey on a second device (a phone or a security key) so losing this one never locks you out.</p>
      <div class="row">
        <li-button variant="secondary" onclick={() => finish('')}>Later</li-button>
        <li-button onclick={() => finish('account')}>Add a device now</li-button>
      </div>
    {/if}
    <p class="err" role="alert">{err}</p>
  </div>
</main>

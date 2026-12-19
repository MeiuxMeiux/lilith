<svelte:options customElement={{ tag: 'li-hearth-owner', shadow: 'open', extend: kit(css) }} />

<script>
  // li-hearth-owner: wizard step 3. Asks the gate for this boot's one-time setup token
  // (POST /hearth/api/owner), runs the existing setup ceremony with the shell client `api`
  // (its CSRF follows the new session), then shows the recovery codes once; Next stays off
  // until "I saved them" is switched on. Fires `done` once the codes are saved.
  import { tick } from 'svelte';
  import { kit, emit } from '../../../kit/src/host.js';
  import { ERRORS, plainError, recoveryCodes, runSetup, supported } from '../../shell/src/auth.js';
  import css from './hearth.css?inline';

  let { api = null, gate = null, creds = undefined } = $props();
  const me = $host();
  const ok = $derived(supported() || Boolean(creds));
  let step = $state('name');
  let name = $state('');
  let busy = $state(false);
  let err = $state('');
  const said = $derived(err || (ok ? '' : ERRORS.unsupported));
  let codes = $state([]);
  let saved = $state(false);
  let finished = null;

  async function heading() {
    await tick();
    me.shadowRoot.querySelector('h1')?.focus();
  }

  async function create() {
    if (busy || !ok || !api || !gate) return;
    if (!name.trim()) return void (err = 'Enter your name first.');
    busy = true;
    err = '';
    try {
      const token = await gate.owner();
      finished = await runSetup(api.post, token, name.trim(), creds ?? globalThis.navigator?.credentials);
    } catch (e) {
      err = e?.kind === 'gone' || e?.kind === 'network' ? e.message : plainError(e, 'setup');
      return void (busy = false);
    }
    await makeCodes();
  }

  // The passkey exists from here on; only the codes request is retried.
  async function makeCodes() {
    busy = true;
    err = '';
    try {
      codes = await recoveryCodes(finished, api.post);
      step = 'codes';
    } catch (e) {
      step = 'retry';
      err = e?.kind === 'network' ? ERRORS.network : ERRORS.codes_failed;
    } finally {
      busy = false;
    }
    heading();
  }

  function next() {
    if (!saved) return;
    codes = [];
    emit(me, 'done', {});
  }
</script>

<section class="stack" aria-labelledby="t">
  {#if step === 'name'}
    <h1 id="t" tabindex="-1">Make your owner key</h1>
    <p class="note">A passkey replaces a password. Windows Hello, your phone or a security key all work.</p>
    <div class="row">
      <li-input label="Your name" autocomplete="name" value={name} oninput={(e) => (name = e.target.value ?? '')}></li-input>
      <li-button disabled={busy || !ok} onclick={create}>{busy ? 'Waiting for passkey' : 'Create passkey'}</li-button>
    </div>
  {:else if step === 'retry'}
    <h1 id="t" tabindex="-1">Recovery codes not made yet</h1>
    <p class="note">Your passkey works and you are signed in. Recovery codes let you back in if every passkey is lost.</p>
    <div class="row"><li-button disabled={busy} onclick={makeCodes}>{busy ? 'Making codes' : 'Try again'}</li-button></div>
  {:else}
    <h1 id="t" tabindex="-1">Save your recovery codes</h1>
    <p class="note">Each code signs you in once if every passkey is lost. They are shown only now.</p>
    <ul class="codes" aria-label="Recovery codes, shown once">
      {#each codes as c, i (i)}<li><code data-secret>{c}</code></li>{/each}
    </ul>
    <li-switch label="I saved these codes somewhere safe" checked={saved} onchange={(e) => (saved = Boolean(e.detail?.checked))}></li-switch>
    <div class="row"><li-button disabled={!saved} onclick={next}>Next</li-button></div>
  {/if}
  <p class="err" role="alert">{said}</p>
</section>

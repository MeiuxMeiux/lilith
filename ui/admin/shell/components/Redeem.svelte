<svelte:options customElement={{ tag: 'li-admin-redeem', shadow: 'open', props: { kind: { type: 'String' } }, extend: kit(css) }} />

<script>
  // li-admin-redeem: add a passkey on this device without signing in. `kind`:
  // - 'link' (/admin/link or /admin/add-device#<token>): the token is read from
  //   location.hash once, wiped from the address bar, and only travels in the begin POST.
  // - 'recover' (/admin/recover): a recovery code typed here (spent only by a good finish).
  // Neither creates a session. The done step fires `done` {next}; the shell then shows
  // sign-in, where the new passkey is used ('account' after recovery: make new codes).
  // - 'invite' (/admin/invite#<token>, OH-39): token as in link mode + the invitee's name;
  //   the finish signs in, so `done` carries {csrf} straight away (passkey only).
  import { tick } from 'svelte';
  import { kit, emit } from '../../../kit/src/host.js';
  import { client } from '../src/api.js';
  import { ERRORS, plainError, runAdd, supported, tokenFromHash } from '../src/auth.js';
  import { INVITE_ERRORS, inviteError, runInvite } from '../src/invite.js';
  import css from './auth.css?inline';

  let { kind = 'link' } = $props();
  const me = $host();
  const link = $derived(kind === 'link');
  const invite = $derived(kind === 'invite');
  const token = tokenFromHash(location.hash); // read once; used in link + invite modes
  if (location.hash) history.replaceState(null, '', location.pathname);
  const csrf = () => document.querySelector('meta[name="csrf-token"]')?.getAttribute('content') ?? '';
  const ok = supported();
  let step = $state('start');
  let code = $state('');
  let name = $state('');
  let label = $state('');
  let busy = $state(false);
  let err = $state('');
  $effect(() => void (err ||= !ok ? ERRORS.unsupported : link && !token ? ERRORS.no_link : ''));
  $effect(() => void (err ||= ok && invite && !token ? INVITE_ERRORS.no_invite : ''));
  const ready = $derived(ok && !busy && (invite ? Boolean(token && name.trim()) : link ? Boolean(token) : Boolean(code.trim())));

  async function add() {
    if (!ready) return;
    busy = true;
    err = '';
    try {
      if (invite) return void emit(me, 'done', { csrf: (await runInvite(client({ csrf }).post, token, name.trim(), label.trim() || 'first passkey'))?.csrf ?? '' });
      const body = link ? { token } : { code: code.trim() };
      await runAdd(client({ csrf }).post, kind, body, label.trim() || (link ? 'linked device' : 'recovered passkey'));
      code = '';
      step = 'done';
      await tick();
      me.shadowRoot.querySelector('h1')?.focus();
    } catch (e) {
      err = invite ? inviteError(e) : plainError(e, kind);
    } finally {
      busy = false;
    }
  }
</script>

<main class="auth" aria-labelledby="t">
  <div class="card">
    {#if step === 'start'}
      {#if invite}
        <h1 id="t" tabindex="-1">Accept your invite</h1>
        <p class="note">You were invited to help run this admin. The link works once. Finishing creates a passkey on this device and signs you in.</p>
      {:else if link}
        <h1 id="t" tabindex="-1">Add this device</h1>
        <p class="note">A signed-in device made this link. It works once and expires 10 minutes after it was made. This step does not sign you in.</p>
      {:else}
        <h1 id="t" tabindex="-1">Recover with a code</h1>
        <p class="note">Lost every passkey? One recovery code adds a passkey on this device. The code is spent only when the passkey is saved.</p>
      {/if}
      <form class="grid" onsubmit={(e) => (e.preventDefault(), add())}>
        {#if invite}
          <li-input label="Your name" value={name} oninput={(e) => (name = e.target.value ?? '')}></li-input>
        {:else if !link}
          <li-input label="Recovery code" value={code} oninput={(e) => (code = e.target.value ?? '')}></li-input>
        {/if}
        <li-input label="Name for this passkey" placeholder="Phone" value={label} oninput={(e) => (label = e.target.value ?? '')}></li-input>
        <div class="row">
          <li-button type="submit" disabled={!ready}>{busy ? 'Waiting for passkey' : 'Create passkey'}</li-button>
        </div>
      </form>
    {:else}
      <h1 id="t" tabindex="-1">Passkey added</h1>
      {#if link}
        <p class="note">This device can now sign in with its own passkey. Nobody was signed in by this step.</p>
      {:else}
        <p class="note">That code is now spent. Sign in with the new passkey, then make a fresh set of recovery codes.</p>
      {/if}
      <div class="row">
        <li-button onclick={() => emit(me, 'done', { next: link ? '' : 'account' })}>Sign in with it</li-button>
      </div>
    {/if}
    <p class="err" role="alert">{err}</p>
  </div>
</main>

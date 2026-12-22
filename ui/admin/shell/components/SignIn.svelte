<svelte:options customElement={{ tag: 'li-admin-sign-in', shadow: 'open', props: { product: { type: 'String' }, kind: { type: 'String' } }, extend: kit(css + brandCss) }} />

<script>
  // li-admin-sign-in: one button, a discoverable-credential passkey assertion. The shell
  // shows it when a request answers "sign in again" (ApiError kind sign_in). On success
  // it fires `done` {csrf}; a closed prompt or refused passkey only explains, in plain
  // words, and changes nothing. The card names the product (the nav prop, else the page's
  // <meta name="application-name">, there before sign-in) and links back to the site.
  // kind 'handoff' (/admin/app-sign-in#<request>, LILITH-R3-17): the same assertion lets the
  // app that opened this page sign in. The request token is read once and wiped from the
  // address bar; nobody is signed in here. The server names the app link; the page follows it
  // and keeps it as a link too (some browsers open an app only on a tap).
  import { kit, emit } from '../../../kit/src/host.js';
  import { client } from '../src/api.js';
  import { ERRORS, plainError, runSignIn, supported, tokenFromHash } from '../src/auth.js';
  import css from './auth.css?inline';
  import brandCss from './sign-in.css?inline';

  let { product = '', kind = 'signin' } = $props();
  const me = $host();
  const meta = () => globalThis.document?.querySelector('meta[name="application-name"]')?.content?.trim() || '';
  const name = $derived(product || meta());
  const ok = supported();
  let busy = $state(false);
  let err = $state(ok ? '' : plainError({ name: 'unsupported' }));
  const app = $derived(kind === 'handoff');
  let request = '', back = $state('');
  $effect(() => {
    if (!app || request || back) return;
    request = tokenFromHash(location.hash);
    if (location.hash) history.replaceState(null, '', location.pathname);
    if (!request) err ||= ERRORS.app_link_dead;
  });

  async function signIn() {
    if (busy || !ok || (app && !request)) return;
    busy = true;
    err = '';
    try {
      const res = await runSignIn(client().post, undefined, app ? request : '');
      if (app) return void ((back = res.redirect), location.assign(back));
      emit(me, 'done', { csrf: typeof res?.csrf === 'string' ? res.csrf : '' });
    } catch (e) {
      err = plainError(e, app ? 'app' : 'sign_in');
    } finally {
      busy = false;
    }
  }
</script>

<main class="auth" aria-labelledby="b t">
  <div class="card">
    {#if name}<p class="brand" id="b">{name}</p>{/if}
    <h1 id="t">{app ? 'Sign in to the app' : 'Sign in'}</h1>
    {#if back}
      <p class="note" role="status">Approved. Go back to the app to finish; this works for one minute.</p>
      <a class="back" href={back}>Open the app</a>
    {:else}
      <p class="note">{app ? 'An app on this device asks to sign in as you. Continue only if you just started this in the app.' : 'Use the passkey saved on this device, a phone or a security key. There is no password.'}</p>
      <li-button disabled={busy || !ok} onclick={signIn}>{busy ? 'Waiting for passkey' : app ? 'Approve with a passkey' : 'Sign in with a passkey'}</li-button>
    {/if}
    <p class="err" role="alert">{err}</p>
    <a class="back" href="/">Back to {name || 'the site'}</a>
  </div>
</main>

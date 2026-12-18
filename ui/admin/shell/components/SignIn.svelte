<svelte:options customElement={{ tag: 'li-admin-sign-in', shadow: 'open', props: { product: { type: 'String' } }, extend: kit(css + brandCss) }} />

<script>
  // li-admin-sign-in: one button, a discoverable-credential passkey assertion. The shell
  // shows it when a request answers "sign in again" (ApiError kind sign_in). On success
  // it fires `done` {csrf}; a closed prompt or refused passkey only explains, in plain
  // words, and changes nothing. The card names the product (the nav prop, else the page's
  // <meta name="application-name">, there before sign-in) and links back to the site.
  import { kit, emit } from '../../../kit/src/host.js';
  import { client } from '../src/api.js';
  import { plainError, runSignIn, supported } from '../src/auth.js';
  import css from './auth.css?inline';
  import brandCss from './sign-in.css?inline';

  let { product = '' } = $props();
  const me = $host();
  const meta = () => globalThis.document?.querySelector('meta[name="application-name"]')?.content?.trim() || '';
  const name = $derived(product || meta());
  const ok = supported();
  let busy = $state(false);
  let err = $state(ok ? '' : plainError({ name: 'unsupported' }));

  async function signIn() {
    if (busy || !ok) return;
    busy = true;
    err = '';
    try {
      const res = await runSignIn(client().post);
      emit(me, 'done', { csrf: typeof res?.csrf === 'string' ? res.csrf : '' });
    } catch (e) {
      err = plainError(e, 'sign_in');
    } finally {
      busy = false;
    }
  }
</script>

<main class="auth" aria-labelledby="b t">
  <div class="card">
    {#if name}<p class="brand" id="b">{name}</p>{/if}
    <h1 id="t">Sign in</h1>
    <p class="note">Use the passkey saved on this device, a phone or a security key. There is no password.</p>
    <li-button disabled={busy || !ok} onclick={signIn}>{busy ? 'Waiting for passkey' : 'Sign in with a passkey'}</li-button>
    <p class="err" role="alert">{err}</p>
    <a class="back" href="/">Back to {name || 'the site'}</a>
  </div>
</main>

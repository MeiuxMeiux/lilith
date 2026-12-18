<svelte:options customElement={{ tag: 'li-step-up', shadow: 'open', extend: kit(css) }} />

<script>
  // li-step-up: the passkey step-up prompt. `ask()` opens an li-modal explaining why and
  // resolves true after the injected `run()` (a passkey assertion) succeeds, false when
  // the user cancels (button, Esc, backdrop) or the authenticator is dismissed. A failed
  // assertion stays open with the reason so the user can try again. The shell appends
  // this element to <body> (li-modal marks the other body children inert while open).
  import { kit } from '../../../kit/src/host.js';
  import css from './stepup.css?inline';

  let { run = null } = $props();
  const me = $host();
  let open = $state(false);
  let busy = $state(false);
  let err = $state('');
  let done = null;

  function finish(ok) {
    const d = done;
    done = null;
    open = false;
    busy = false;
    d?.(ok);
  }

  /** Open the prompt; resolves true once step-up succeeded. Concurrent asks share one. */
  me.ask = () => {
    if (done) return me.pending;
    err = '';
    open = true;
    me.pending = new Promise((r) => (done = r));
    return me.pending;
  };
  Object.defineProperty(me, 'open', { get: () => open, configurable: true });

  async function confirm() {
    if (busy || !run) return void (err = run ? '' : 'Passkey confirmation is not available.');
    busy = true;
    err = '';
    try {
      if (await run()) return finish(true);
      err = 'Passkey confirmation was dismissed. Try again or cancel.';
    } catch (e) {
      err = e?.message || 'Passkey confirmation failed.';
    }
    busy = false;
  }
</script>

<li-modal {open} label="Confirm it's you" onclose={() => done && finish(false)}>
  <div class="body" data-walkthrough="step-up">
    <p>This action changes something sensitive. Confirm with your passkey to continue; it stays confirmed for 5 minutes.</p>
    <p class="err" role="alert">{err}</p>
    <div class="row">
      <li-button variant="secondary" onclick={() => finish(false)}>Cancel</li-button>
      <li-button disabled={busy} onclick={confirm}>{busy ? 'Waiting for passkey' : 'Confirm with passkey'}</li-button>
    </div>
  </div>
</li-modal>

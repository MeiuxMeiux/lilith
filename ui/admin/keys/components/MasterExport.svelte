<svelte:options customElement={{ tag: 'li-vault-export', shadow: 'open', extend: kit(css) }} />

<script>
  // li-vault-export: the owner's "Export master key" action. Renders nothing unless the
  // live role is owner and the server has the export on (one probe; a 404
  // vault_export_off hides it silently). Both passphrase fields are read once on export,
  // wiped and re-created before the request; nothing is kept in state or storage.
  import { kit } from '../../../kit/src/host.js';
  import { exportKey, exportOn, FILE, isOwner, MIN_PASS, problem, reason, save } from '../src/export.js';
  import css from './keys.css?inline';

  let { api = null, doFetch = (...a) => globalThis.fetch(...a) } = $props();
  let shown = $state(false);
  let open = $state(false);
  let busy = $state(false);
  let epoch = $state(0);
  let pass = $state(null);
  let again = $state(null);
  let msg = $state({ text: '', bad: false });
  const say = (text, bad = false) => (msg = { text, bad });

  $effect(() => {
    if (!api?.get) return;
    isOwner(api).then((o) => (o ? exportOn(doFetch) : false)).then((on) => (shown = on));
  });

  function take() {
    const v = [pass?.value ?? '', again?.value ?? ''];
    if (pass) pass.value = '';
    if (again) again.value = '';
    epoch += 1;
    return v;
  }

  async function run() {
    const [p, c] = take();
    const bad = problem(p, c);
    if (bad) return say(bad, true);
    busy = true;
    say('Confirm with your passkey if asked. Encrypting the key takes a few seconds.');
    try {
      const blob = await exportKey(api, p);
      say(save(blob) ? `Saved ${FILE}. Keep it and its passphrase apart, offline.` : 'This browser cannot save files.', false);
      open = false;
    } catch (e) {
      say(reason(e), true);
    } finally {
      busy = false;
    }
  }

  function cancel() {
    take();
    open = false;
    say('');
  }
</script>

{#if shown}
  <section class="card" aria-labelledby="xh" data-export>
    <h3 id="xh">Master key</h3>
    <p class="note">The master key decrypts every stored key and backup. Export it once and keep it offline, locked by a passphrase only you know.</p>
    {#if open}
      {#key epoch}
        <li-input bind:this={pass} type="password" autocomplete="off" label="Passphrase" hint="At least {MIN_PASS} characters. Without it the file cannot be opened."></li-input>
        <li-input bind:this={again} type="password" autocomplete="off" label="Confirm passphrase"></li-input>
      {/key}
      <div class="row">
        <li-button variant="danger" disabled={busy} onclick={run}>Export</li-button>
        <li-button variant="ghost" disabled={busy} onclick={cancel}>Cancel</li-button>
      </div>
    {:else}
      <div class="row"><li-button variant="secondary" onclick={() => ((open = true), say(''))}>Export master key</li-button></div>
    {/if}
    <p class={msg.bad ? 'warn' : 'note'} role="status" aria-live="polite">{msg.text}</p>
  </section>
{/if}

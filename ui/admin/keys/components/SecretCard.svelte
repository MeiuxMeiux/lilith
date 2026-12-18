<svelte:options customElement={{ tag: 'li-secret-card', shadow: 'open', extend: kit(css) }} />

<script>
  // li-secret-card: one vault secret a plugin declared. Paste (password-type li-input,
  // autocomplete off, no form and no name so nothing autofills or captures it), save,
  // test, replace, clear. The pasted value is read from the field once on save, wiped
  // from the field and the DOM (the field is re-created) before the request goes out,
  // and is never kept in component state or storage. Only fingerprint + last4 render.
  import { emit, kit } from '../../../kit/src/host.js';
  import { clearSecret, setSecret, statusOf, testSecret } from '../src/secrets.js';
  import css from './keys.css?inline';

  let { api = null, card = null } = $props();
  const me = $host();
  const first = () => card?.meta ?? null; // the card's metadata at mount; later saves own it
  let info = $state(first());
  let editing = $state(statusOf(first()) !== 'set');
  let epoch = $state(0);
  let field = $state(null);
  let busy = $state(false);
  let msg = $state({ text: '', bad: false });
  let status = $derived(statusOf(info));
  let summary = $derived(
    status === 'set'
      ? `Set. Fingerprint ${info.fingerprint}${info.last4 ? `, ends in ${info.last4}` : ''}, key version ${info.keyVersion}.`
      : status === 'cleared'
        ? 'Cleared. The provider calls that need this key are off until a new key is saved.'
        : 'Not set yet.',
  );

  const say = (text, bad = false) => (msg = { text, bad });

  /** Read once, wipe the field, re-create it: the value never survives the click. */
  function take() {
    const v = field?.value ?? '';
    if (field) field.value = '';
    epoch += 1;
    return v;
  }

  async function run(fn) {
    busy = true;
    try {
      await fn();
    } catch (e) {
      say(e?.message || 'The request failed.', true);
    } finally {
      busy = false;
    }
  }

  const save = () =>
    run(async () => {
      const m = await setSecret(api, card.name, take());
      info = m;
      editing = false;
      say(`Saved. Fingerprint ${m.fingerprint}${m.last4 ? `, ends in ${m.last4}` : ''}.`);
      emit(me, 'saved', { name: card.name, meta: m });
    });

  const test = () =>
    run(async () => {
      const r = await testSecret(api, card.name);
      say(r.ok ? `The provider accepted this key (HTTP ${r.status}).` : `The provider refused this key (HTTP ${r.status}). Replace it with a working key.`, !r.ok);
    });

  const clear = () =>
    run(async () => {
      info = await clearSecret(api, card.name);
      editing = true;
      say('Cleared. The stored key was overwritten; paste a new one to turn calls back on.');
      emit(me, 'cleared', { name: card.name });
    });

  function replace() {
    editing = true;
    say('');
    queueMicrotask(() => field?.focus());
  }
  function cancel() {
    take();
    editing = false;
    say('');
  }
</script>

<section class="card" aria-labelledby="t" data-state={status}>
  <h3 id="t">{card?.name ?? ''}</h3>
  <p class="note">Declared by {card?.pluginName ?? ''}</p>
  <p class="summary" data-summary>{summary}</p>
  {#if editing}
    {#key epoch}
      <li-input bind:this={field} type="password" autocomplete="off" label={status === 'set' ? 'New key' : 'Paste the key'} hint="Stored encrypted. It is never shown again, only its fingerprint and last four characters."></li-input>
    {/key}
    <div class="row">
      <li-button disabled={busy} onclick={save}>Save key</li-button>
      {#if status === 'set'}<li-button variant="ghost" disabled={busy} onclick={cancel}>Cancel</li-button>{/if}
    </div>
  {:else}
    <div class="row">
      <li-button variant="secondary" disabled={busy} onclick={test}>Test key</li-button>
      <li-button variant="secondary" disabled={busy} onclick={replace}>Replace</li-button>
      <li-button variant="danger" disabled={busy} onclick={clear}>Clear</li-button>
    </div>
  {/if}
  <p class={msg.bad ? 'warn' : 'note'} role="status" aria-live="polite">{msg.text}</p>
</section>

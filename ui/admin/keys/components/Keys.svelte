<svelte:options customElement={{ tag: 'li-admin-keys', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-keys: the Keys & budgets admin panel. The shell hands it `.api` (its admin
  // client: CSRF, step-up prompt + one retry). Cards come from the secrets each plugin
  // manifest declares, joined with vault metadata (fingerprint + last4 only).
  import { kit } from '../../../kit/src/host.js';
  import { inventory } from '../src/secrets.js';
  import css from './keys.css?inline';
  import './SecretCard.svelte';
  import './Budgets.svelte';
  import './MasterExport.svelte';
  import './AgentKeys.svelte';

  let { api = null } = $props();
  let list = $state([]);
  let msg = $state('');

  $effect(() => {
    if (!api?.get) {
      msg = 'The admin API is not connected.';
      return;
    }
    inventory(api).then(
      (c) => ((list = c), (msg = '')),
      (e) => (msg = e?.message || 'Keys could not be loaded.'),
    );
  });
</script>

<div class="stack">
  <section class="stack" aria-labelledby="kh">
    <h2 id="kh">Keys</h2>
    <p class="note">Keys are stored encrypted and can only be written. After saving, you see a fingerprint and the last four characters, never the key.</p>
    {#each list as card (card.name)}
      <li-secret-card {api} {card}></li-secret-card>
    {:else}
      <p class="note">No plugin declares a key.</p>
    {/each}
    {#if msg}<p class="warn" role="alert">{msg}</p>{/if}
    <li-vault-export {api}></li-vault-export>
    <li-agent-keys {api}></li-agent-keys>
  </section>
  <li-budget-panel {api}></li-budget-panel>
</div>

<svelte:options customElement={{ tag: 'li-licence-issue', shadow: 'open', extend: kit(css) }} />

<script>
  // The issue form, then the new key once. The key lives in this component's state only:
  // "Done" (or leaving) drops it, and the server cannot show it again.
  import { kit } from '../../../kit/src/host.js';
  import { issue, request, why } from '../src/api.js';
  import css from './licences.css?inline';

  let { api = null, stepUp = null, product = '', copy = (t) => navigator.clipboard.writeText(t) } = $props();
  const blank = () => ({ product, plan: '', seats: '1', until: '', label: '' });
  let d = $state(blank());
  let made = $state(null); // { key_id, key } while shown
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const say = (text, bad = false) => (status = { text, bad });
  const tell = (name) => $host().dispatchEvent(new CustomEvent(name, { bubbles: true, composed: true }));
  const FIELDS = [['product', 'Product'], ['plan', 'Plan'], ['seats', 'Devices'], ['label', 'Private note (optional)']];

  async function go() {
    busy = true;
    try {
      made = await issue(api, request(d), stepUp);
      say('Licence issued.');
      tell('issued');
    } catch (e) {
      say(why(e), true);
    }
    busy = false;
  }
  async function copyKey() {
    try {
      await copy(made.key);
      say('Key copied.');
    } catch {
      say('Copying is blocked here. Select the key and copy it.', true);
    }
  }
</script>

<div class="card stack">
  {#if made}
    <h3>Copy this key now</h3>
    <p class="note">It is shown once. The server keeps only a fingerprint of it, so it cannot be shown again.</p>
    <p><code class="once" data-key>{made.key}</code></p>
    <div class="row">
      <li-button data-act="copy" variant="primary" onclick={copyKey}>Copy key</li-button>
      <li-button data-act="done" variant="secondary" onclick={() => ((made = null), tell('close'))}>Done, I saved it</li-button>
    </div>
  {:else}
    <h3>Issue a licence</h3>
    {#each FIELDS as [k, label] (k)}
      <li-input {label} data-field={k} value={d[k]} oninput={(e) => (d[k] = e.currentTarget.value ?? '')}></li-input>
    {/each}
    <li-date label="Ends on" data-field="until" value={d.until} onchange={(e) => (d.until = e.detail?.value ?? '')}></li-date>
    <div class="row">
      <li-button data-act="issue" variant="primary" disabled={busy} onclick={go}>Issue licence</li-button>
      <li-button data-act="cancel" variant="secondary" disabled={busy} onclick={() => tell('close')}>Cancel</li-button>
    </div>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>

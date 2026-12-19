<svelte:options customElement={{ tag: 'li-client-form', shadow: 'open', extend: kit(css) }} />

<script>
  // Create or edit one client. An edit sends the whole form and the server keeps it as a
  // new revision (the old one stays in the timeline). Keys slot names a vault slot: the
  // key itself is entered in the Keys panel, never here.
  import { kit } from '../../../kit/src/host.js';
  import { create, edit, why } from '../src/api.js';
  import css from './clients.css?inline';

  let { api = null, client = null, channels = ['stable', 'beta'] } = $props();
  const start = () => ({ name: '', plan: '', skin: '', brand: '', keys_slot: '', channel: 'stable', licence: '', ...(client ?? {}) });
  let d = $state(start());
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  const tell = (name, detail) => $host().dispatchEvent(new CustomEvent(name, { bubbles: true, composed: true, detail }));
  const FIELDS = [
    ['name', 'Name (private)'], ['plan', 'Plan'], ['skin', 'Skin (optional)'], ['brand', 'Brand pack (optional)'],
    ['keys_slot', 'Keys slot name (optional)'], ['licence', 'Licence key id (optional)'],
  ];
  const options = $derived(channels.map((c) => ({ value: c, label: c === 'stable' ? 'Stable' : c === 'beta' ? 'Beta' : c })));

  async function go() {
    busy = true;
    try {
      const id = client ? (await edit(api, client.client_id, d), client.client_id) : await create(api, d);
      tell('saved', { id });
    } catch (e) {
      status = { text: why(e), bad: true };
    }
    busy = false;
  }
</script>

<div class="card stack">
  <h3>{client ? `Edit ${client.name}` : 'Add a client'}</h3>
  {#each FIELDS as [k, label] (k)}
    <li-input {label} data-field={k} value={d[k]} oninput={(e) => (d[k] = e.currentTarget.value ?? '')}></li-input>
  {/each}
  <li-segmented label="Update channel" data-field="channel" value={d.channel} {options} onchange={(e) => (d.channel = e.detail?.value ?? d.channel)}></li-segmented>
  <p class="note">The keys slot is the name of a slot in the Keys panel. Enter the key itself there, never here.</p>
  <div class="row">
    <li-button data-act="save" variant="primary" disabled={busy} onclick={go}>{client ? 'Save changes' : 'Add client'}</li-button>
    <li-button data-act="cancel" variant="secondary" disabled={busy} onclick={() => tell('close')}>Cancel</li-button>
  </div>
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>

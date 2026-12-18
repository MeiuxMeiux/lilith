<svelte:options customElement={{ tag: 'li-mail-inbox', shadow: 'open', extend: kit(css) }} />

<script>
  // li-mail-inbox: received mail (newest first, "Load older" pages by cursor). The
  // outbox has its own tab (li-mail-outbox). Opening a message shows its stored plain text
  // in a <pre> as text:
  // never HTML. Addresses are shown exactly as the API returns them (masked by default).
  // A server with mailboxes routes gets li-mail-boxes (addresses, threads) instead of
  // the flat received list; one without them (404) keeps the flat list.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { inbox, message } from '../src/api.js';
  import { addresses } from '../src/boxes.js';
  import './Boxes.svelte';
  import css from './mail.css?inline';

  let { api = null } = $props();
  let items = $state([]);
  let next = $state(0);
  let open = $state(null);
  let status = $state({ text: 'Loading mail.', bad: false });
  let reader = $state(null);
  let boxes = $state(null);

  const fail = (e) => (status = { text: e.message, bad: true });
  $effect(() => {
    if (!api) return;
    addresses(api).then(async (b) => {
      if (b) boxes = b;
      else ({ items, next } = await inbox(api));
      status = { text: '', bad: false };
    }).catch(fail);
  });

  async function older() {
    try {
      const i = await inbox(api, next);
      items = [...items, ...i.items];
      next = i.next;
    } catch (e) {
      fail(e);
    }
  }

  async function read(m) {
    try {
      open = await message(api, m.id);
      status = { text: '', bad: false };
      await tick();
      reader?.focus();
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class="stack">
  <h3 class="h3">Inbox</h3>
  {#if boxes}
    <li-mail-boxes {api} data={boxes}></li-mail-boxes>
  {:else if items.length}
    <ul class="rows" aria-label="Received mail">
      {#each items as m (m.id)}
        <li class="item" data-msg={m.id}>
          <li-button variant="secondary" data-act="read" onclick={() => read(m)}>{m.subject || '(no subject)'}</li-button>
          <span class="note">From <span class="addr">{m.from}</span></span>
        </li>
      {/each}
    </ul>
    {#if next}<li-button variant="secondary" data-act="older" onclick={older}>Load older</li-button>{/if}
  {:else if !status.text}
    <p class="note">No mail received yet.</p>
  {/if}
  {#if open}
    <article class="card stack" aria-labelledby="read-h" data-reader>
      <h4 id="read-h" class="h4" tabindex="-1" bind:this={reader}>{open.subject || '(no subject)'}</h4>
      <p class="note">From <span class="addr">{open.from}</span> to <span class="addr">{open.to}</span></p>
      <pre class="body">{open.text}</pre>
      <li-button variant="secondary" data-act="close" onclick={() => (open = null)}>Close</li-button>
    </article>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</div>

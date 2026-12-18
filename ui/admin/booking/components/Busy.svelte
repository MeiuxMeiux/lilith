<script>
  // Busy times from your calendar (A1-07): paste the private address of your own calendar
  // (iCal / ICS); busy times close those days on the request form. Only start and end are
  // read, never titles. The saved address never comes back: the card shows the last sync,
  // the last error and Remove. Writes ask for a fresh passkey (the shell client retries).
  import { busyWhy, clearImport, line, readImport, setImport } from '../src/busy.js';
  import { why } from '../src/words.js';

  let { api = null } = $props();
  let h = $state(null);
  let url = $state('');
  let ask = $state(false);
  let busy = $state(false);
  let err = $state('');
  let done = $state('');

  async function run(f, ok) {
    [busy, err, done] = [true, '', ''];
    try {
      h = await f();
      [url, ask, done] = ['', false, ok];
    } catch (e) {
      err = busyWhy(e, why);
    } finally {
      busy = false;
    }
  }
  const save = () => run(() => setImport(api, url), 'Saved. The address is kept sealed and is not shown again.');
  const remove = () => run(() => clearImport(api), 'Removed. Imported busy times no longer close any day.');
  $effect(() => {
    if (!api) return;
    readImport(api).then((v) => (h = v), (e) => (err = e?.status === 404 ? '' : busyWhy(e, why)));
  });
</script>

{#if h}
  <div class="card stack" data-busy>
    <h3>Busy times from your calendar</h3>
    <p class="note">Only busy times are read: start and end. Titles, places and guests are never read or kept.</p>
    <p data-busy-line>{line(h)}</p>
    {#if h.set && h.error && h.state !== 'ok'}
      <p class="note" data-busy-error>Last error: {h.error}</p>
    {/if}
    {#if h.set && !ask}
      <div class="row">
        <li-button data-act="busy-replace" variant="secondary" onclick={() => ((ask = true), (done = ''))}>Use a different address</li-button>
        <li-button data-act="busy-remove" variant="secondary" disabled={busy} onclick={remove}>Remove</li-button>
      </div>
    {:else}
      <li-input label="Private calendar address (iCal)" data-field="busy-url" value={url} oninput={(e) => (url = e.currentTarget.value ?? '')}></li-input>
      {#if h.hosts.length}<p class="note" data-busy-hosts>Works with: {h.hosts.join(', ')}</p>{/if}
      <div class="row">
        <li-button data-act="busy-save" variant="primary" disabled={busy || !url.trim()} onclick={save}>Save address</li-button>
        {#if h.set}<li-button data-act="busy-cancel" variant="secondary" onclick={() => ((ask = false), (url = ''))}>Cancel</li-button>{/if}
      </div>
    {/if}
    <p class="note" role="status" data-busy-done>{done}</p>
    <p class="err" role="alert" data-busy-err>{err}</p>
  </div>
{:else if err}
  <p class="err" role="alert" data-busy-err>{err}</p>
{/if}

<svelte:options customElement={{ tag: 'li-admin-site', shadow: 'open', extend: kit(css) }} />

<script>
  // li-admin-site: site settings. The security.txt contact (mailto: or https://, checked
  // here with the server's rule, a 422 shown inline too) and the IndexNow switch save
  // together as a new revision. The IndexNow key is public by protocol, so it is shown
  // with its /{key}.txt URL; Rotate asks an inline li-button confirm first.
  import { tick } from 'svelte';
  import { kit } from '../../../kit/src/host.js';
  import { contactOk, load, rotate, save, why } from '../src/api.js';
  import css from './site.css?inline';

  let { api = null } = $props();
  let cur = $state({ contact: '', indexnow: false, key: '', keyUrl: '' });
  let contact = $state('');
  let on = $state(false);
  let mode = $state('loading'); // loading | ready | denied | failed
  let error = $state('');
  let asking = $state(false);
  let busy = $state(false);
  let status = $state({ text: '', bad: false });
  let root = $state();

  const fill = (v) => ((cur = v), (contact = v.contact), (on = v.indexnow));
  const fail = (e) => {
    if (e?.status === 403) mode = 'denied';
    status = { text: why(e), bad: true };
  };

  $effect(() => {
    if (!api) return;
    load(api).then(
      (v) => (fill(v), (mode = 'ready')),
      (e) => (e?.status === 403 ? (mode = 'denied') : ((mode = 'failed'), (status = { text: why(e), bad: true }))),
    );
  });

  async function submit() {
    const c = contact.trim();
    error = c && !contactOk(c) ? why({ status: 422 }) : '';
    if (error) return;
    busy = true;
    try {
      fill(await save(api, c, on));
      status = { text: 'Saved.', bad: false };
    } catch (e) {
      if (e?.status === 422) error = why(e);
      else fail(e);
    }
    busy = false;
  }

  async function ask(v) {
    asking = v;
    await tick();
    root?.querySelector(`li-button[data-act="${v ? 'confirm' : 'rotate'}"]`)?.focus();
  }

  async function go() {
    busy = true;
    try {
      fill(await rotate(api));
      status = { text: 'New key made. The old key file no longer answers.', bad: false };
    } catch (e) {
      fail(e);
    }
    busy = false;
    await ask(false);
  }
</script>

<section class="stack" aria-labelledby="site-h" bind:this={root}>
  <h2 id="site-h">Site</h2>
  {#if mode === 'denied'}
    <p class="note" data-state="denied"><strong>No access.</strong> Your role cannot change site settings.</p>
  {:else if mode === 'loading'}
    <p class="note">Loading site settings.</p>
  {:else if mode === 'ready'}
    <div class="card stack" data-part="form">
      <li-input label="Security contact" data-field="contact" value={contact} error={error}
        hint="Shown in /.well-known/security.txt: mailto:name@example.com or an https:// page. Empty hides the file."
        oninput={(e) => ((contact = e.currentTarget.value ?? ''), (error = ''))}></li-input>
      <li-switch label="Tell search engines about new pages (IndexNow)" data-field="indexnow" checked={on}
        onchange={(e) => (on = e.detail.checked)}></li-switch>
      <div class="row"><li-button data-act="save" variant="primary" disabled={busy} onclick={submit}>Save</li-button></div>
    </div>
    <div class="card stack" data-part="key">
      <h3>IndexNow key</h3>
      {#if cur.key}
        <p class="note">Public by design: search engines fetch this file to check pings come from you.</p>
        <p class="mono" data-key>{cur.key}</p>
        <p class="mono" data-key-url>{cur.keyUrl}</p>
      {:else}
        <p class="note" data-state="nokey">No key yet. Switching IndexNow on, or rotating, makes one.</p>
      {/if}
      {#if asking}
        <!-- svelte-ignore a11y_no_noninteractive_element_interactions (Esc cancels the inline confirm) -->
        <div class="confirm stack" role="group" aria-label="Rotate confirmation" onkeydown={(e) => e.key === 'Escape' && ask(false)}>
          <p>Make a new key? The old key file stops answering at once.</p>
          <div class="row">
            <li-button data-act="confirm" variant="danger" disabled={busy} onclick={go}>Rotate</li-button>
            <li-button data-act="cancel" variant="secondary" onclick={() => ask(false)}>Cancel</li-button>
          </div>
        </div>
      {:else}
        <div class="row"><li-button data-act="rotate" variant="secondary" onclick={() => ask(true)}>Rotate key</li-button></div>
      {/if}
    </div>
  {/if}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite">{status.text}</p>
</section>

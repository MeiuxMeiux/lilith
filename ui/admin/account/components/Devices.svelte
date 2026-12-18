<svelte:options customElement={{ tag: 'li-account-devices', shadow: 'open', extend: kit(css) }} />

<script>
  // li-account-devices: passkeys on this account. Rename, remove (the server refuses the
  // last one and its reason is shown), add on this device (step-up via the shell prompt),
  // or create a single-use 10-minute link for another device (li-account-add-device: QR,
  // copy, countdown; shown once). Each row says how the passkey was added (established_by).
  import { kit } from '../../../kit/src/host.js';
  import css from './account.css?inline';
  import { reason, when } from '../src/account.js';
  import { established } from '../src/link.js';
  import { addPasskey } from '../src/register.js';
  import './AddDevice.svelte';

  let { acct = null } = $props();
  let rows = $state([]);
  let err = $state('');
  let ok = $state('');
  let editing = $state('');
  let draft = $state('');
  let newLabel = $state('');
  let link = $state(null);
  let busy = $state(false);

  async function act(action, f, done) {
    if (busy) return;
    busy = true;
    err = ok = '';
    try {
      await f();
      ok = done;
      await load();
    } catch (e) {
      err = reason(e, action);
    } finally {
      busy = false;
    }
  }
  async function load() {
    try {
      rows = await acct.devices();
    } catch (e) {
      err = reason(e, 'list');
    }
  }
  $effect(() => void (acct && load()));

  const save = (d) => act('label', () => acct.label(d.id, draft.trim()), 'Label saved.').then(() => (editing = err ? editing : ''));
  const remove = (d) => act('remove', () => acct.remove(d.id), `Removed "${d.label}". Its sessions were signed out.`);
  const add = () => act('add', async () => {
    if (!(await addPasskey(acct, newLabel.trim() || 'Passkey'))) throw new Error('Adding the passkey was cancelled.');
    newLabel = '';
  }, 'Passkey added.');
  async function makeLink() {
    err = ok = '';
    try {
      const v = await acct.link();
      if (typeof v?.link !== 'string') throw new Error('The server sent no add link. Try again.');
      link = { link: v.link, svg: String(v.svg ?? ''), expires_ms: Number(v.expires_ms) };
    } catch (e) {
      err = reason(e, 'add');
    }
  }
  const done = (e) => ((link = null), (ok = e.detail?.expired ? 'The add link expired. Make a new one if you still need it.' : 'Link hidden. It still works once until it expires.'));
</script>

<section aria-labelledby="h">
  <h2 id="h">Passkeys</h2>
  <ul aria-label="Your passkeys">
    {#each rows as d (d.id)}
      <li class="row">
        {#if editing === d.id}
          <form class="grow" onsubmit={(e) => (e.preventDefault(), save(d))}>
            <li-input label="Label for {d.label}" value={draft} oninput={(e) => (draft = e.currentTarget.value ?? '')}></li-input>
            <li-button type="submit" disabled={busy}>Save</li-button>
            <li-button variant="ghost" onclick={() => (editing = '')}>Cancel</li-button>
          </form>
        {:else}
          <span class="grow">{d.label}<span class="meta">Added {when(d.created_at)}, last used {when(d.last_used_at)}</span><span class="meta" data-field="established">{established(d.established_by)}</span></span>
          <span class="actions">
            <li-button variant="ghost" onclick={() => ((editing = d.id), (draft = d.label))}>Rename<span class="vh">{` ${d.label}`}</span></li-button>
            <li-button variant="danger" disabled={busy} onclick={() => remove(d)}>Remove<span class="vh">{` ${d.label}`}</span></li-button>
          </span>
        {/if}
      </li>
    {:else}
      <li class="note">No passkeys listed.</li>
    {/each}
  </ul>
  <form onsubmit={(e) => (e.preventDefault(), add())}>
    <li-input label="New passkey label" placeholder="Work laptop" value={newLabel} oninput={(e) => (newLabel = e.currentTarget.value ?? '')}></li-input>
    <li-button type="submit" disabled={busy}>Add passkey on this device</li-button>
    <li-button variant="secondary" onclick={makeLink}>Link for another device</li-button>
  </form>
  {#if link}<li-account-add-device {link} ondone={done}></li-account-add-device>{/if}
  {#if err}<p class="err" role="alert">{err}</p>{/if}
  {#if ok}<p class="ok" role="status">{ok}</p>{/if}
</section>

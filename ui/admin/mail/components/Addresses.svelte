<svelte:options customElement={{ tag: 'li-mail-addresses', shadow: 'open', extend: kit(css + bcss) }} />

<script>
  // li-mail-addresses: one card per address (name@domain, unread count, catch-all mark),
  // its mode as li-segmented (Inbox keeps mail here, Forward sends a copy on, Both does
  // both) and its forward targets, each marked Verified or Unverified until the target
  // clicks its one-time link. A form on top creates an address. Fires `changed` after a
  // write so the parent reloads the list. Addresses are never deleted (server rule).
  import { emit, kit } from '../../../kit/src/host.js';
  import { MODES, addForward, createAddress, localError, updateAddress } from '../src/boxes.js';
  import css from './mail.css?inline';
  import bcss from './boxes.css?inline';

  let { api = null, data = null } = $props();
  const me = $host();
  let local = $state('');
  let display = $state('');
  let mode = $state('inbox');
  let localErr = $state('');
  let targets = $state({});
  let status = $state({ text: '', bad: false });
  const val = (e) => e.currentTarget.value ?? '';
  const domain = $derived(data?.domain || '');
  const fail = (e) => (status = { text: e.message, bad: true });
  const ok = (text) => ((status = { text, bad: false }), emit(me, 'changed', {}));

  async function create() {
    const l = local.trim().toLowerCase();
    localErr = localError(l);
    if (localErr) return;
    try {
      await createAddress(api, l, display.trim(), mode);
      local = '';
      display = '';
      ok(`Created ${l}@${domain}.`);
    } catch (e) {
      fail(e);
    }
  }

  async function setMode(a, m) {
    try {
      await updateAddress(api, a.id, { mode: m });
      a.mode = m;
      ok(`${a.local}@${domain} is now ${MODES.find((x) => x.value === m)?.label.toLowerCase()}.`);
    } catch (e) {
      fail(e);
    }
  }

  async function forward(a) {
    const t = (targets[a.id] ?? '').trim();
    if (!t.includes('@')) return (status = { text: 'Enter the full address to forward to.', bad: true });
    try {
      const f = await addForward(api, a.id, t);
      a.forwards = [...a.forwards.filter((x) => x.target !== t), f];
      targets[a.id] = '';
      ok(f.verified ? `Forwarding to ${t}.` : `Sent a confirmation link to ${t}. It forwards once that link is opened.`);
    } catch (e) {
      fail(e);
    }
  }
</script>

<div class="stack" data-addresses>
  <form class="card stack" data-new-address onsubmit={(e) => (e.preventDefault(), create())}>
    <h3 class="h3">New address</h3>
    <li-input label={`Address (before @${domain})`} data-field="local" value={local} error={localErr} oninput={(e) => ((local = val(e)), (localErr = ''))}></li-input>
    <li-input label="Display name" hint="Shown as the sender name." data-field="display" value={display} oninput={(e) => (display = val(e))}></li-input>
    <li-segmented label="Mode" value={mode} options={MODES} data-field="mode" onchange={(e) => (mode = e.detail.value)}></li-segmented>
    <div class="row"><li-button data-act="create" onclick={create}>Create address</li-button></div>
  </form>
  {#each data?.items ?? [] as a (a.id)}
    <article class="card acard" data-address={a.id} aria-label={`${a.local}@${domain}`}>
      <div class="row">
        <span class="label addr">{a.local}@{domain}</span>
        {#if a.display}<span class="note">{a.display}</span>{/if}
        {#if a.catchAll}<span class="chip" data-catchall>Catch-all</span>{/if}
        {#if a.unread}<span class="count" aria-label={`${a.unread} unread`}>{a.unread}</span>{/if}
      </div>
      <li-segmented label={`Mode for ${a.local}`} value={a.mode} options={MODES} data-field="addr-mode" onchange={(e) => setMode(a, e.detail.value)}></li-segmented>
      {#if a.mode !== 'inbox'}
        <ul class="fwds" aria-label="Forward targets">
          {#each a.forwards as f (f.target)}
            <li data-forward={f.target}>
              <span class="addr">{f.target}</span>
              <span class="chip" class:ok={f.verified} class:unverified={!f.verified} data-verified={f.verified}>{f.verified ? 'Verified' : 'Unverified'}</span>
            </li>
          {:else}
            <li class="note">No forward targets yet: nothing is forwarded.</li>
          {/each}
        </ul>
        <div class="row">
          <li-input label="Forward to" type="email" data-field="forward" value={targets[a.id] ?? ''} oninput={(e) => (targets[a.id] = val(e))}></li-input>
          <li-button variant="secondary" data-act="forward" onclick={() => forward(a)}>Add forward</li-button>
        </div>
      {/if}
    </article>
  {:else}
    <p class="note">No addresses yet. Create one above.</p>
  {/each}
  <p class={status.bad ? 'err' : 'note'} role="status" aria-live="polite" data-addr-status>{status.text}</p>
</div>

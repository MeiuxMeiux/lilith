<script>
  // Preview links: create one (name + how long), see its full URL once and copy it (the
  // server keeps only a hash, so an old link cannot be shown again). The links sit in three
  // counted lists: Active, Expiring within 48 hours, Ended (revoked or expired). A link
  // nobody opened yet is marked Unused. Live links can be revoked (confirm first); ended
  // ones offer Make a new one, which only fills in the name and span (no call is made).
  import { tick } from 'svelte';
  import { GROUPS, SPANS, group, mint, revoke, spanOf, when } from '../src/api.js';
  import Confirm from './Confirm.svelte';

  let { api = null, now = () => Date.now(), origin = '', links = $bindable([]), say, fail } = $props();
  let ask = $state(''); // '' | link id
  let busy = $state(false);
  let label = $state('');
  let span = $state('168');
  let fresh = $state(null); // { url, copied }
  let box = $state();
  const lists = $derived(GROUPS.map((g) => ({ ...g, rows: links.filter((l) => group(l, now()) === g.key) })));

  async function run(fn) {
    busy = true;
    try {
      await fn();
    } catch (e) {
      fail?.(e);
    }
    busy = false;
    ask = '';
  }
  const doRevoke = (id) => run(async () => (await revoke(api, id), (links = links.map((l) => (l.id === id ? { ...l, revoked_at: now() } : l))), say?.('Link revoked.')));

  async function doMint() {
    const name = label.trim();
    if (!name) return say?.('Give the link a name first, like who it is for.', true);
    await run(async () => {
      const v = await mint(api, name, span, origin);
      links = [v.link, ...links];
      fresh = { url: v.url, copied: '' };
      label = '';
      say?.('Link created.');
    });
  }
  async function refill(l) {
    label = l.label;
    span = spanOf(l);
    fresh = null;
    say?.('Filled in from the ended link. Check the name and length, then Create link.');
    await tick();
    box?.querySelector('li-input[data-field="label"]')?.focus();
  }
  async function copy() {
    try {
      await navigator.clipboard.writeText(fresh.url);
      fresh = { ...fresh, copied: 'Copied.' };
    } catch {
      fresh = { ...fresh, copied: 'Copy failed. Select the link and copy it by hand.' };
    }
  }
</script>

<div class="card stack" bind:this={box} data-links>
  <h3>Preview links</h3>
  <p class="note">A link lets one person see the real site while the curtain is on. It is shown once, when you create it.</p>
  <li-input label="Who is it for" data-field="label" value={label} oninput={(e) => (label = e.currentTarget.value ?? '')}></li-input>
  <li-segmented label="Works for" data-field="span" value={span} options={SPANS} onchange={(e) => (span = e.detail.value)}></li-segmented>
  <div class="row"><li-button data-act="mint" disabled={busy} onclick={doMint}>Create link</li-button></div>
  {#if fresh}
    <div class="secret stack" data-new role="group" aria-label="New preview link, shown once">
      <code>{fresh.url}</code>
      <div class="row">
        <li-button data-act="copy" variant="primary" onclick={copy}>Copy link</li-button>
        <li-button data-act="done" variant="secondary" onclick={() => (fresh = null)}>Done</li-button>
      </div>
      <p class="note" aria-live="polite">{fresh.copied}</p>
    </div>
  {/if}
  {#if links.length}
    {#each lists as g (g.key)}
      <h4 data-group-h={g.key}>{g.label} <span class="note" data-count>({g.rows.length})</span></h4>
      {#if g.rows.length}
        <ul class="rows" aria-label={`${g.label}, newest first`} data-group={g.key}>
          {#each g.rows as l (l.id)}
            <li class="link stack" data-link={l.id}>
              <p>
                <strong class="label">{l.label || 'Unnamed'}</strong><span class="note">{' '}{when(l, now())}, {l.uses} {l.uses === 1 ? 'use' : 'uses'}</span>
                {#if l.uses === 0}{' '}<span class="chip" data-unused>Unused</span>{/if}
              </p>
              {#if ask === l.id}
                <Confirm text="Revoke this link? It stops working at once." verb="Revoke" go={() => doRevoke(l.id)} danger {busy} oncancel={() => (ask = '')} />
              {:else if g.key !== 'ended'}
                <div class="row"><li-button data-act="revoke" variant="secondary" onclick={() => (ask = l.id)}>Revoke</li-button></div>
              {:else}
                <div class="row"><li-button data-act="refill" variant="secondary" onclick={() => refill(l)}>Make a new one</li-button></div>
              {/if}
            </li>
          {/each}
        </ul>
      {:else}
        <p class="note" data-none={g.key}>None.</p>
      {/if}
    {/each}
  {:else}
    <p class="note" data-empty>No preview links yet.</p>
  {/if}
</div>

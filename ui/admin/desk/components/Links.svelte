<script>
  // Draft links (desk.review): mint a read-only link to this draft and copy it with
  // li-share; rotate swaps the token (the old URL stops working), revoke ends it. Only
  // links made in this session are listed: the server never shows a token twice.
  import { draftUrl, linkOp, mint, when } from '../src/api.js';

  let { api, run, id } = $props();
  let made = $state([]);
  let error = $state('');
  let busy = $state(false);

  async function add() {
    busy = true;
    let l = null;
    error = await run(async () => (l = await mint(api, id)));
    busy = false;
    if (!error && l.id) made = [l, ...made];
  }

  async function op(l, name) {
    busy = true;
    let next = null;
    error = await run(async () => (next = await linkOp(api, l.id, name)));
    busy = false;
    if (error) return;
    made = name === 'rotate' && next?.id ? made.map((m) => (m.id === l.id ? next : m)) : made.filter((m) => m.id !== l.id);
  }
</script>

<div class="card stack" data-part="links">
  <h3>Draft links</h3>
  <p class="note">A draft link shows this story read-only to anyone holding it, until it expires or you revoke it.</p>
  <div class="row"><li-button data-act="mint" variant="secondary" disabled={busy} onclick={add}>New draft link</li-button></div>
  <ul class="list stack">
    {#each made as l (l.id)}
      <li class="stack" data-link={l.id}>
        <p class="mono" data-url>{draftUrl(l.token)}</p>
        {#if l.expires_at}<p class="note">Expires {when(l.expires_at)}</p>{/if}
        <li-share url={draftUrl(l.token)} title="Draft link"></li-share>
        <div class="row">
          <li-button data-act="rotate" variant="secondary" disabled={busy} onclick={() => op(l, 'rotate')}>Rotate</li-button>
          <li-button data-act="revoke" variant="danger" disabled={busy} onclick={() => op(l, 'revoke')}>Revoke</li-button>
        </div>
      </li>
    {/each}
  </ul>
  <p class="err" role="alert" data-links-error>{error}</p>
</div>

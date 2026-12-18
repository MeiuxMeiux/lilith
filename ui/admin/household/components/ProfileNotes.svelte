<script>
  // Internal staff notes: write one (optionally pinned), pin/unpin any. Pinned notes sit on
  // top, then newest first; each shows its author and time. Never shown to parents.
  import { addNote, NOTE_MAX, notes, pin, why } from '../src/profile_api.js';

  let { api, p, onchange } = $props();
  let body = $state('');
  let pinned = $state(false);
  let busy = $state(false);
  let error = $state('');

  async function run(fn) {
    busy = true;
    try {
      await fn();
      error = '';
    } catch (e) { error = why(e); }
    busy = false;
  }
  const add = () => run(async () => {
    const n = await addNote(api, p.kind, p.id, body, pinned);
    onchange?.(notes([n, ...p.notes]));
    body = '';
    pinned = false;
  });
  const flip = (n) => run(async () => {
    const v = await pin(api, p.kind, p.id, n.id, !n.pinned);
    onchange?.(notes(p.notes.map((x) => (x.id === v.id ? v : x))));
  });
</script>

<div class="stack" data-notes>
  <li-input label="New note" data-field="note" placeholder={`Internal only, up to ${NOTE_MAX} characters`} value={body} onchange={(e) => (body = e.detail?.value ?? '')}></li-input>
  <div class="row">
    <li-toggle data-field="note-pin" pressed={pinned} onchange={(e) => (pinned = e.detail?.pressed === true)}>Pin it</li-toggle>
    <li-button data-act="note-add" disabled={busy} onclick={add}>Add note</li-button>
  </div>
  {#if error}<p class="err" role="alert" data-notes-err>{error}</p>{/if}
  {#if !p.notes.length}
    <p class="muted" data-empty>No notes yet.</p>
  {:else}
    <ul class="rows scroll" aria-label="Notes">
      {#each p.notes as n (n.id)}
        <li class="item" class:pinned={n.pinned} data-note={n.id}>
          <div class="row">
            {#if n.pinned}<span class="chip" data-pinned>Pinned</span>{/if}
            <span class="muted">{n.author}{n.at ? `, ${n.at.slice(0, 16).replace('T', ' ')}` : ''}</span>
            <li-button class="acts" data-act="pin" variant="secondary" disabled={busy} onclick={() => flip(n)}>{n.pinned ? 'Unpin' : 'Pin'}</li-button>
          </div>
          <p class="body">{n.body}</p>
        </li>
      {/each}
    </ul>
  {/if}
</div>

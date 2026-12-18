<script>
  // Comment thread, oldest first; internal notes (staff only, never shown to the reporter)
  // are marked in words and set apart visually. Bodies are text nodes. With tickets.triage:
  // a comment form with an Internal switch; posting refetches the ticket.
  import { addComment, open } from '../src/api.js';
  import { when, why } from '../src/words.js';

  let { api, t, triage = false, fresh } = $props();
  let body = $state('');
  let internal = $state(true);
  let busy = $state(false);
  let err = $state('');

  async function send() {
    if (!body.trim()) return (err = 'Write something first.');
    busy = true;
    err = '';
    try {
      await addComment(api, t.id, body.trim(), internal);
      body = '';
      fresh(await open(api, t.id));
    } catch (e) {
      err = why(e);
    } finally {
      busy = false;
    }
  }
</script>

<section class="stack" aria-labelledby="th-h" data-thread>
  <h3 id="th-h">Comments</h3>
  {#if t.comments.length}
    <ol class="rows">
      {#each t.comments as c, i (i)}
        <li class="card stack" class:internal={c.internal} data-comment={i} data-internal={c.internal ? '' : null}>
          <p class="note">{c.author || 'someone'}, {when(c.at)}{#if c.internal}<strong class="tag">{' '}Internal note</strong>{/if}</p>
          <p class="body">{c.body}</p>
        </li>
      {/each}
    </ol>
  {:else}
    <p class="note" data-none>No comments yet.</p>
  {/if}
  {#if triage}
    <div class="stack" data-reply>
      <li-input label="Comment" data-field="comment" value={body} error={err}
        oninput={(e) => ((body = e.currentTarget.value ?? ''), (err = ''))}></li-input>
      <div class="row">
        <li-switch label="Internal note (staff only)" data-field="internal" checked={internal}
          onchange={(e) => (internal = !!e.detail.checked)}></li-switch>
        <li-button data-act="comment" disabled={busy} onclick={send}>{internal ? 'Add internal note' : 'Reply'}</li-button>
      </div>
    </div>
  {/if}
</section>

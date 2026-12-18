<script>
  // Details for one request, in a li-modal: every submitted field (phone, guests, budget
  // when present), the log (action, from, to, note, time), saved notes, corrections and the
  // guest's texts. An empty section is hidden. Text is rendered as text, never as markup.
  import { onMount } from 'svelte';
  import { CHANGED, DID, detail, fields, stamp } from '../src/detail.js';
  import { day, when } from '../src/mail.js';
  import { STATUS, why } from '../src/words.js';

  let { api = null, r, onclose } = $props();
  let d = $state(null);
  let err = $state('');
  const tz = $derived(d?.request.tz || r.tz);
  const st = (s) => STATUS[s] ?? s;
  const move = (e) => [e.from && st(e.from), st(e.to)].filter(Boolean).join(' → ');

  onMount(async () => {
    try {
      d = await detail(api, r.id);
    } catch (e) {
      err = e?.body?.error === 'intake.unknown' || e?.status === 404 ? 'That request is gone.' : why(e);
    }
  });
</script>

<li-modal open label={`Details: ${r.name || r.email}`} onclose={() => onclose?.()}>
  <div class="stack sheet" data-detail>
    <h3>{r.name || r.email}</h3>
    <p class="note" data-contact>{[r.email, day(r.start_ms, r.tz), when(r.start_ms, r.tz), STATUS[r.status]].filter(Boolean).join(' · ')}</p>
    <p class="err" role="alert" data-detail-err>{err}</p>
    {#if d}
      <dl class="facts">
        {#each fields(d.request) as f (f.key)}
          <div data-field-row><dt class="note">{f.label}</dt><dd class="msg">{f.value}</dd></div>
        {/each}
      </dl>
      {#if d.notes.length}
        <h3>Notes</h3>
        <ul class="rows" data-notes>
          {#each d.notes as n (n.seq)}<li class="msg">{n.note} <span class="note">{stamp(n.at_ms, tz)}</span></li>{/each}
        </ul>
      {/if}
      <h3>History</h3>
      <ol class="rows" data-log>
        {#each d.log as e (e.seq)}
          <li class="stack tight"><span><b>{DID[e.action] ?? e.action}</b> {move(e)}</span>
            <span class="note">{[stamp(e.at_ms, tz), e.actor].filter(Boolean).join(' · ')}</span>
            {#if e.note}<span class="msg">{e.note}</span>{/if}</li>
        {/each}
      </ol>
      {#if d.changes.length}
        <h3>Changes</h3>
        <ol class="rows" data-changes>
          {#each d.changes as c (c.seq)}
            <li class="stack tight"><b>{CHANGED[c.kind] ?? c.kind}</b>
              {#each c.lines as l, i (i)}<span class="msg">{l.field}: {l.from || '—'} → {l.to || '—'}</span>{/each}
              <span class="note">{[stamp(c.at_ms, tz), c.actor, c.note].filter(Boolean).join(' · ')}</span></li>
          {/each}
        </ol>
      {/if}
      {#if d.thread.length}
        <h3>Texts</h3>
        <ol class="rows" data-thread>
          {#each d.thread as m (m.seq)}
            <li class="stack tight"><span class="note">{m.dir === 'in' ? 'From the guest' : 'Sent'} · {stamp(m.at_ms, tz)}</span><span class="msg">{m.body}</span></li>
          {/each}
        </ol>
      {/if}
    {:else if !err}
      <p class="note" role="status">Loading…</p>
    {/if}
    <div class="row"><li-button variant="secondary" data-act="close" onclick={() => onclose?.()}>Back</li-button></div>
  </div>
</li-modal>
